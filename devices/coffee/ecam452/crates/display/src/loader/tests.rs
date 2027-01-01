use super::{Board, Cause, Hardware, Light, Lights, Loader, Memory, Next};
use crate::{
    exchange::{Block, CONTENT, Message, Program, Sender},
    flash::{Area, BLOCK, Fault, Flash, PAGE, SECTOR},
    place::{self, Label, ROOM, SEAL},
    time::{Clock, Moment},
    update::{ANSWER, Answer, DATA, Outcome, Part, REQUEST, Request, Standing},
};
use alloc::{vec, vec::Vec};
use core::cell::{Cell, RefCell, RefMut};
use ecam_model::checksum::{Checksum as _, Software};

/// Bytes of the place. What is behind them belongs to the firmware.
const PLACE: usize = 0x10_0000;

/// Bytes of the modelled flash.
const SIZE: usize = 0x11_0000;

/// Longest run in µs.
const LIMIT: u32 = 200_000_000;

/// Starts of a firmware that is confirmed.
const CONFIRMED: [u8; 4] = [0, 0xFF, 0xFF, 0];

/// Starts of a firmware that has not run.
const FRESH: [u8; 4] = [0xFF; 4];

/// Starts of a firmware that has crashed each time.
const SPENT: [u8; 4] = [0, 0, 0, 0xFF];

/// What a change does that loses its supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tear {
    /// All of it.
    All,
    /// The first half.
    Half,
    /// Nothing.
    Nothing,
    /// Some bits everywhere.
    Some,
}

/// How a flash fails.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Defect {
    /// It never ends a change.
    Endless,
    /// It does not answer.
    Missing,
    /// It is sound.
    None,
    /// Changes have no effect.
    Stuck,
}

/// Flash of the NOR type: a program only turns bits to 0.
#[derive(Clone, Debug)]
struct Nor {
    /// Content.
    bytes:  Vec<u8>,
    /// How it fails.
    defect: Defect,
    /// Erases of blocks and sectors.
    erases: (u32, u32),
    /// Changes until the supply is lost.
    fuel:   Option<u32>,
    /// Whether the supply is lost.
    is_off: bool,
    /// What the last change does then.
    tear:   Tear,
    /// End of the running change.
    until:  u32,
}

impl Nor {
    /// Change `length` bytes from `address` on.
    fn change(&mut self, address: u32, length: usize, value: impl Fn(usize, u8) -> u8) -> Result<(), Fault> {
        let is_last = self.fuel == Some(0);
        self.fuel = self.fuel.map(|fuel| fuel.saturating_sub(1));
        let start: usize = address.saturating_cast();
        for (place, byte) in self.bytes.iter_mut().skip(start).take(length).enumerate() {
            let new = value(place, *byte);
            let noise: u8 =
                place.wrapping_mul(0x9D).wrapping_add(address.count_ones().saturating_cast()).wrapping_cast();
            *byte = match self.tear {
                _ if self.defect == Defect::Stuck => *byte,
                _ if !is_last => new,
                Tear::All => new,
                Tear::Half if place < length.div_ceil(2) => new,
                Tear::Half | Tear::Nothing => *byte,
                Tear::Some => new & noise | *byte & !noise,
            };
        }
        self.is_off = is_last;
        if is_last { Err(Fault) } else { Ok(()) }
    }

    /// Put a firmware with its seal into the place.
    fn install(&mut self, firmware: &[u8], marks: [u8; 4]) {
        let [starts @ .., confirmation] = marks;
        let mut seal = b"OHD1".to_vec();
        let length: u32 = firmware.len().saturating_cast();
        for word in [1, length, Software.crc32(firmware)] {
            seal.extend_from_slice(&word.to_le_bytes());
        }
        seal.extend_from_slice(&[9, 8, 7, 0]);
        let sum = Software.crc32(&seal);
        seal.extend_from_slice(&sum.to_le_bytes());
        for (offset, content) in
            [(0, firmware), (SEAL, &seal), (SEAL.strict_add(0x100), &starts), (SEAL.strict_add(0x200), &[confirmation])]
        {
            let start = offset.saturating_cast();
            for (into, from) in self.bytes.iter_mut().skip(start).zip(content) {
                *into = *from;
            }
        }
    }

    /// Create an empty flash.
    fn new() -> Self {
        Self {
            bytes:  vec![0xFF; SIZE],
            defect: Defect::None,
            erases: (0, 0),
            fuel:   None,
            is_off: false,
            tear:   Tear::All,
            until:  0,
        }
    }

    /// Create a flash with a firmware.
    fn with(firmware: &[u8], marks: [u8; 4]) -> Self {
        let mut flash = Self::new();
        flash.install(firmware, marks);
        flash
    }
}

/// How the line between both boards fails.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Line {
    /// Blocks are lost and damaged by chance.
    Bad,
    /// The power board sends nothing.
    Silent,
    /// It is sound.
    Sound,
}

/// Step of the radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// It asks for the place.
    Begin,
    /// It asks for the check.
    Finish,
    /// It asks to stay.
    Hold,
    /// It asks nothing.
    Idle,
    /// It asks for the start.
    Start,
    /// It sends the part at this distance.
    Write(usize),
}

/// Radio module behind the power board.
#[derive(Clone, Debug)]
struct Radio {
    /// Answers.
    answers:  Vec<Answer>,
    /// Firmware that it installs.
    firmware: Vec<u8>,
    /// Longest time between two exchanges.
    gap:      u32,
    /// Label that it tells.
    label:    Option<Label>,
    /// Time of the last exchange.
    last:     u32,
    /// Line.
    line:     Line,
    /// Chance.
    noise:    u32,
    /// Exchanges until it repeats its request.
    patience: u32,
    /// Step.
    stage:    Stage,
    /// Number of the request.
    tag:      u8,
}

impl Radio {
    /// Take an answer and go on.
    fn advance(&mut self, answer: Answer) {
        self.answers.push(answer);
        self.tag = self.tag.wrapping_add(1);
        self.patience = 0;
        self.stage = match (self.stage, answer.outcome) {
            (stage, Outcome::Busy) => stage,
            (Stage::Hold, _) => Stage::Begin,
            (Stage::Begin, Outcome::Done) => Stage::Write(0),
            (Stage::Write(offset), Outcome::Done) => {
                let next = offset.strict_add(DATA);
                if next < self.firmware.len() { Stage::Write(next) } else { Stage::Finish }
            },
            (Stage::Finish, Outcome::Done) => Stage::Start,
            (Stage::Begin | Stage::Write(_) | Stage::Finish | Stage::Start | Stage::Idle, _) => Stage::Idle,
        };
    }

    /// Get the next chance in eight.
    const fn chance(&mut self) -> bool {
        self.noise = self.noise.wrapping_mul(0x0001_9660).wrapping_add(0x3C6E_F35F).rotate_left(7);
        self.noise.trailing_zeros() >= 3
    }

    /// Exchange a block at this time.
    fn exchange(&mut self, time: u32, block: &Block) -> Block {
        if self.last > 0 {
            self.gap = self.gap.max(time.strict_sub(self.last));
        }
        self.last = time;
        if self.line == Line::Silent {
            return [0xFF; _];
        }
        let is_lost = self.line == Line::Bad && self.chance();
        if let Some((sender, message)) = Message::read(block, &mut Software)
            && !is_lost
        {
            assert_eq!(sender.program, Program::Loader, "the loader sends");
            if message.kind() == ANSWER && message.tag() == self.tag {
                let answer = Answer::read(message.content());
                assert!(answer.is_some(), "a valid answer");
                if let Some(own) = answer {
                    self.advance(own);
                }
            }
        }
        let message = if self.patience == 0 { self.request() } else { Message::NONE };
        self.patience = self.patience.checked_sub(1).unwrap_or(5);
        let mut answer = message.to_block(Sender::default(), &mut Software);
        if self.line == Line::Bad && self.chance() {
            answer.iter_mut().skip(40).take(1).for_each(|byte| *byte ^= 4);
        }
        answer
    }

    /// Create a module that installs `firmware`, if there is one.
    fn new(firmware: &[u8], stage: Stage) -> Self {
        Self {
            answers: Vec::new(),
            firmware: firmware.to_vec(),
            gap: 0,
            label: Label::new(firmware.len().saturating_cast(), Software.crc32(firmware), [1, 2, 3]),
            last: 0,
            line: Line::Sound,
            noise: 1,
            patience: 0,
            stage,
            tag: 1,
        }
    }

    /// Get the request of this step.
    fn request(&self) -> Message {
        let mut buffer = [0; CONTENT];
        let request = match self.stage {
            Stage::Idle => return Message::NONE,
            Stage::Hold => Some(Request::Hold),
            Stage::Begin => self.label.map(Request::Begin),
            Stage::Write(offset) => self.firmware.get(offset..).map(|rest| {
                let data = rest.get(..DATA).unwrap_or(rest);
                Request::Write(Part { data, offset: offset.saturating_cast() })
            }),
            Stage::Finish => self.label.map(Request::Finish),
            Stage::Start => Some(Request::Start),
        };
        request.and_then(|own| Message::new(REQUEST, self.tag, own.write(&mut buffer))).unwrap_or(Message::NONE)
    }
}

/// Board with its supply on.
struct World {
    /// Flash.
    flash:  RefCell<Nor>,
    /// Lights.
    lights: Cell<Lights>,
    /// Radio module.
    radio:  RefCell<Radio>,
    /// Time in µs.
    time:   Cell<u32>,
}

/// RAM, whose writes can have no effect.
#[derive(Debug)]
struct Ram {
    /// Content.
    bytes:  Vec<u8>,
    /// Whether a bit of it is stuck.
    is_bad: bool,
}

/// End of a run.
#[derive(Clone, PartialEq, Eq, Debug)]
enum End {
    /// The supply was lost.
    Cut,
    /// It started this firmware.
    Firmware(Vec<u8>),
    /// The time was over.
    Waits,
}

impl Board for &World {
    #[inline]
    fn exchange(&mut self, block: &Block) -> Option<Block> {
        let answer = self.radio.borrow_mut().exchange(self.time.get(), block);
        self.time.update(|time| time.strict_add(780));
        Some(answer)
    }

    #[inline]
    fn show(&mut self, lights: Lights) { self.lights.set(lights); }
}

impl Clock for &World {
    #[inline]
    fn now(&mut self) -> Moment {
        self.time.update(|time| time.strict_add(50));
        Moment::new(self.time.get())
    }
}

impl Flash for &World {
    #[inline]
    fn erase(&mut self, area: Area, address: u32) -> Result<(), Fault> {
        let mut flash = self.ready()?;
        let size = match area {
            Area::Block => BLOCK,
            Area::Sector => SECTOR,
        };
        claim(address.is_multiple_of(size), "an erase begins at its part");
        flash.until = self.time.get().strict_add(if area == Area::Block { 150_000 } else { 45_000 });
        let (ref mut blocks, ref mut sectors) = flash.erases;
        let count = if area == Area::Block { blocks } else { sectors };
        *count = count.strict_add(1);
        flash.change(address, size.saturating_cast(), |_, _| 0xFF)
    }

    #[inline]
    fn is_busy(&mut self) -> Result<bool, Fault> {
        let flash = self.flash.borrow();
        match flash.defect {
            _ if flash.is_off => Err(Fault),
            Defect::Missing => Err(Fault),
            Defect::Endless => Ok(flash.until > 0),
            Defect::None | Defect::Stuck => Ok(flash.until > self.time.get()),
        }
    }

    #[inline]
    fn open(&mut self) -> Result<(), Fault> {
        let mut flash = self.flash.borrow_mut();
        flash.until = 0;
        if flash.is_off || flash.defect == Defect::Missing { Err(Fault) } else { Ok(()) }
    }

    #[inline]
    fn program(&mut self, address: u32, bytes: &[u8]) -> Result<(), Fault> {
        let mut flash = self.ready()?;
        let inside: usize = address.strict_rem(0x100).saturating_cast();
        claim(inside.strict_add(bytes.len()) <= PAGE, "a program stays in its page");
        flash.until = self.time.get().strict_add(700);
        flash.change(address, bytes.len(), |place, old| old & bytes.get(place).copied().unwrap_or(0xFF))
    }

    #[inline]
    fn read(&mut self, address: u32, bytes: &mut [u8]) -> Result<(), Fault> {
        let flash = self.ready()?;
        self.time.update(|time| time.strict_add(bytes.len().strict_div(2).saturating_cast()));
        let start: usize = address.saturating_cast();
        for (into, from) in bytes.iter_mut().zip(flash.bytes.iter().skip(start)) {
            *into = *from;
        }
        Ok(())
    }
}

impl Memory for Ram {
    #[inline]
    fn content(&self, length: u32) -> &[u8] { self.bytes.get(..length.saturating_cast::<usize>()).unwrap_or_default() }

    #[inline]
    fn write(&mut self, offset: u32, bytes: &[u8]) {
        for (into, from) in self.bytes.iter_mut().skip(offset.saturating_cast()).zip(bytes) {
            *into = if self.is_bad { *from | 1 } else { *from };
        }
    }
}

impl World {
    /// Turn the supply on.
    fn new(flash: Nor, radio: Radio) -> Self {
        Self {
            flash:  RefCell::new(Nor { is_off: false, until: 0, ..flash }),
            lights: Cell::new([Light::Dark; 4]),
            radio:  RefCell::new(radio),
            time:   Cell::new(0),
        }
    }

    /// Get the flash, which answers only without a running change.
    fn ready(&self) -> Result<RefMut<'_, Nor>, Fault> {
        let flash = self.flash.borrow_mut();
        if flash.is_off || flash.defect == Defect::Missing {
            return Err(Fault);
        }
        claim(flash.until <= self.time.get(), "nothing comes before the end of a change");
        Ok(flash)
    }

    /// Run the loader until it starts a firmware or for this time.
    fn run(&self, cause: Cause, limit: u32, is_bad: bool) -> End {
        let memory = Ram { bytes: vec![0; ROOM.saturating_cast()], is_bad };
        let mut loader = Loader::new(Hardware { board: self, checksum: Software, flash: self, memory }, cause);
        let end = self.time.get().strict_add(limit);
        while self.time.get() < end {
            if loader.pass() == Next::Firmware {
                let mut bytes = loader.release().memory.bytes;
                // It tells its length there.
                let length = bytes.get(8..).and_then(|rest| rest.first_chunk()).copied().map_or(0, u32::from_le_bytes);
                bytes.truncate(length.saturating_cast());
                return End::Firmware(bytes);
            }
            if self.flash.borrow().is_off {
                return End::Cut;
            }
        }
        End::Waits
    }

    /// Get the flash back.
    fn stop(self) -> Nor { self.flash.into_inner() }
}

/// Check what the loader promises.
fn claim(is_kept: bool, promise: &str) {
    assert!(is_kept, "{promise}");
}

/// Make a firmware that can start.
fn firmware(seed: u32, length: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    for word in [0x2002_0000, 0x2400_0101, length] {
        bytes.extend_from_slice(&u32::to_le_bytes(word));
    }
    let mut noise = seed;
    while bytes.len() < length.saturating_cast() {
        noise = noise.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        bytes.extend_from_slice(&noise.rotate_left(9).to_le_bytes());
    }
    bytes
}

/// Run a loader once without a radio module.
fn start(flash: &Nor) -> (End, Nor) {
    let world = World::new(flash.clone(), Radio::new(&[], Stage::Idle));
    let end = world.run(Cause::Reset, 2_000_000, false);
    (end, world.stop())
}

/// Install a firmware by the radio module.
fn update(flash: &Nor, firmware: &[u8], line: Line) -> (End, Nor, Radio) {
    let world = World::new(flash.clone(), Radio { line, ..Radio::new(firmware, Stage::Hold) });
    let end = world.run(Cause::Reset, LIMIT, false);
    let radio = world.radio.borrow().clone();
    (end, world.stop(), radio)
}

#[test]
fn updates_follow_each_other() {
    let mut flash = Nor::new();
    flash.bytes.iter_mut().skip(PLACE).for_each(|byte| *byte = 0xA5);
    for round in 0..4_u32 {
        let new = firmware(round, 0x1234_u32.strict_add(round.strict_mul(0x400)));
        let (end, mut after, radio) = update(&flash, &new, Line::Sound);
        assert!(end == End::Firmware(new.clone()), "round {round}: {:?}", radio.answers.last());
        assert_eq!(after.bytes.get(..new.len()), Some(new.as_slice()), "round {round}");
        assert!(after.bytes.iter().skip(PLACE).all(|&byte| byte == 0xA5), "the pictures stay");
        assert!(radio.gap < 12_000, "{} µs between two exchanges", radio.gap);
        let last = radio.answers.last().copied();
        assert_eq!(last.map(|answer| (answer.version, answer.standing)), Some(([1, 2, 3], Standing::Fresh)));
        after.install(&new, CONFIRMED);
        flash = after;
    }
}

#[test]
fn a_long_firmware_is_erased_in_blocks() {
    let mut flash = Nor::new();
    flash.bytes.fill(0);
    let new = firmware(1, ROOM);
    let (end, after, radio) = update(&flash, &new, Line::Sound);
    assert!(end == End::Firmware(new), "it starts");
    assert_eq!(after.erases, (12, 1), "blocks, and the sector of the seal");
    assert!(radio.gap < 12_000, "{} µs between two exchanges", radio.gap);
    let progress: Vec<u16> = radio.answers.iter().map(|answer| answer.progress).filter(|&own| own > 0).collect();
    assert!(progress.len() > 10 && progress.is_sorted(), "the progress only grows");
    assert!(progress.iter().all(|&own| own <= 1_000), "up to the end");
    let rest = |from, to: usize| after.bytes.get(from..to).unwrap_or_default();
    assert!(rest(0xC_0000, 0xF_F000).iter().all(|&byte| byte == 0), "nothing behind the firmware changes");
    assert!(rest(PLACE, SIZE).iter().all(|&byte| byte == 0), "nor behind the place");
}

#[test]
fn a_part_that_reads_as_empty_is_erased_too() {
    for (length, erases) in [(0x1000, (0, 2)), (0x1004, (0, 3)), (0x1_0000, (1, 1)), (0x1_1004, (1, 3))] {
        let new = firmware(1, length);
        let (end, after, _) = update(&Nor::new(), &new, Line::Sound);
        assert!(end == End::Firmware(new), "it starts");
        assert_eq!(after.erases, erases, "blocks and sectors for {length:#X} bytes");
    }
}

#[test]
fn lost_and_damaged_blocks_are_repeated() {
    for noise in 1..20 {
        let new = firmware(noise, 0x1400);
        let radio = Radio { line: Line::Bad, noise, ..Radio::new(&new, Stage::Hold) };
        let world = World::new(Nor::new(), radio);
        assert!(world.run(Cause::Supply, LIMIT, false) == End::Firmware(new), "chance {noise}");
    }
}

#[test]
fn an_update_comes_after_a_cut_at_any_change() {
    let [old, new] = [firmware(1, 0x1100), firmware(3, 0x1204)];
    for (name, flash) in [
        ("empty", Nor::new()),
        ("confirmed", Nor::with(&old, CONFIRMED)),
        ("fresh", Nor::with(&old, FRESH)),
        ("spent", Nor::with(&old, SPENT)),
    ] {
        for tear in [Tear::All, Tear::Half, Tear::Nothing, Tear::Some] {
            let mut cuts = 0;
            loop {
                let weak = Nor { fuel: Some(cuts), tear, ..flash.clone() };
                let (end, after, _) = update(&weak, &new, Line::Sound);
                if end != End::Cut {
                    assert!(end == End::Firmware(new.clone()), "{name}: it starts without a cut");
                    break;
                }
                let sound = Nor { fuel: None, ..after };
                let (next, _) = start(&sound);
                let is_whole = [&old, &new].into_iter().any(|bytes| next == End::Firmware(bytes.clone()));
                assert!(is_whole || next == End::Waits, "{name}: no broken firmware after {tear:?} at change {cuts}");
                // The supply is lost again, soon after the update has begun
                // anew.
                let (_, twice, _) = update(&Nor { fuel: Some(cuts.strict_rem(5)), ..sound }, &new, Line::Sound);
                let (last, _, _) = update(&Nor { fuel: None, ..twice }, &new, Line::Sound);
                assert!(last == End::Firmware(new.clone()), "{name}: an update after {tear:?} at change {cuts}");
                cuts = cuts.strict_add(1);
            }
            assert!(cuts > 30, "{name}: {cuts} changes");
        }
    }
}

#[test]
fn a_firmware_that_crashes_uses_its_starts_up() {
    let [old, new] = [firmware(1, 0x400), firmware(2, 0x800)];
    let mut now = Nor::with(&new, FRESH);
    for round in 0..3_u8 {
        let (end, after) = start(&now);
        assert!(end == End::Firmware(new.clone()), "start {round}");
        now = after;
    }
    let (end, after) = start(&now);
    assert!(end == End::Waits, "then it waits for an update");
    assert_eq!(after.bytes, now.bytes, "without a change");
    let (last, _, radio) = update(&now, &old, Line::Sound);
    assert!(last == End::Firmware(old), "which comes");
    let hold = radio.answers.iter().find(|own| own.outcome == Outcome::Done);
    assert_eq!(hold.map(|own| (own.command, own.standing, own.version)), Some((1, Standing::Spent, [0; 3])));
}

#[test]
fn a_cut_at_the_mark_of_a_start_uses_it_up() {
    let own = firmware(2, 0x800);
    for tear in [Tear::All, Tear::Half, Tear::Some] {
        let mut flash = Nor::with(&own, FRESH);
        for round in 0..3_u8 {
            let (end, after) = start(&Nor { fuel: Some(0), tear, ..flash });
            assert!(end == End::Cut, "cut {round}");
            flash = Nor { fuel: None, ..after };
        }
        assert!(start(&flash).0 == End::Waits, "{tear:?}");
    }
}

#[test]
fn a_cut_at_the_confirmation_leaves_a_whole_firmware() {
    let own = firmware(2, 0x800);
    for (tear, standing) in [
        (Tear::All, Standing::Confirmed),
        (Tear::Half, Standing::Confirmed),
        (Tear::Some, Standing::Confirmed),
        (Tear::Nothing, Standing::Fresh),
    ] {
        let weak = Nor { fuel: Some(0), tear, ..Nor::with(&own, [0, 0xFF, 0xFF, 0xFF]) };
        let world = World::new(weak, Radio::new(&[], Stage::Idle));
        assert_eq!(place::confirm(&mut &world, &mut &world), Err(Fault), "the supply is lost");
        let (end, after) = start(&Nor { fuel: None, ..world.stop() });
        assert!(end == End::Firmware(own.clone()), "{tear:?}");
        let (_, _, radio) = update(&after, &own, Line::Sound);
        let hold = radio.answers.iter().find(|answer| answer.outcome == Outcome::Done);
        assert_eq!(hold.map(|answer| answer.standing), Some(standing), "{tear:?}");
    }
}

#[test]
fn a_damaged_firmware_does_not_start() {
    let [old, new] = [firmware(1, 0x2400), firmware(2, 0x2800)];
    let flash = Nor::with(&old, CONFIRMED);
    assert!(start(&flash).0 == End::Firmware(old), "the whole one");
    for offset in [0, 4, 0x23FF, 0xF_F000, 0xF_F004, 0xF_F008, 0xF_F00C, 0xF_F010, 0xF_F017] {
        let mut damaged = flash.clone();
        damaged.bytes.iter_mut().skip(offset).take(1).for_each(|byte| *byte ^= 1);
        assert!(start(&damaged).0 == End::Waits, "a wrong bit at {offset:#X}");
        let (end, _, _) = update(&damaged, &new, Line::Sound);
        assert!(end == End::Firmware(new.clone()), "and an update repairs it");
    }
}

#[test]
fn a_missing_flash_is_told_and_tried_again() {
    let new = firmware(1, 0x400);
    let radio = Radio::new(&new, Stage::Begin);
    let world = World::new(Nor { defect: Defect::Missing, ..Nor::new() }, radio);
    for _ in 0..8_u8 {
        assert!(world.run(Cause::Reset, 250_000, false) == End::Waits, "there is none");
        let lights = world.lights.get();
        assert!(lights == [Light::Lit; 4] || lights == [Light::Dark; 4], "all lights blink");
    }
    let answer = world.radio.borrow().answers.last().map(|own| own.outcome);
    assert_eq!(answer, Some(Outcome::Failed), "an update is refused");
    world.flash.borrow_mut().defect = Defect::None;
    world.radio.borrow_mut().stage = Stage::Hold;
    assert!(world.run(Cause::Reset, LIMIT, false) == End::Firmware(new), "then it comes");
}

#[test]
fn a_flash_that_fails_ends_the_update() {
    let [old, new] = [firmware(1, 0x400), firmware(2, 0x1000)];
    for (defect, is_kept) in [(Defect::Endless, false), (Defect::Stuck, true)] {
        let mut flash = Nor { defect, ..Nor::new() };
        flash.bytes.fill(0xF0);
        flash.install(&old, CONFIRMED);
        let world = World::new(flash, Radio::new(&new, Stage::Hold));
        let end = if is_kept { End::Firmware(old.clone()) } else { End::Waits };
        assert!(world.run(Cause::Reset, 60_000_000, false) == end, "{defect:?}: what the flash still has");
        let answers = world.radio.borrow().answers.clone();
        assert_eq!(answers.last().map(|own| own.outcome), Some(Outcome::Failed), "{defect:?}");
        let sound = Nor { defect: Defect::None, ..world.stop() };
        assert!(update(&sound, &new, Line::Sound).0 == End::Firmware(new.clone()), "{defect:?}: and then it works");
    }
}

#[test]
fn the_loader_waits_for_requests_only_for_a_while() {
    let own = firmware(1, 0x400);
    let flash = Nor::with(&own, CONFIRMED);
    for (cause, line, stage, from, to) in [
        (Cause::Reset, Line::Silent, Stage::Idle, 300, 320),
        (Cause::Reset, Line::Sound, Stage::Idle, 300, 320),
        (Cause::Supply, Line::Silent, Stage::Idle, 10_000, 10_020),
        (Cause::Supply, Line::Sound, Stage::Idle, 1_030, 1_050),
        (Cause::Reset, Line::Sound, Stage::Hold, 10_000, 10_100),
        (Cause::Supply, Line::Sound, Stage::Start, 50, 200),
    ] {
        let radio = Radio { label: None, line, ..Radio::new(&[], stage) };
        let world = World::new(flash.clone(), radio);
        assert!(world.run(cause, LIMIT, false) == End::Firmware(own.clone()), "{cause:?} {line:?} {stage:?}");
        let millis = world.time.get().strict_div(1_000);
        assert!((from..to).contains(&millis), "{cause:?} {line:?} {stage:?}: {millis} ms");
    }
}

#[test]
fn an_empty_loader_shows_that_it_waits() {
    let world = World::new(Nor::new(), Radio::new(&[], Stage::Idle));
    let mut seen = Vec::new();
    assert!(world.run(Cause::Reset, 400_000, false) == End::Waits, "nothing starts");
    for _ in 0..40_u8 {
        assert!(world.run(Cause::Reset, 400_000, false) == End::Waits, "nothing starts");
        let lights = world.lights.get();
        assert_eq!(lights.iter().filter(|&&light| light == Light::Lit).count(), 1, "one light");
        seen.push(lights);
    }
    seen.dedup();
    assert!(seen.len() > 4, "one after the other");
}

#[test]
fn a_loader_without_a_firmware_waits_for_an_update_for_good() {
    let new = firmware(1, 0x800);
    let world = World::new(Nor::new(), Radio { line: Line::Silent, ..Radio::new(&new, Stage::Hold) });
    assert!(world.run(Cause::Supply, 100_000_000, false) == End::Waits, "a power board that is silent");
    world.radio.borrow_mut().line = Line::Sound;
    assert!(world.run(Cause::Supply, LIMIT, false) == End::Firmware(new), "and then answers");
}

#[test]
fn a_firmware_that_is_not_the_announced_one_has_no_seal() {
    let mut foreign = firmware(2, 0x800);
    foreign.iter_mut().skip(7).take(1).for_each(|byte| *byte = 0x08);
    for (bytes, sum) in [(firmware(2, 0x800), 1), (foreign.clone(), Software.crc32(&foreign))] {
        let label = Label::new(0x800, sum, [1, 2, 3]);
        let flash = Nor::with(&firmware(1, 0x400), CONFIRMED);
        let world = World::new(flash, Radio { label, ..Radio::new(&bytes, Stage::Hold) });
        assert!(world.run(Cause::Reset, 40_000_000, false) == End::Waits, "nothing starts");
        let last = world.radio.borrow().answers.last().map(|own| (own.command, own.outcome));
        assert_eq!(last, Some((5, Outcome::Refused)), "the check finds it");
        assert!(world.stop().bytes.iter().skip(0xF_F000).take(0x1000).all(|&byte| byte == 0xFF), "no seal");
    }
}

#[test]
fn a_damaged_copy_does_not_start() {
    let flash = Nor::with(&firmware(1, 0x400), CONFIRMED);
    let world = World::new(flash, Radio::new(&[], Stage::Idle));
    assert!(world.run(Cause::Reset, 20_000_000, true) == End::Waits, "a bit of the RAM is stuck");
}

#[test]
fn another_begin_replaces_the_first_one() {
    let new = firmware(1, 0x2000);
    let mut flash = Nor::new();
    flash.bytes.fill(0);
    let world = World::new(flash, Radio::new(&firmware(2, 0x1_0000), Stage::Begin));
    let memory = Ram { bytes: vec![0; 0x2000], is_bad: false };
    let hardware = Hardware { board: &world, checksum: Software, flash: &world, memory };
    let mut loader = Loader::new(hardware, Cause::Reset);
    while world.radio.borrow().answers.last().is_none_or(|own| own.progress == 0) {
        assert_eq!(loader.pass(), Next::Again, "it erases");
    }
    let tag = world.radio.borrow().tag;
    *world.radio.borrow_mut() = Radio { tag, ..Radio::new(&new, Stage::Begin) };
    while loader.pass() == Next::Again {
        assert!(world.time.get() < LIMIT, "it ends");
    }
    assert!(loader.release().memory.bytes == new, "the second one starts");
}

#[test]
fn no_order_of_requests_starts_a_broken_firmware() {
    let [old, new, other] = [firmware(1, 0x800), firmware(2, 0x0C00), firmware(3, 0x1800)];
    let flash = Nor::with(&old, CONFIRMED);
    for seed in 1..40 {
        let mut chance = Radio { noise: seed, ..Radio::new(&[], Stage::Idle) };
        let world = World::new(flash.clone(), Radio::new(&new, Stage::Idle));
        let memory = Ram { bytes: vec![0; 0x2000], is_bad: false };
        let hardware = Hardware { board: &world, checksum: Software, flash: &world, memory };
        let mut loader = Loader::new(hardware, Cause::Reset);
        for _ in 0..3_000_u32 {
            if chance.chance() {
                let mut radio = world.radio.borrow_mut();
                let (bytes, stage) = match chance.noise.wrapping_shr(28) {
                    0 => (&other, Stage::Begin),
                    1 => (&new, Stage::Begin),
                    2 => (&other, Stage::Finish),
                    3 => (&new, Stage::Finish),
                    4 => (&new, Stage::Start),
                    part => (&new, Stage::Write(DATA.strict_mul(part.saturating_cast::<usize>().strict_sub(5)))),
                };
                let tag = radio.tag;
                *radio = Radio { tag, last: world.time.get(), ..Radio::new(bytes, stage) };
            }
            if loader.pass() == Next::Firmware {
                break;
            }
            world.time.update(|time| time.strict_add(500));
        }
        drop(loader);
        let after = world.stop();
        assert_eq!(after.bytes.get(PLACE..), flash.bytes.get(PLACE..), "chance {seed}: the rest stays");
        let (end, _) = start(&after);
        let is_whole = [&old, &new, &other].into_iter().any(|bytes| end == End::Firmware(bytes.clone()));
        assert!(is_whole || end == End::Waits, "chance {seed}");
        assert!(update(&after, &new, Line::Sound).0 == End::Firmware(new.clone()), "chance {seed}: an update comes");
    }
}
