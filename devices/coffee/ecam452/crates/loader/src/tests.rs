use super::{
    Cause,
    GAP,
    LAST,
    LONG_WINDOW,
    LONGEST,
    Loader,
    PAGE,
    PAGES,
    PATIENCE,
    Port,
    ROOM,
    Room,
    SEAL,
    SHORTEST,
    WINDOW,
    checksum::{Software, crc32},
};
use alloc::{collections::VecDeque, vec, vec::Vec};
use core::mem;
use ecam_protocol::packet::BAUD as PORT;

/// Time in ms after which a loader that still waits fails the test.
const FOREVER: u32 = 10_000_000;

/// Line with bytes that arrive at their times.
#[derive(Debug, Default)]
struct Line {
    /// Bytes that arrive, with their times.
    input:  VecDeque<(u32, u8)>,
    /// Bytes that are sent.
    output: Vec<u8>,
    /// Count of the clock at the start.
    start:  u32,
    /// Time since the start.
    time:   u32,
}

impl Port for &mut Line {
    #[inline]
    fn now(&mut self) -> u32 { self.start.wrapping_add(self.time) }

    #[inline]
    fn receive(&mut self, until: u32) -> Option<u8> {
        assert!(self.time < FOREVER, "the loader waits forever");
        let left = u32::try_from(until.wrapping_sub(self.now()).cast_signed()).unwrap_or(0);
        let end = self.time.strict_add(left);
        match self.input.front() {
            Some(&(at, byte)) if at <= end => {
                self.time = self.time.max(at);
                self.input.pop_front();
                Some(byte)
            },
            Some(_) | None => {
                self.time = end;
                None
            },
        }
    }

    #[inline]
    fn send(&mut self, bytes: &[u8]) { self.output.extend_from_slice(bytes); }
}

/// Flash that loses its supply after some changes.
#[derive(Clone, Debug)]
struct Flash {
    /// Content.
    bytes:  Vec<u8>,
    /// Whether the chip cannot start the content.
    dead:   bool,
    /// Checks of a written seal until one finds an error.
    doubt:  Option<u32>,
    /// Offset of the entry in the content.
    entry:  usize,
    /// Erases of each page.
    erases: Vec<u32>,
    /// Changes until the supply is lost.
    fuel:   u32,
    /// Page whose erase has no effect.
    stuck:  Option<usize>,
    /// Whether the change without supply is done by half.
    torn:   bool,
    /// Place of a double word that is not erased or not written well.
    weak:   Option<usize>,
}

impl Flash {
    /// Whether there is energy for a change.
    const fn burn(&mut self) -> bool {
        let is_on = self.fuel > 0;
        self.fuel = self.fuel.saturating_sub(1);
        is_on
    }

    /// Get the erases of all pages.
    fn worn(&self) -> u32 { self.erases.iter().fold(0, |all, &count| all.strict_add(count)) }
}

impl Room for &mut Flash {
    #[inline]
    fn content(&self) -> &[u8] { &self.bytes }

    #[inline]
    fn erase(&mut self, page: usize) {
        let start = page.strict_mul(PAGE);
        let half = PAGE.strict_div(2);
        self.erases.iter_mut().skip(page).take(1).for_each(|count| *count = count.strict_add(1));
        if self.stuck == Some(page) {
        } else if self.burn() {
            self.weak = self.weak.filter(|place| place.strict_div(PAGE) != page);
            self.bytes.iter_mut().skip(start).take(PAGE).for_each(|byte| *byte = 0xFF);
        } else if mem::take(&mut self.torn) {
            self.weak = Some(start.strict_add(half));
            self.bytes.iter_mut().skip(start).take(half).for_each(|byte| *byte = 0xFF);
        } else {
            // Without supply nothing changes.
        }
    }

    #[inline]
    fn is_sound(&mut self) -> bool {
        if !self.bytes.ends_with(&[0xFF; 8])
            && let Some(left) = self.doubt
        {
            self.doubt = left.checked_sub(1).filter(|&rest| rest > 0);
            if self.doubt.is_none() {
                return false;
            }
        }
        // An error anywhere counts, as if all of it had been read.
        self.weak.is_none_or(|place| self.bytes.get(place) == Some(&0xFF))
    }

    #[inline]
    fn is_startable(&self, length: usize) -> bool { !self.dead && self.entry < length }

    #[inline]
    fn program(&mut self, offset: usize, bytes: [u8; 8]) {
        if self.weak == Some(offset) {
            return;
        }
        let is_on = self.burn();
        let is_torn = !is_on && mem::take(&mut self.torn);
        let target = self.bytes.get_mut(offset..offset.strict_add(8));
        assert!(target.is_some(), "in the room");
        let Some(place) = target else { return };
        if is_on {
            assert_eq!(place, [0xFF; 8], "a double word is written once");
            place.copy_from_slice(&bytes);
        } else if is_torn {
            place.iter_mut().zip(bytes).take(4).for_each(|(into, byte)| *into = byte);
            self.weak = Some(offset);
        } else {
            // Without supply nothing changes.
        }
    }
}

/// Create an erased flash.
fn flash() -> Flash {
    Flash {
        bytes:  vec![0xFF; ROOM],
        dead:   false,
        doubt:  None,
        entry:  8,
        erases: vec![0; PAGES],
        fuel:   u32::MAX,
        stuck:  None,
        torn:   false,
        weak:   None,
    }
}

/// Get a firmware of this length that differs with the `seed`.
fn firmware(length: usize, seed: u8) -> Vec<u8> {
    (0..length).map(|place| u8::try_from(place.strict_rem(251)).unwrap_or(0).wrapping_mul(seed)).collect()
}

/// Get the frame of a request.
fn frame(kind: u8, number: usize, content: &[u8]) -> Vec<u8> {
    let mut bytes = vec![kind, u8::try_from(number).unwrap_or(0xFF), 0x5A, 0xA5];
    bytes.extend_from_slice(content);
    let sum = crc32(&mut Software::default(), &bytes);
    bytes.extend_from_slice(&sum.to_le_bytes());
    bytes
}

/// Get the request for the page of a firmware with this number.
fn page(image: &[u8], number: usize) -> Vec<u8> {
    let mut content = vec![0xFF; PAGE];
    content.iter_mut().zip(image.iter().skip(number.strict_mul(PAGE))).for_each(|(into, &byte)| *into = byte);
    frame(b'P', number, &content)
}

/// Get the request for a seal with this length over the start of `content`.
fn seal(content: &[u8], length: usize) -> Vec<u8> {
    let sum = crc32(&mut Software::default(), content.get(..length).unwrap_or_default());
    frame(b'S', 0, &[u32::try_from(length).unwrap_or(0).to_le_bytes(), sum.to_le_bytes()].concat())
}

/// Get all requests for a firmware.
fn requests(image: &[u8]) -> Vec<Vec<u8>> {
    let mut all = vec![frame(b'H', 0, &[])];
    all.extend((0..image.len().div_ceil(PAGE)).map(|number| page(image, number)));
    all.push(seal(image, image.len()));
    all
}

/// Get the states of the answers.
fn states(line: &Line) -> Vec<u8> { line.output.chunks(8).filter_map(|answer| answer.get(2).copied()).collect() }

/// Run the loader with frames at their times, on a clock with this count at
/// the start, until it starts the firmware.
fn serve(flash: &mut Flash, start: u32, frames: &[(u32, Vec<u8>)]) -> Line {
    let mut line = Line { start, ..Line::default() };
    for frame in frames {
        line.input.extend(frame.1.iter().map(|&byte| (frame.0, byte)));
    }
    Loader { checksum: Software::default(), port: &mut line, room: flash }.run(Cause::Reset);
    line
}

/// Give each frame a time, 100 ms after the one before.
fn spread(frames: Vec<Vec<u8>>) -> Vec<(u32, Vec<u8>)> { (10..).step_by(100).zip(frames).collect() }

/// Start the loader, send these frames one after the other, and get the line
/// and whether it has started the firmware.
fn run(flash: &mut Flash, frames: &[Vec<u8>]) -> (Line, bool) {
    let mut line = Line::default();
    let mut at = 10;
    for bytes in frames {
        line.input.extend(bytes.iter().map(|&byte| (at, byte)));
        at = at.strict_add(100);
    }
    let is_started = {
        // A loader without a firmware waits forever: the line ends the test.
        let mut loader = Loader { checksum: Software::default(), port: &mut line, room: &mut *flash };
        if loader.is_whole() || frames.last().is_some_and(|last| last.first() == Some(&b'S')) && flash_can(&loader) {
            loader.run(Cause::Reset);
            true
        } else {
            false
        }
    };
    (line, is_started)
}

/// Whether the flash has energy for all changes.
fn flash_can(loader: &Loader<&mut Line, &mut Flash, Software>) -> bool { loader.room.fuel > 100_000 }

/// Give the frames to the loader without the end of [`Loader::run`].
fn feed(flash: &mut Flash, frames: &[Vec<u8>]) {
    let mut line = Line::default();
    line.input.extend(frames.iter().flatten().map(|&byte| (1, byte)));
    let mut loader = Loader { checksum: Software::default(), port: &mut line, room: flash };
    let mut buffer = [0; LONGEST];
    let mut is_blank = false;
    for _ in frames {
        let request = loader.receive(&mut buffer, 100);
        let content = buffer.get(4..).unwrap_or_default().to_vec();
        match request {
            Some(super::Request::Page(page)) => drop((loader.write(page, &content, &mut is_blank), ())),
            Some(super::Request::Seal) => drop((content.first_chunk().map(|seal| loader.close(*seal)), ())),
            Some(super::Request::Hold) | None => {},
        }
    }
}

#[test]
fn a_firmware_is_installed_and_replaced() {
    let mut chip = flash();
    for (length, seed) in [(5_000, 1), (SEAL, 3), (100, 7), (SEAL.strict_sub(8), 5), (5_000, 1)] {
        let image = firmware(length, seed);
        let (line, is_started) = run(&mut chip, &requests(&image));
        assert!(is_started, "{length}: it starts");
        assert_eq!(chip.bytes.get(..length), Some(&*image), "{length}: the same");
        let states: Vec<u8> = line.output.chunks(8).filter_map(|answer| answer.get(2).copied()).collect();
        assert!(states.iter().skip(1).all(|state| state & 1 == 1), "{length}: each is done: {states:?}");
        assert_eq!(states.last(), Some(&3), "{length}: and whole");
        assert!(
            states.iter().skip(1).rev().skip(1).all(|state| state & 2 == 0),
            "{length}: not whole before: {states:?}"
        );
        for (request, answer) in requests(&image).iter().zip(line.output.chunks(8)) {
            let head = [request.first().map(|kind| kind | 0x80), request.get(1).copied()];
            assert_eq!(answer.get(..2), Some(&head.map(Option::unwrap_or_default)[..]), "{length}: kind and number");
            assert_eq!(answer.get(3), Some(&1), "{length}: version");
        }
        assert!(line.output.chunks(8).all(|answer| {
            answer
                .split_last_chunk::<4>()
                .is_some_and(|(head, sum)| crc32(&mut Software::default(), head).to_le_bytes() == *sum)
        }));
    }
}

#[test]
fn a_whole_firmware_outlasts_wrong_requests() {
    let mut chip = flash();
    let (_, _) = run(&mut chip, &requests(&firmware(9_000, 1)));
    let before = chip.bytes.clone();
    for wrong in
        [frame(b'P', PAGES, &vec![1; PAGE]), frame(b'S', 0, &[8, 0, 0, 0, 1, 2, 3, 4]), frame(b'S', 0, &[0xFF; 8])]
    {
        let mut line = Line::default();
        line.input.extend(wrong.into_iter().map(|byte| (10, byte)));
        line.input.push_back((1_000_000, 0));
        Loader { checksum: Software::default(), port: &mut line, room: &mut chip }.run(Cause::Reset);
        assert!(line.time <= PATIENCE.strict_add(100), "it starts after {} ms", line.time);
        assert_eq!(chip.bytes, before, "nothing changes");
    }
}

#[test]
fn a_whole_firmware_starts_soon() {
    let mut chip = flash();
    let (_, _) = run(&mut chip, &requests(&firmware(9_000, 1)));
    let noise = vec![vec![0x00_u8, 0x07, 0x01, 0x02, 0x03, 0x04, 0x05, 0x00]];
    for (frames, time) in [
        (vec![], 0..=WINDOW),
        (noise, 0..=WINDOW.strict_add(60)),
        (vec![frame(b'H', 0, &[])], PATIENCE..=PATIENCE.strict_add(100)),
    ] {
        let mut line = Line::default();
        line.input.extend(frames.concat().into_iter().map(|byte| (10, byte)));
        line.input.push_back((1_000_000, 0));
        Loader { checksum: Software::default(), port: &mut line, room: &mut chip }.run(Cause::Reset);
        assert!(time.contains(&line.time), "{} ms", line.time);
    }
}

#[test]
fn a_lost_supply_never_leaves_a_wrong_firmware() {
    let (old, new) = (firmware(9_000, 1), firmware(7_000, 3));
    let mut chip = flash();
    let (_, _) = run(&mut chip, &requests(&old));
    let mut last = 0;
    for fuel in 0.. {
        let mut broken = Flash { fuel, ..chip.clone() };
        feed(&mut broken, &requests(&new));
        let is_over = broken.fuel > 0;
        broken.fuel = u32::MAX;
        let mut line = Line::default();
        let is_whole = Loader { checksum: Software::default(), port: &mut line, room: &mut broken }.is_whole();
        if is_whole {
            let is_old = broken.bytes.get(..9_000) == Some(&*old);
            let is_new = broken.bytes.get(..7_000) == Some(&*new);
            assert!(is_old || is_new, "after {fuel} changes: one of both");
        }
        let (_, is_started) = run(&mut broken, &requests(&new));
        assert!(is_started && broken.bytes.get(..7_000) == Some(&*new), "after {fuel} changes: it can be repeated");
        last = fuel;
        if is_over {
            break;
        }
    }
    assert!(last > 800, "each change was the last one: {last}");
}

#[test]
fn a_lost_supply_in_the_page_of_the_seal_never_leaves_a_wrong_firmware() {
    for (before, after, torn) in [(SEAL, SEAL, true), (SEAL, SEAL.strict_sub(8), false)] {
        let old = firmware(before, 1);
        let mut new = firmware(after, 1);
        new.iter_mut().skip(PAGE.strict_mul(LAST.strict_sub(1))).for_each(|byte| *byte = byte.wrapping_mul(3) ^ 1);
        // The other pages are the same and do not change.
        let frames = [page(&new, LAST.strict_sub(1)), page(&new, LAST), seal(&new, after)];
        let mut chip = flash();
        let (_, _) = run(&mut chip, &requests(&old));
        let mut last = 0;
        for fuel in 0.. {
            let mut broken = Flash { fuel, torn, ..chip.clone() };
            feed(&mut broken, &frames);
            let is_over = broken.fuel > 0;
            broken.fuel = u32::MAX;
            let mut line = Line::default();
            let is_whole = Loader { checksum: Software::default(), port: &mut line, room: &mut broken }.is_whole();
            if is_whole {
                let is_old = broken.bytes.get(..before) == Some(&*old);
                let is_new = broken.bytes.get(..after) == Some(&*new);
                assert!(is_old || is_new, "{after}, after {fuel} changes: one of both");
            }
            let (_, is_started) = run(&mut broken, &frames);
            assert!(is_started && broken.bytes.get(..after) == Some(&*new), "{after}, after {fuel} changes: again");
            assert!(broken.weak.is_none(), "{after}, after {fuel} changes: written well");
            last = fuel;
            if is_over {
                break;
            }
        }
        assert!(last > 500, "{after}: each change was the last one: {last}");
    }
}

#[test]
fn a_weak_double_word_is_written_again() {
    let image = firmware(9_000, 1);
    let mut whole = flash();
    let (_, _) = run(&mut whole, &requests(&image));
    for place in [0, 2_048, 8_992, SEAL] {
        let mut chip = Flash { weak: Some(place), ..whole.clone() };
        let mut line = Line::default();
        let is_whole = Loader { checksum: Software::default(), port: &mut line, room: &mut chip }.is_whole();
        assert_eq!(is_whole, chip.bytes.get(place) == Some(&0xFF), "{place}: right bits are not enough");
        let (_, is_started) = run(&mut chip, &requests(&image));
        assert!(is_started && chip.weak.is_none(), "{place}: erased and written again");
    }
    let mut empty = Flash { weak: Some(SEAL), ..flash() };
    feed(&mut empty, &requests(&image));
    assert!(empty.weak.is_none(), "a seal that is refused");
    let (_, is_started) = run(&mut empty, &requests(&image));
    assert!(is_started, "the second time");
}

#[test]
fn only_the_room_for_the_firmware_changes() {
    let mut chip = flash();
    let page = vec![1; PAGE];
    for number in [PAGES, 200, 255] {
        feed(&mut chip, &[frame(b'P', number, &page)]);
        assert!(chip.bytes.iter().all(|&byte| byte == 0xFF), "page {number}");
    }
    let mut damaged = frame(b'P', 0, &page);
    damaged.iter_mut().skip(90).take(1).for_each(|byte| *byte ^= 1);
    feed(&mut chip, &[damaged]);
    assert!(chip.bytes.iter().all(|&byte| byte == 0xFF), "a damaged page");
    feed(&mut chip, &[frame(b'P', PAGES.strict_sub(1), &page)]);
    assert_eq!(chip.bytes.get(SEAL..), Some(&[0xFF; 8][..]), "a page cannot make a seal");
}

#[test]
fn a_wrong_seal_does_not_count() {
    let mut chip = flash();
    let mut all = requests(&firmware(5_000, 1));
    let wrong = [4_996_u32.to_le_bytes(), 7_u32.to_le_bytes()].concat();
    for seal in [wrong, vec![0; 8], vec![0xFF; 8]] {
        all.pop();
        all.push(frame(b'S', 0, &seal));
        feed(&mut chip, &all);
        let mut line = Line::default();
        assert!(!Loader { checksum: Software::default(), port: &mut line, room: &mut chip }.is_whole(), "{seal:?}");
    }
}

#[test]
fn the_clock_wraps() {
    let image = firmware(9_000, 1);
    let far = u32::MAX.strict_div(2);
    for start in
        [0, u32::MAX, u32::MAX.strict_sub(WINDOW), u32::MAX.strict_sub(PATIENCE), far, far.strict_sub(PATIENCE)]
    {
        let mut chip = flash();
        let line = serve(&mut chip, start, &spread(requests(&image)));
        assert_eq!(states(&line).last(), Some(&3), "{start}: installed");
        assert_eq!(serve(&mut chip, start, &[]).time, WINDOW, "{start}: without a request");
        let hold = frame(b'H', 0, &[]);
        let early = serve(&mut chip, start, &[(WINDOW.strict_sub(100), hold.clone())]);
        assert_eq!(early.time, WINDOW.strict_sub(100).strict_add(PATIENCE), "{start}: in time");
        let late = serve(&mut chip, start, &[(WINDOW.strict_add(1), hold)]);
        assert_eq!((late.time, late.output.len()), (WINDOW, 0), "{start}: too late");
    }
}

#[test]
fn a_line_without_a_pause_does_not_hold_a_whole_firmware() {
    let mut chip = flash();
    let (_, _) = run(&mut chip, &requests(&firmware(9_000, 1)));
    let before = chip.bytes.clone();
    // The heads of a page and of a hold, without their checksums.
    let noise = [b'P', 3, 0x5A, 0xA5, 0x00, 0x07, 0x01, 0x02, b'H', 0, 0x5A, 0xA5, 0x11, 0x22, 0x33, 0x44];
    let mut line = Line::default();
    line.input.extend((0..2_000).flat_map(|at| noise.into_iter().cycle().take(50).map(move |byte| (at, byte))));
    Loader { checksum: Software::default(), port: &mut line, room: &mut chip }.run(Cause::Reset);
    assert!(line.time <= WINDOW.strict_add(GAP), "it starts after {} ms", line.time);
    assert!(line.output.is_empty(), "no answer");
    assert_eq!(chip.bytes, before, "nothing changes");
}

#[test]
fn only_the_first_hold_in_a_row_holds_a_whole_firmware() {
    let image = firmware(9_000, 1);
    let mut chip = flash();
    let (_, _) = run(&mut chip, &requests(&image));
    let hold = frame(b'H', 0, &[]);
    let wrong = frame(b'S', 0, &[8, 0, 0, 0, 1, 2, 3, 4]);
    for period in [40, 4_900] {
        let holds: Vec<_> = (10..60_000).step_by(period).map(|at| (at, hold.clone())).collect();
        let line = serve(&mut chip, 0, &holds);
        assert_eq!(line.time, PATIENCE.strict_add(10), "each {period} ms: it starts");
        assert!(states(&line).iter().all(|&state| state == 3), "each {period} ms: each has an answer");
        assert_eq!(states(&line).len(), holds.iter().filter(|&&(at, _)| at <= line.time).count(), "each {period} ms");
    }
    let refused = [(10, hold.clone()), (50, hold.clone()), (4_000, wrong), (8_000, hold.clone()), (12_000, hold)];
    let mixed = serve(&mut chip, 0, &refused);
    assert_eq!(
        (mixed.time, states(&mixed)),
        (PATIENCE.strict_add(8_000), vec![3, 3, 2, 3, 3]),
        "a seal and a hold after it"
    );

    let mut empty = flash();
    let mut frames: Vec<_> = (10..60_000).step_by(40).map(|at| (at, frame(b'H', 0, &[]))).collect();
    frames.extend((60_000..).step_by(100).zip(requests(&image)));
    let waiting = serve(&mut empty, 0, &frames);
    assert!(states(&waiting).iter().take(1_500).all(|&state| state == 1), "without a firmware it waits");
    assert_eq!(states(&waiting).last(), Some(&3), "and takes one");
}

#[test]
fn a_request_is_found_after_a_pause() {
    let image = firmware(9_000, 1);
    let noise = [0x00, 0x07, 0x01, 0x02, b'P', 3, 0x5A, 0xA5, 0x11, 0x22, 0x33];
    let more = GAP.strict_add(1);
    let mut chip = flash();
    let mut frames = Vec::new();
    for (at, request) in (10_u32..).step_by(200).zip(requests(&image)) {
        frames.push((at, noise.to_vec()));
        // A page that is broken off.
        frames.push((at.strict_add(more), page(&image, 1).into_iter().take(1_000).collect()));
        frames.push((at.strict_add(more.strict_mul(2)), request));
    }
    let line = serve(&mut chip, 0, &frames);
    assert_eq!(states(&line), [1, 1, 1, 1, 1, 1, 3], "each request has its answer");
    assert_eq!(chip.bytes.get(..9_000), Some(&*image), "installed");

    for (pause, answers) in [(GAP, 0_usize), (more, 1)] {
        let hold = frame(b'H', 0, &[]);
        let after = serve(&mut chip, 0, &[(10, noise.to_vec()), (pause.strict_add(10), hold)]);
        assert_eq!(after.output.len(), answers.strict_mul(8), "a pause of {pause} ms");
    }
}

#[test]
fn pages_come_in_any_order() {
    let (old, new, other) = (firmware(SEAL, 5), firmware(SEAL, 3), firmware(SEAL, 7));
    let mut chip = flash();
    let (_, _) = run(&mut chip, &requests(&old));
    assert!(chip.erases.iter().all(|&count| count == 1), "an empty flash: {:?}", chip.erases);

    let mut frames = vec![frame(b'H', 0, &[])];
    for number in (0..PAGES).rev() {
        frames.push(page(&new, number));
        frames.push(page(&new, number));
    }
    frames.extend([page(&new, LAST), page(&new, 0), seal(&new, SEAL)]);
    chip.erases.fill(0);
    let line = serve(&mut chip, 0, &spread(frames));
    assert!(states(&line).iter().skip(1).rev().skip(1).all(|&state| state == 1), "each page is done");
    assert_eq!(states(&line).last(), Some(&3), "whole");
    assert_eq!(chip.bytes.get(..SEAL), Some(&*new), "installed");
    assert!(chip.erases.iter().all(|&count| count == 1), "each page is erased once: {:?}", chip.erases);

    let mut missing = requests(&other);
    let left_out = missing.remove(6);
    missing.extend([left_out, seal(&other, SEAL)]);
    chip.erases.fill(0);
    let late = serve(&mut chip, 0, &spread(missing));
    assert_eq!(states(&late).iter().rev().take(3).collect::<Vec<_>>(), [&3, &1, &0], "no seal without each page");
    assert_eq!(chip.bytes.get(..SEAL), Some(&*other), "installed");
    assert!(chip.erases.iter().all(|&count| count == 1), "each page is erased once: {:?}", chip.erases);

    chip.erases.fill(0);
    let same = serve(&mut chip, 0, &spread(requests(&other)));
    assert_eq!(states(&same).last(), Some(&3), "the same again");
    assert_eq!((chip.worn(), chip.erases.last()), (1, Some(&1)), "only the seal is erased");
}

#[test]
fn a_seal_counts_only_with_a_whole_firmware() {
    let image = firmware(9_000, 1);
    let mut refused = 0_u32;
    for doubt in 1..=8 {
        let mut chip = Flash { doubt: Some(doubt), ..flash() };
        let mut frames = requests(&image);
        frames.extend([page(&image, 0), seal(&image, 9_000)]);
        let line = serve(&mut chip, 0, &spread(frames));
        let all = states(&line);
        assert_eq!(all.last(), Some(&3), "{doubt}: it starts whole");
        assert_ne!(all.get(6), Some(&1), "{doubt}: a seal is not done without it: {all:?}");
        refused = refused.strict_add(u32::from(all.len() > 7));
    }
    assert!(refused > 2, "some checks failed: {refused}");
}

#[test]
fn no_page_changes_under_a_seal() {
    let (old, new) = (firmware(9_000, 1), firmware(9_000, 3));
    let mut chip = flash();
    let (_, _) = run(&mut chip, &requests(&old));
    let before = chip.bytes.clone();
    chip.stuck = Some(LAST);
    let line = serve(&mut chip, 0, &[(10, page(&new, 0))]);
    assert_eq!(states(&line), [2], "not done, and still whole");
    assert_eq!(line.time, PATIENCE.strict_add(10), "the old one starts");
    assert_eq!(chip.bytes, before, "nothing changes");
}

#[test]
fn another_seal_does_not_replace_a_seal() {
    for length in [SEAL, 9_000] {
        let image = firmware(length, 3);
        let mut chip = flash();
        let (_, _) = run(&mut chip, &requests(&image));
        let before = chip.clone();
        let frames = [seal(&image, length.strict_sub(16)), seal(&image, SHORTEST), seal(&image, length)];
        let line = serve(&mut chip, 0, &spread(frames.to_vec()));
        assert_eq!(states(&line), [2, 2, 3], "{length}: only its own seal");
        assert_eq!((&chip.bytes, &chip.erases), (&before.bytes, &before.erases), "{length}: nothing changes");
    }
}

#[test]
fn a_firmware_that_cannot_start_gets_no_seal() {
    let image = firmware(9_000, 3);
    let mut chip = Flash { dead: true, ..flash() };
    feed(&mut chip, &requests(&image));
    let mut line = Line::default();
    assert!(!Loader { checksum: Software::default(), port: &mut line, room: &mut chip }.is_whole(), "not whole");
    assert!(chip.bytes.ends_with(&[0xFF; 8]), "the seal is not written");
    chip.dead = false;
    let again = serve(&mut chip, 0, &[(10, seal(&image, image.len()))]);
    assert_eq!(states(&again), [3], "with a stack and an entry it is sealed and starts");
}

#[test]
fn a_seal_covers_the_entry() {
    let image = firmware(9_000, 3);
    let mut chip = Flash { entry: SHORTEST, ..flash() };
    let mut frames = requests(&image);
    frames.pop();
    frames.extend([seal(&image, SHORTEST), seal(&image, SHORTEST.strict_add(4))]);
    let line = serve(&mut chip, 0, &spread(frames));
    assert_eq!(states(&line).get(6..), Some(&[0, 3][..]), "only the seal with the entry in its bytes");
}

#[test]
fn a_firmware_has_a_plausible_length() {
    let image = firmware(9_000, 1);
    let mut chip = flash();
    let mut frames = requests(&image);
    frames.pop();
    let mut beyond = chip.bytes.clone();
    beyond.extend([0xFF; 8]);
    frames.extend([0, 4, SHORTEST.strict_sub(4), 8_998, 8_999].map(|length| seal(&image, length)));
    frames.extend([seal(&beyond, SEAL.strict_add(4)), seal(&beyond, ROOM), seal(&image, SHORTEST)]);
    let line = serve(&mut chip, 0, &spread(frames));
    assert_eq!(states(&line).get(6..), Some(&[0, 0, 0, 0, 0, 0, 0, 3][..]), "only the last one");
}

#[test]
fn the_port_of_the_radio_module_has_one_baud_rate() {
    assert_eq!(super::BAUD, PORT, "the loader and the firmware");
}

#[test]
fn a_module_that_starts_with_the_supply_has_more_time() {
    let (mut chip, hold) = (flash(), frame(b'H', 0, &[]));
    let installed = serve(&mut chip, 0, &spread(requests(&firmware(9_000, 1))));
    assert_eq!(states(&installed).last(), Some(&3), "installed");
    for (at, time, answers) in
        [(None, LONG_WINDOW, 0), (Some(3_900), PATIENCE.strict_add(3_900), 1), (Some(4_001), LONG_WINDOW, 0)]
    {
        let mut line = Line::default();
        if let Some(moment) = at {
            line.input.extend(hold.iter().map(|&byte| (moment, byte)));
        }
        Loader { checksum: Software::default(), port: &mut line, room: &mut chip }.run(Cause::Supply);
        assert_eq!((line.time, states(&line).len()), (time, answers), "a request at {at:?} ms");
    }
}
