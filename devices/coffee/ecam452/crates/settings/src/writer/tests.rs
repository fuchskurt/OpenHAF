use super::{ATTEMPTS, Access, Step, Writer};
use crate::{
    id::Id,
    image::{Section, decode, simulated},
    page::{Copies, Map, PAGE_LENGTH, Page, Stamp},
    parameters::{Condition, Parameters},
    table::{GROUPS, group},
};
use alloc::{vec, vec::Vec};
use ecam_model::{
    checksum::Software,
    record::{Parameter, Record},
    settings::Storage,
    time::Millis,
};

/// EEPROM that loses its supply after some bytes.
pub struct Memory {
    /// Pages that do not hold their bytes.
    pub broken: Vec<u16>,
    /// Content.
    pub bytes:  Vec<u8>,
    /// Number of bytes that it still writes.
    pub supply: usize,
    /// Number of writes of each page.
    pub wear:   Vec<u32>,
    /// Number of writes.
    pub writes: usize,
}

impl Memory {
    /// Whether two pages have the newest values of each group.
    pub fn is_twice(&self) -> bool { decode(&self.bytes).1.copies() == [Copies::Two; GROUPS] }

    /// Erase all pages of `group`.
    pub fn lose(&mut self, group: u8) {
        for page in self.bytes.as_chunks_mut::<PAGE_LENGTH>().0 {
            if Stamp::read(page, &mut Software).is_some_and(|(stamp, _)| stamp.group == group) {
                page.fill(0xFF);
            }
        }
    }

    /// Create one with this content.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { broken: Vec::new(), bytes, supply: usize::MAX, wear: vec![0; 128], writes: 0 }
    }

    /// Start a writer and run it until it has nothing to do or the supply is
    /// gone.
    pub fn run(&mut self, parameters: &mut Parameters, map: Map) {
        self.settle(&mut Writer::new(Millis::START, map), parameters, Millis::START);
    }

    /// Run `writer` until it has nothing to do or the supply is gone, and get
    /// the time.
    fn settle(&mut self, writer: &mut Writer, parameters: &mut Parameters, start: Millis) -> Millis {
        let mut now = start;
        for _ in 0..2_000_u16 {
            match self.step(writer, parameters, now) {
                Step::Wait(Some(due)) => now = due.max(now),
                Step::Wait(None) => return now,
                Step::Read(_) | Step::Write(_) if self.supply == 0 => return now,
                Step::Read(_) | Step::Write(_) => {},
            }
        }
        assert!(now < start, "the writer does not end");
        now
    }

    /// Do the next step of `writer`.
    fn step(&mut self, writer: &mut Writer, parameters: &mut Parameters, now: Millis) -> Step {
        let step = writer.step(now, Access::Free, parameters, &mut Software);
        match step {
            Step::Read(Section { address, length }) => {
                let start = usize::from(address);
                writer.receive(self.bytes.get(start..start.strict_add(length.into())));
            },
            Step::Wait(_) => {},
            Step::Write(page) => {
                let is_written = self.write(&page);
                writer.finish(is_written);
            },
        }
        step
    }

    /// Write `page` as far as the supply lasts, and get whether it did. The
    /// rest of a page that was begun is erased.
    fn write(&mut self, page: &Page) -> bool {
        assert_eq!(page.address().strict_rem(32), 0, "a whole page");
        let place = usize::from(page.address().strict_div(32));
        let count = PAGE_LENGTH.min(self.supply);
        self.writes = self.writes.strict_add(1);
        for wear in self.wear.iter_mut().skip(place).take(1) {
            *wear = wear.strict_add(1);
        }
        if count > 0 && !self.broken.contains(&page.address()) {
            for (into, byte) in self
                .bytes
                .as_chunks_mut::<PAGE_LENGTH>()
                .0
                .iter_mut()
                .skip(place)
                .take(1)
                .flatten()
                .zip(page.bytes().iter().take(count).chain([0xFF; PAGE_LENGTH].iter()))
            {
                *into = *byte;
            }
        }
        self.supply = self.supply.strict_sub(count);
        count == PAGE_LENGTH
    }
}

/// Generator of numbers that repeat with each run.
struct Dice(u32);

impl Dice {
    /// Get a number below `end`.
    fn below(&mut self, end: u32) -> u32 {
        self.0 ^= self.0.wrapping_shl(13);
        self.0 ^= self.0.wrapping_shr(17);
        self.0 ^= self.0.wrapping_shl(5);
        self.0.strict_rem(end)
    }
}

/// Get an EEPROM with defaults, its parameters and its writer.
fn fresh() -> (Memory, Parameters, Writer) {
    let memory = Memory::new(Vec::from(simulated(&Parameters::default())));
    let (parameters, map) = decode(&memory.bytes);
    assert_eq!(parameters.condition(), Condition::Complete, "it is readable");
    (memory, parameters, Writer::new(Millis::START, map))
}

/// Get the bytes of `number` that do not follow from other values.
fn own(parameters: &Parameters, number: u8) -> [u8; 24] {
    let mut data = [0; 24];
    if let Some(span) = group(number) {
        parameters.store(span, &mut data);
        // The percentages, the rest of the container and the last hardness.
        for (id, word) in (span.first..).zip(data.as_chunks_mut::<2>().0) {
            if matches!(id, 20..=22 | 30) {
                word.fill(0);
            }
        }
        if span.first == 1_006 {
            data.fill(0);
        }
    }
    data
}

#[test]
fn an_unchanged_eeprom_is_left_alone() {
    let (_, mut parameters, mut writer) = fresh();
    let step = writer.step(Millis::START, Access::Free, &mut parameters, &mut Software);
    assert_eq!(step, Step::Wait(None), "nothing to do");
    assert_eq!(writer.status(&parameters), Storage::Stored, "all is there");
}

#[test]
fn a_change_takes_two_pages() {
    let (mut memory, mut parameters, mut writer) = fresh();
    assert_eq!(parameters.apply(Record::Set(Parameter::new(3_005), 7)), Ok(()), "a counter");
    assert!(parameters.has_changes(), "which has to be written");
    memory.settle(&mut writer, &mut parameters, Millis::START);
    assert_eq!(memory.writes, 2, "each once");
    assert!(memory.is_twice(), "both have it");
    assert_eq!(decode(&memory.bytes).0.get(Id::new(3_005)), 7, "it is read again");
    assert_eq!(writer.status(&parameters), Storage::Stored, "it is finished");
}

#[test]
fn a_lost_supply_loses_nothing_after_every_byte() {
    let numbers = [(5, 1), (12, 3), (59, 200), (60, 0x2A), (1_001, 300), (3_000, 7), (3_040, 8), (3_068, 9)];
    let mut cut = 0_usize;
    loop {
        let (mut memory, old, mut writer) = fresh();
        let mut new = old.clone();
        for (number, value) in numbers {
            assert_eq!(new.apply(Record::Set(Parameter::new(number), value)), Ok(()), "{number}");
        }
        memory.supply = cut;
        memory.settle(&mut writer, &mut new.clone(), Millis::START);
        let is_over = memory.supply > 0;
        let (mut read, map) = decode(&memory.bytes);
        assert_eq!(read.condition(), Condition::Complete, "{cut} bytes");
        for number in 0..GROUPS.saturating_cast() {
            let is_whole = [&old, &new].iter().any(|all| own(all, number) == own(&read, number));
            assert!(is_whole, "{cut} bytes: group {number} is the old or the new one");
        }
        memory.supply = usize::MAX;
        let before = read.clone();
        memory.run(&mut read, map);
        assert!(memory.is_twice(), "{cut} bytes: the next start repairs it");
        let (last, _) = decode(&memory.bytes);
        assert!(
            (0..GROUPS.saturating_cast()).all(|number| own(&last, number) == own(&before, number)),
            "{cut} bytes: the same values"
        );
        if is_over {
            break;
        }
        cut = cut.strict_add(1);
    }
    assert!(cut > 400, "all {cut} bytes were tried");
}

#[test]
fn stored_values_survive_everything() {
    for seed in 1..=60 {
        let mut dice = Dice(seed);
        let (mut memory, mut parameters, mut writer) = fresh();
        let mut now = Millis::START;
        // All values since the last time at which everything was stored.
        let mut since = vec![parameters.clone()];
        for _ in 0..400_u16 {
            match dice.below(10) {
                0..=2 => {
                    let number = Parameter::new(3_000_u16.strict_add(dice.below(69).saturating_cast()));
                    assert_eq!(parameters.apply(Record::Add(number, 1)), Ok(()), "a counter");
                    since.push(parameters.clone());
                },
                3 => {
                    let step = writer.step(now, Access::Later, &mut parameters, &mut Software);
                    assert_eq!(step, Step::Wait(None), "a program works");
                },
                4 if dice.below(4) == 0 => {
                    // The supply is lost within the next pages.
                    memory.supply = dice.below(150).saturating_cast();
                    memory.settle(&mut writer, &mut parameters, now);
                    memory.supply = usize::MAX;
                    let (read, map) = decode(&memory.bytes);
                    assert_eq!(read.condition(), Condition::Complete, "seed {seed}");
                    for number in 0..GROUPS.saturating_cast() {
                        let is_known = since.iter().any(|all| own(all, number) == own(&read, number));
                        assert!(is_known, "seed {seed}: group {number} is older than it may be");
                    }
                    parameters = read;
                    writer = Writer::new(now, map);
                    since = vec![parameters.clone()];
                },
                _ => {
                    now = now.after(dice.below(150));
                    let _step = memory.step(&mut writer, &mut parameters, now);
                },
            }
            if writer.status(&parameters) == Storage::Stored {
                since = vec![parameters.clone()];
            }
        }
    }
}

#[test]
fn the_wear_is_spread() {
    let (mut memory, mut parameters, mut writer) = fresh();
    let mut now = Millis::START;
    for _ in 0..4_400_u32 {
        assert_eq!(parameters.apply(Record::Add(Parameter::new(3_005), 1)), Ok(()), "a counter");
        now = memory.settle(&mut writer, &mut parameters, now);
    }
    assert_eq!(decode(&memory.bytes).0.get(Id::new(3_005)), 4_400, "the last value");
    let used = memory.wear.iter().filter(|&&wear| wear > 0).count();
    let most = memory.wear.iter().copied().max();
    assert_eq!((used, memory.writes), (12, 8_800), "all pages without other values");
    assert!(most.is_some_and(|wear| wear <= 735), "{most:?} writes");
}

#[test]
fn an_incomplete_eeprom_is_never_written() {
    let (mut memory, _, _) = fresh();
    memory.lose(3);
    let (mut parameters, map) = decode(&memory.bytes);
    assert_eq!(parameters.set(Id::HARDNESS, 1), Ok(()), "a setting");
    let mut writer = Writer::new(Millis::START, map);
    let step = writer.step(Millis::new(100_000), Access::Free, &mut parameters, &mut Software);
    assert_eq!(step, Step::Wait(None), "it has nothing to do");
    assert_eq!(writer.status(&parameters), Storage::ReadOnly);
    assert!(parameters.is_faulty(), "which the control board sees");
}

#[test]
fn changes_are_collected() {
    let (mut memory, mut parameters, mut writer) = fresh();
    // A counter that changes every 50 ms for a minute.
    for round in 0..1_200_u32 {
        let now = Millis::START.after(round.strict_mul(50));
        assert_eq!(parameters.apply(Record::Add(Parameter::new(3_005), 1)), Ok(()), "a counter");
        while !matches!(memory.step(&mut writer, &mut parameters, now), Step::Wait(_)) {}
    }
    assert_eq!(memory.writes, 480, "twice in 250 ms");
}

#[test]
fn a_program_delays_the_changes() {
    let (mut memory, mut parameters, mut writer) = fresh();
    assert_eq!(parameters.set(Id::HARDNESS, 1), Ok(()), "a setting");
    let late = Millis::new(100_000);
    assert_eq!(writer.step(late, Access::Later, &mut parameters, &mut Software), Step::Wait(None), "it works");
    assert_eq!(writer.status(&parameters), Storage::Pending, "the change is not lost");
    let due = memory.settle(&mut writer, &mut parameters.clone(), late);
    assert_eq!(due, late.after(200), "afterwards it is written");
    assert_eq!(decode(&memory.bytes).0.get(Id::HARDNESS), 1, "with the new value");
}

#[test]
fn a_program_breaks_a_write_off() {
    let (mut memory, mut parameters, mut writer) = fresh();
    assert_eq!(parameters.set(Id::HARDNESS, 1), Ok(()), "a setting");
    let mut now = Millis::START;
    while memory.writes < 1 {
        if let Step::Wait(Some(due)) = memory.step(&mut writer, &mut parameters, now) {
            now = due;
        }
    }
    assert_eq!(writer.step(now, Access::Later, &mut parameters, &mut Software), Step::Wait(None), "broken off");
    assert!(writer.is_open(), "it is not finished");
    assert_eq!(decode(&memory.bytes).0.condition(), Condition::Complete, "each group has a page");
    memory.settle(&mut writer, &mut parameters, now);
    assert!(!writer.is_open() && memory.is_twice(), "afterwards it is finished");
}

#[test]
fn a_change_during_a_write_is_not_lost() {
    let (mut memory, mut parameters, mut writer) = fresh();
    for writes in 1..=4_u32 {
        let start = memory.writes;
        let mut now = Millis::new(writes.strict_mul(10_000).into());
        assert_eq!(parameters.apply(Record::Set(Parameter::new(3_005), 100)), Ok(()), "a counter");
        assert_eq!(parameters.apply(Record::Add(Parameter::new(3_006), 1)), Ok(()), "another one");
        while memory.writes < start.strict_add(writes.min(2).saturating_cast()) {
            if let Step::Wait(Some(due)) = memory.step(&mut writer, &mut parameters, now) {
                now = due;
            }
        }
        assert_eq!(parameters.apply(Record::Set(Parameter::new(3_005), writes)), Ok(()), "a change of the group");
        memory.settle(&mut writer, &mut parameters, now);
        assert_eq!(decode(&memory.bytes).0.get(Id::new(3_005)), writes, "the last value");
        assert!(memory.is_twice(), "in two pages");
    }
}

#[test]
fn a_broken_eeprom_is_given_up() {
    let (mut memory, mut parameters, mut writer) = fresh();
    memory.broken = (0..4_096).step_by(32).collect();
    assert_eq!(parameters.apply(Record::Set(Parameter::new(3_005), 7)), Ok(()), "a counter");
    memory.settle(&mut writer, &mut parameters, Millis::START);
    assert_eq!(memory.writes, usize::from(ATTEMPTS), "each attempt has another page");
    assert!(memory.wear.iter().all(|&wear| wear <= 1), "and no page a second one");
    assert!(!writer.is_open(), "nobody waits for it");
    assert_eq!(writer.status(&parameters), Storage::Failed);
    assert!(parameters.is_faulty(), "the control board sees it");
    assert_eq!(decode(&memory.bytes).0.get(Id::new(3_005)), 0, "the old value stays");
    // The next change tries again.
    memory.broken.clear();
    assert_eq!(parameters.apply(Record::Set(Parameter::new(3_005), 8)), Ok(()), "a counter");
    memory.settle(&mut writer, &mut parameters, Millis::START);
    assert_eq!(writer.status(&parameters), Storage::Stored);
    assert_eq!(decode(&memory.bytes).0.get(Id::new(3_005)), 8, "it is stored");
}

#[test]
fn broken_pages_are_left_out() {
    let (mut memory, mut parameters, mut writer) = fresh();
    memory.broken = (0..4_096).step_by(160).collect();
    for value in 1..200 {
        assert_eq!(parameters.apply(Record::Set(Parameter::new(3_005), value)), Ok(()), "a counter");
        memory.settle(&mut writer, &mut parameters, Millis::START);
        assert_eq!(writer.status(&parameters), Storage::Stored, "{value}");
        assert_eq!(decode(&memory.bytes).0.get(Id::new(3_005)), value, "it is stored");
    }
}

#[test]
fn the_sequence_has_an_end() {
    let (_, parameters, _) = fresh();
    let mut memory = Memory::new(Vec::from(simulated(&parameters)));
    let stamp = Stamp { group: 0, sequence: 0x00FF_FFFE };
    assert!(memory.write(&Page::new(100, stamp, &parameters, &mut Software)), "a very old EEPROM");
    let (mut read, map) = decode(&memory.bytes);
    let mut writer = Writer::new(Millis::START, map);
    for (value, status) in [(1, Storage::Stored), (2, Storage::Failed)] {
        assert_eq!(read.apply(Record::Set(Parameter::new(3_005), value)), Ok(()), "a counter");
        memory.settle(&mut writer, &mut read, Millis::START);
        assert_eq!(writer.status(&read), status, "{value}");
        assert_eq!(decode(&memory.bytes).0.get(Id::new(3_005)), 1, "the last one that fits");
    }
}
