use super::{Light, Loader, Next, Phase, Port, Room};
use crate::{
    exchange::{Block, CONTENT, Message, Program, Sender},
    seal::{ERASED, Label, ROOM, SEAL, SECTOR, SECTORS, SHORTEST, WORD, Word},
    update::{ANSWER, Answer, DATA, Outcome, Part, REQUEST, Request},
};
use alloc::{string::String, vec, vec::Vec};
use ecam_model::{
    checksum::{Checksum as _, Software},
    time::Millis,
};

/// Words of the room.
const WORDS: usize = ROOM.saturating_cast::<usize>().strict_div(WORD);

/// Words of a sector.
const SECTOR_WORDS: usize = SECTOR.saturating_cast::<usize>().strict_div(WORD);

/// Longest run in ms.
const LIMIT: u32 = 100_000;

/// Ways to lose the supply.
const TEARS: [Tear; 5] = [Tear::All, Tear::Half, Tear::Nothing, Tear::Spoilt, Tear::Some];

/// What a change does that loses its supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tear {
    /// All of it.
    All,
    /// The first half, without an error.
    Half,
    /// Nothing.
    Nothing,
    /// Some bits everywhere, with an error in each third word.
    Some,
    /// Right bits with an error.
    Spoilt,
}

/// Flash of the processor.
#[derive(Clone, Debug)]
struct Flash {
    /// Erased sectors, one after the other.
    erased:   Vec<u32>,
    /// Changes until the supply is lost.
    fuel:     Option<u32>,
    /// Whether the supply is lost.
    is_off:   bool,
    /// Whether changes have no effect.
    is_stuck: bool,
    /// Written words.
    programs: u32,
    /// What the last change does.
    tear:     Tear,
    /// Words, `None` for one with an error.
    words:    Vec<Option<Word>>,
}

impl Flash {
    /// Change words from `start` on.
    fn change(&mut self, start: usize, words: &[Word]) {
        if self.is_off || self.is_stuck {
            return;
        }
        let is_last = self.fuel == Some(0);
        self.fuel = self.fuel.map(|fuel| fuel.saturating_sub(1));
        self.is_off = is_last;
        let bytes = words.len().strict_mul(WORD);
        for (number, (stored, &new)) in self.words.iter_mut().skip(start).zip(words).enumerate() {
            let before = number.strict_mul(WORD);
            let mut mixed = stored.unwrap_or([0x5A; WORD]);
            for (place, (into, from)) in (before..).zip(mixed.iter_mut().zip(new)) {
                let noise: u8 = place.wrapping_mul(0x9D).wrapping_add(start).wrapping_cast();
                match self.tear {
                    Tear::Half if place >= bytes.div_ceil(2) => {},
                    Tear::Some => *into = from & noise | *into & !noise,
                    Tear::All | Tear::Half | Tear::Nothing | Tear::Spoilt => *into = from,
                }
            }
            *stored = match self.tear {
                _ if !is_last => Some(new),
                Tear::Nothing => *stored,
                Tear::Spoilt => None,
                Tear::Some if number.is_multiple_of(3) => None,
                Tear::All | Tear::Half | Tear::Some => Some(mixed),
            };
        }
    }

    /// Get the firmware that the seal tells, `None` if it is not whole.
    fn firmware(&self) -> Option<Vec<u8>> {
        let label = Label::from_seal(self.words.last().copied().flatten()?)?;
        let count = label.length().saturating_cast::<usize>().strict_div(WORD);
        let words: Option<Vec<Word>> = self.words.iter().take(count).copied().collect();
        words.map(|all| all.as_flattened().to_vec()).filter(|bytes| Software.crc32(bytes) == label.checksum())
    }

    /// Create an empty flash.
    fn new() -> Self {
        Self {
            erased:   Vec::new(),
            fuel:     None,
            is_off:   false,
            is_stuck: false,
            programs: 0,
            tear:     Tear::All,
            words:    vec![Some(ERASED); WORDS],
        }
    }

    /// Create a flash with a firmware.
    fn with(firmware: &[u8]) -> Self {
        let mut flash = Self::new();
        for (into, from) in flash.words.iter_mut().zip(firmware.as_chunks::<WORD>().0) {
            *into = Some(*from);
        }
        if let Some(seal) = flash.words.last_mut() {
            *seal = label(firmware).map(Label::to_seal);
        }
        flash
    }
}

impl Room for Flash {
    #[inline]
    fn erase(&mut self, sector: u32) {
        assert!(sector < SECTORS, "a sector of the room");
        self.erased.push(sector);
        let start = sector.saturating_cast::<usize>().strict_mul(SECTOR_WORDS);
        self.change(start, &[ERASED; SECTOR_WORDS]);
    }

    #[inline]
    fn program(&mut self, place: u32, word: Word) {
        assert!(place.is_multiple_of(WORD.saturating_cast()) && place < ROOM, "a word of the room");
        let start = place.saturating_cast::<usize>().strict_div(WORD);
        assert!(self.is_off || self.words.get(start) == Some(&Some(ERASED)), "a word is written once: {place:#X}");
        self.programs = self.programs.strict_add(1);
        self.change(start, &[word]);
    }

    #[inline]
    fn read(&mut self, place: u32) -> Option<Word> {
        if self.is_off {
            return None;
        }
        self.words.get(place.saturating_cast::<usize>().strict_div(WORD)).copied().flatten()
    }
}

/// How the line between both boards fails.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    /// Blocks are damaged by chance.
    Bad,
    /// The power board sends nothing in the first 10 s.
    Late,
    /// The power board sends nothing.
    Silent,
    /// It is sound.
    Sound,
}

/// Power board with the radio module behind it.
#[derive(Clone, Debug)]
struct Radio {
    /// Answers with their times.
    answers:  Vec<(u32, Answer)>,
    /// Exchanges.
    blocks:   u32,
    /// Changes of the lights.
    lights:   Vec<[Light; 4]>,
    /// Line.
    line:     Line,
    /// Chance.
    noise:    u32,
    /// Requests with the earliest time of each.
    requests: Vec<(u32, Vec<u8>)>,
    /// Request that runs, and its tag.
    step:     usize,
    /// Tag of the last request.
    tag:      u8,
    /// Time in ms.
    time:     u32,
}

impl Radio {
    /// Whether the line damages this block.
    fn damages(&mut self) -> bool {
        self.noise = self.noise.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        match self.line {
            Line::Bad => self.noise.wrapping_shr(16).is_multiple_of(8),
            Line::Late | Line::Silent => self.is_silent(),
            Line::Sound => false,
        }
    }

    /// Whether the power board sends nothing.
    const fn is_silent(&self) -> bool {
        match self.line {
            Line::Bad | Line::Sound => false,
            Line::Late => self.time < 10_000,
            Line::Silent => true,
        }
    }

    /// Create one with these requests, each at its time or after the answer to
    /// the one before.
    fn new(requests: &[(u32, Vec<u8>)], line: Line) -> Self {
        Self {
            answers: Vec::new(),
            blocks: 0,
            lights: vec![[Light::Dark; 4]],
            line,
            noise: 7,
            requests: requests.to_vec(),
            step: 0,
            tag: 1,
            time: 0,
        }
    }

    /// Take a block of the loader.
    fn take(&mut self, block: &Block) {
        let Some((sender, message)) = Message::read(block, &mut Software) else { return };
        assert_eq!(sender.program, Program::Loader, "it tells that it is the loader");
        if message.kind() != ANSWER || message.tag() != self.tag {
            return;
        }
        let Some(answer) = Answer::read(message.content()) else { return };
        self.answers.push((self.time, answer));
        self.tag = self.tag.wrapping_add(1);
        if answer.outcome != Outcome::Busy {
            self.step = self.step.strict_add(1);
        }
    }
}

impl Port for Radio {
    #[inline]
    fn exchange(&mut self, block: &Block) -> Option<Block> {
        self.blocks = self.blocks.strict_add(1);
        let message = self
            .requests
            .get(self.step)
            .filter(|&&(at, _)| at <= self.time && self.blocks.is_multiple_of(2))
            .and_then(|request| Message::new(REQUEST, self.tag, &request.1))
            .unwrap_or(Message::NONE);
        self.time = self.time.strict_add(1);
        if !self.damages() {
            self.take(block);
        }
        let mut answer = message.to_block(Sender::default(), &mut Software);
        if self.damages() {
            answer.iter_mut().skip(90).take(1).for_each(|byte| *byte ^= 1);
        }
        (!self.is_silent()).then_some(answer)
    }

    #[inline]
    fn now(&mut self) -> Millis { Millis::new(self.time.into()) }

    #[inline]
    fn show(&mut self, lights: [Light; 4]) {
        if self.lights.last() != Some(&lights) {
            self.lights.push(lights);
        }
    }
}

/// How a run ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum End {
    /// The firmware starts.
    Firmware,
    /// The supply is lost.
    Off,
    /// The loader still waits at the limit.
    Waiting,
}

/// Run the loader, at most this long.
fn run(flash: &mut Flash, radio: Radio, limit: u32) -> (End, Radio) {
    let mut loader = Loader::new(radio, flash.clone(), Software);
    let end = loop {
        match loader.pass() {
            _ if loader.room.is_off => break End::Off,
            Next::Firmware => break End::Firmware,
            Next::Again if loader.port.time >= limit => break End::Waiting,
            Next::Again => loader.port.time = loader.port.time.strict_add(1),
        }
    };
    *flash = Flash { fuel: None, is_off: false, ..loader.room.clone() };
    (end, loader.release())
}

/// Get a firmware with this length.
fn firmware(seed: u32, length: u32) -> Vec<u8> {
    let mut state = seed;
    let mut bytes: Vec<u8> = [0x2002_0000_u32, 0x0800_8101].into_iter().flat_map(u32::to_le_bytes).collect();
    bytes.resize_with(length.saturating_cast(), || {
        state = state.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
        state.wrapping_shr(16).wrapping_cast()
    });
    // A word like an erased one.
    bytes.iter_mut().skip(0x40).take(WORD).for_each(|byte| *byte = 0xFF);
    bytes
}

/// Get the label of a firmware.
fn label(bytes: &[u8]) -> Option<Label> { Label::new(bytes.len().saturating_cast(), Software.crc32(bytes), [1, 2, 3]) }

/// Get the bytes of a request.
fn bytes(request: Request<'_>) -> Vec<u8> { request.write(&mut [0; CONTENT]).to_vec() }

/// Get the request with the label of a firmware.
fn named(image: &[u8], request: fn(Label) -> Request<'static>) -> Vec<u8> {
    label(image).map_or_else(Vec::new, |own| bytes(request(own)))
}

/// Get the requests for the parts of a firmware.
fn parts(image: &[u8]) -> Vec<Vec<u8>> {
    (0..)
        .step_by(DATA)
        .zip(image.chunks(DATA))
        .map(|(offset, data)| bytes(Request::Write(Part { data, offset })))
        .collect()
}

/// Get the requests of an update.
fn requests(image: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut all = vec![bytes(Request::Hold), named(image, Request::Begin)];
    all.extend(parts(image));
    all.extend([named(image, Request::Finish), bytes(Request::Start)]);
    at_once(all)
}

/// Let requests follow each other.
fn at_once(all: Vec<Vec<u8>>) -> Vec<(u32, Vec<u8>)> { all.into_iter().map(|request| (0, request)).collect() }

/// Update the flash, and get how it ends.
fn update(flash: &mut Flash, image: &[u8], line: Line) -> (End, Radio) {
    run(flash, Radio::new(&requests(image), line), LIMIT)
}

/// Get the outcomes of all answers, those that are busy left out.
fn outcomes(radio: &Radio) -> Vec<Outcome> {
    radio.answers.iter().map(|&(_, answer)| answer.outcome).filter(|&own| own != Outcome::Busy).collect()
}

#[test]
fn updates_follow_each_other() {
    let mut flash = Flash::new();
    for (seed, length) in [(1, 0x5010), (2, SEAL), (3, SHORTEST), (4, SEAL.strict_sub(16)), (4, SEAL.strict_sub(16))] {
        let image = firmware(seed, length);
        flash.erased.clear();
        flash.programs = 0;
        let (end, radio) = update(&mut flash, &image, Line::Sound);
        assert_eq!((end, flash.firmware().as_ref()), (End::Firmware, Some(&image)), "{length:#X}");
        assert_eq!(flash.erased, (0..SECTORS).rev().collect::<Vec<_>>(), "the seal first, each sector once");
        assert_eq!(flash.programs, length.strict_div(16), "each word once, but the erased one, and the seal");
        assert!(outcomes(&radio).iter().all(|&own| own == Outcome::Done), "{length:#X}: all done");
        let states: Vec<_> = radio.answers.iter().map(|&(_, answer)| answer.version).collect();
        let whole = states.iter().rev().take_while(|own| own.is_some()).count();
        assert_eq!(whole, 2, "{length:#X}: whole from its finish on");
    }
}

#[test]
fn damaged_blocks_are_repeated() {
    let image = firmware(5, 0x3000);
    let mut flash = Flash::with(&firmware(6, 0x1000));
    let (end, radio) = update(&mut flash, &image, Line::Bad);
    assert_eq!((end, flash.firmware()), (End::Firmware, Some(image)), "installed");
    assert!(radio.answers.iter().all(|&(_, answer)| answer.outcome != Outcome::Failed), "no error of the flash");
}

#[test]
fn an_update_comes_after_a_cut_at_any_change() {
    let (old, new) = (firmware(7, 0x600), firmware(8, 0x500));
    for tear in TEARS {
        for fuel in 0_u32.. {
            let mut flash = Flash { fuel: Some(fuel), tear, ..Flash::with(&old) };
            let (end, _) = update(&mut flash, &new, Line::Sound);
            if end == End::Firmware {
                // 12 sectors, 79 words and the seal.
                assert_eq!(fuel, 92, "each change was the last one");
                break;
            }
            assert_eq!(end, End::Off, "{tear:?} {fuel}: the supply is lost");
            let found = flash.firmware();
            assert!(found.as_ref().is_none_or(|own| *own == old || *own == new), "{tear:?} {fuel}: one of both");
            let (start, _) = run(&mut flash.clone(), Radio::new(&[], Line::Sound), 1_000);
            let expected = if found.is_some() { End::Firmware } else { End::Waiting };
            assert_eq!(start, expected, "{tear:?} {fuel}: only a whole one starts");

            // The next update loses its supply, too.
            flash.fuel = Some(fuel.strict_mul(37).strict_rem(92));
            let (second, _) = update(&mut flash, &new, Line::Sound);
            assert_eq!(second, End::Off, "{tear:?} {fuel}: the supply is lost again");
            let (last, _) = update(&mut flash, &new, Line::Sound);
            assert_eq!((last, flash.firmware().as_ref()), (End::Firmware, Some(&new)), "{tear:?} {fuel}: installed");
        }
    }
}

#[test]
fn a_damaged_firmware_does_not_start() {
    let image = firmware(9, 0x1000);
    let sound = Flash::with(&image);
    assert_eq!(run(&mut sound.clone(), Radio::new(&[], Line::Sound), 1_000).0, End::Firmware, "a whole one");
    for place in [0, 1, 255, WORDS.strict_sub(1)] {
        for damage in [None, Some(ERASED), Some([0; WORD])] {
            let mut flash = sound.clone();
            flash.words.iter_mut().skip(place).take(1).for_each(|word| *word = damage);
            let (end, _) = run(&mut flash, Radio::new(&[], Line::Sound), 1_000);
            assert_eq!(end, End::Waiting, "word {place}: {damage:?}");
        }
    }
    let mut foreign = image;
    foreign.iter_mut().skip(7).take(1).for_each(|byte| *byte = 0x24);
    let (end, _) = run(&mut Flash::with(&foreign), Radio::new(&[], Line::Sound), 1_000);
    assert_eq!(end, End::Waiting, "its entry is somewhere else");
}

#[test]
fn a_whole_firmware_waits_only_for_requests() {
    let sound = Flash::with(&firmware(10, 0x800));
    for (line, requests, earliest) in [
        (Line::Sound, vec![], 530_u32),
        (Line::Silent, vec![], 15_000),
        (Line::Late, vec![], 10_500),
        (Line::Late, vec![(0, bytes(Request::Hold))], 20_000),
        (Line::Sound, vec![(400, bytes(Request::Hold))], 10_400),
        (Line::Sound, vec![(0, bytes(Request::Hold)), (9_900, bytes(Request::Hold))], 19_900),
        (Line::Sound, vec![(0, bytes(Request::Hold)), (5_000, bytes(Request::Start))], 5_050),
        (Line::Sound, vec![(400, bytes(Request::Restart))], 530),
        (Line::Sound, vec![(400, vec![0xF5, 9])], 530),
        (Line::Sound, vec![(400, vec![0x10, 1])], 530),
    ] {
        let (end, radio) = run(&mut sound.clone(), Radio::new(&requests, line), LIMIT);
        assert_eq!(end, End::Firmware, "{requests:X?}: it starts");
        let times = earliest..earliest.strict_add(70);
        assert!(times.contains(&radio.time), "{requests:X?}: after {} ms", radio.time);
        assert_eq!(radio.lights, [[Light::Dark; 4]], "{requests:X?}: the lights stay off");
    }
}

#[test]
fn a_loader_without_a_firmware_waits_for_good() {
    for line in [Line::Sound, Line::Silent] {
        let mut flash = Flash::new();
        let (end, radio) = run(&mut flash, Radio::new(&[], line), 300_000);
        assert_eq!(end, End::Waiting, "{line:?}: nothing to start");
        assert!((570..=590).contains(&radio.lights.len()), "{line:?}: the lights blink, {}", radio.lights.len());
        assert!(radio.lights.iter().all(|own| [[Light::Dark; 4], [Light::Lit; 4]].contains(own)), "{line:?}: together");
        assert!(flash.erased.is_empty() && flash.programs == 0, "{line:?}: nothing changes");
        let image = firmware(11, 0x800);
        assert_eq!(update(&mut flash, &image, Line::Sound).0, End::Firmware, "{line:?}: an update");
    }
}

#[test]
fn a_hold_meets_each_start_of_a_firmware_that_crashes() {
    let mut flash = Flash::with(&firmware(12, 0x800));
    let image = firmware(13, 0x900);
    for _ in 0..3_u8 {
        assert_eq!(run(&mut flash, Radio::new(&[], Line::Sound), LIMIT).0, End::Firmware, "it starts again");
    }
    let (end, radio) = update(&mut flash, &image, Line::Sound);
    assert_eq!((end, flash.firmware()), (End::Firmware, Some(image)), "another one");
    assert!(radio.answers.first().is_some_and(|&(time, _)| time < 100), "the answer comes at once");
}

#[test]
fn a_flash_that_fails_ends_the_update() {
    let (old, new) = (firmware(14, 0x800), firmware(15, 0x800));
    let mut flash = Flash { is_stuck: true, ..Flash::with(&old) };
    let first = at_once(vec![named(&new, Request::Begin), named(&new, Request::Finish)]);
    let (end, radio) = run(&mut flash, Radio::new(&first, Line::Sound), LIMIT);
    assert_eq!(outcomes(&radio), [Outcome::Failed, Outcome::Refused], "told once, then there is no update");
    assert_eq!((end, flash.firmware()), (End::Firmware, Some(old)), "the old one is still whole");
    flash.is_stuck = false;
    assert_eq!(update(&mut flash, &new, Line::Sound).0, End::Firmware, "the next update");

    let mut loader = Loader::new(Radio::new(&[], Line::Sound), Flash::new(), Software);
    assert_eq!(label(&new).map(|own| loader.begin(own)), Some(Outcome::Busy), "a begin");
    for _ in 0..SECTORS {
        loader.erase();
    }
    loader.room.is_stuck = true;
    let part = Part { data: new.get(..WORD).unwrap_or_default(), offset: 0 };
    assert_eq!(loader.write(part), Outcome::Failed, "a word is not written");
    assert_eq!(loader.write(part), Outcome::Refused, "the update has ended");
}

/// Get the changes of the lights as text, a star for one that is lit.
fn shown(radio: &Radio) -> Vec<String> {
    let text = |own: &[Light; 4]| own.iter().map(|&light| if light == Light::Lit { '*' } else { '.' }).collect();
    radio.lights.iter().map(text).collect()
}

#[test]
fn the_lights_follow_an_update() {
    let image = firmware(12, SEAL);
    let (end, radio) = update(&mut Flash::new(), &image, Line::Sound);
    let mut seen = shown(&radio);
    assert_eq!((end, seen.last().map(String::as_str)), (End::Firmware, Some("....")), "off at the end");
    // Each quarter takes longer than a period.
    let mut next = 0_usize;
    for state in ["*...", "....", "**..", "*...", "***.", "**..", "****", "***."] {
        let found = seen.iter().skip(next).position(|own| own == state);
        assert!(found.is_some(), "{state} is missing in {seen:?}");
        next = next.strict_add(found.unwrap_or(0));
    }
    seen.retain(|own| !["....", "*...", "**..", "***.", "****"].contains(&own.as_str()));
    assert!(seen.is_empty(), "from left to right: {seen:?}");
}

#[test]
fn all_lights_blink_again_when_an_update_stops() {
    let image = firmware(13, SEAL);
    let mut all = vec![bytes(Request::Hold), named(&image, Request::Begin)];
    all.extend(parts(&image).into_iter().take(400));
    let (end, radio) = run(&mut Flash::new(), Radio::new(&at_once(all), Line::Sound), 30_000);
    let seen = shown(&radio);
    assert_eq!(end, End::Waiting, "nothing to start");
    assert!(seen.iter().any(|own| own == "***."), "the half is there: {seen:?}");
    assert!(seen.iter().rev().take(8).all(|own| own == "****" || own == "...."), "it waits: {seen:?}");
}

#[test]
fn nothing_changes_under_a_seal() {
    let image = firmware(16, 0x800);
    let other = [7; WORD];
    let mut flash = Flash::new();
    let mut all = requests(&image);
    all.pop();
    let again = all.clone();
    all.extend(again);
    for offset in [0, 0x40, 0x7F0] {
        all.push((0, bytes(Request::Write(Part { data: &other, offset }))));
    }
    all.push((0, named(&image, Request::Finish)));
    all.push((0, bytes(Request::Hold)));
    let (end, radio) = run(&mut flash, Radio::new(&all, Line::Sound), LIMIT);
    assert_eq!((end, flash.firmware()), (End::Firmware, Some(image)), "it stays whole");
    assert_eq!(flash.erased.len().saturating_cast::<u32>(), SECTORS, "erased once");
    let last: Vec<_> = outcomes(&radio).into_iter().rev().take(5).collect();
    assert_eq!(
        last,
        [Outcome::Done, Outcome::Refused, Outcome::Refused, Outcome::Refused, Outcome::Failed],
        "another word ends the update"
    );
}

#[test]
fn requests_out_of_order_are_refused() {
    let (image, other) = (firmware(17, 0x800), firmware(18, 0x400));
    let begin = named(&image, Request::Begin);
    let write = |offset| bytes(Request::Write(Part { data: &[1; 32], offset }));
    for (all, expected) in [
        (vec![write(0)], vec![Outcome::Refused]),
        (vec![named(&image, Request::Finish)], vec![Outcome::Refused]),
        (vec![bytes(Request::Start)], vec![Outcome::Refused]),
        (vec![begin.clone(), write(0x7F0)], vec![Outcome::Done, Outcome::Refused]),
        (vec![begin.clone(), write(0xFFFF_FFF0)], vec![Outcome::Done, Outcome::Refused]),
        (vec![begin.clone(), write(0x7E0), write(0x7E0)], vec![Outcome::Done; 3]),
        (vec![begin.clone(), named(&image, Request::Finish)], vec![Outcome::Done, Outcome::Refused]),
        (vec![begin.clone(), named(&other, Request::Finish)], vec![Outcome::Done, Outcome::Refused]),
        (vec![begin.clone(), named(&other, Request::Begin), begin], vec![Outcome::Done; 3]),
    ] {
        let mut flash = Flash::new();
        let (end, radio) = run(&mut flash, Radio::new(&at_once(all.clone()), Line::Sound), 2_000);
        assert_eq!((end, outcomes(&radio)), (End::Waiting, expected), "{all:X?}");
        assert_eq!(flash.words.last(), Some(&Some(ERASED)), "no seal");
    }
}

#[test]
fn parts_that_are_missing_can_follow() {
    let image = firmware(19, 0x800);
    let mut all = vec![named(&image, Request::Begin)];
    all.extend(parts(&image).into_iter().skip(1).rev());
    all.push(named(&image, Request::Finish));
    all.extend(parts(&image));
    all.extend([named(&image, Request::Finish), bytes(Request::Start)]);
    let mut flash = Flash::new();
    let (end, radio) = run(&mut flash, Radio::new(&at_once(all), Line::Sound), LIMIT);
    assert_eq!((end, flash.firmware()), (End::Firmware, Some(image)), "installed");
    let refused = outcomes(&radio).iter().filter(|&&own| own == Outcome::Refused).count();
    assert_eq!(refused, 1, "only the early finish");
}

#[test]
fn a_busy_erase_is_told() {
    let image = firmware(20, 0x800);
    let mut loader = Loader::new(Radio::new(&[], Line::Sound), Flash::new(), Software);
    let begun = label(&image).map(|own| [loader.begin(own), loader.begin(own), loader.finish(own)]);
    assert_eq!(begun, Some([Outcome::Busy; 3]), "the erase runs");
    assert_eq!(loader.write(Part { data: &[1; 16], offset: 0 }), Outcome::Busy, "a write waits, too");
    for left in (0..SECTORS).rev() {
        loader.erase();
        let phase = if left == 0 { Phase::Write } else { Phase::Erase(left) };
        assert_eq!(loader.update.map(|(_, own)| own), Some(phase), "{left} left");
    }
    assert_eq!(label(&image).map(|own| loader.begin(own)), Some(Outcome::Done), "erased");
}

#[test]
fn no_order_of_requests_starts_a_broken_firmware() {
    let images = [firmware(21, 0x400), firmware(22, 0x410)];
    let mut pool: Vec<Vec<u8>> = images
        .iter()
        .flat_map(|image| {
            let mut own = parts(image);
            own.extend([named(image, Request::Begin), named(image, Request::Finish), named(image, Request::Finish)]);
            own
        })
        .collect();
    pool.extend([bytes(Request::Hold), bytes(Request::Start)]);
    let count: u32 = pool.len().saturating_cast();
    let mut noise = 99_u32;
    let mut flash = Flash::new();
    for round in 0..100_u32 {
        let mut all = Vec::new();
        for _ in 0..60_u8 {
            noise = noise.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
            let choice = noise.wrapping_shr(8).strict_rem(count);
            all.extend(pool.get(choice.saturating_cast::<usize>()).cloned());
        }
        flash.fuel = round.is_multiple_of(3).then(|| noise.wrapping_shr(20).strict_rem(200));
        flash.tear = Tear::Some;
        let (end, _) = run(&mut flash, Radio::new(&at_once(all), Line::Sound), 12_000);
        let found = flash.firmware();
        assert!(found.as_ref().is_none_or(|own| images.contains(own)), "round {round}: one of both");
        assert!(end != End::Firmware || found.is_some(), "round {round}: only a whole one starts");
    }
}
