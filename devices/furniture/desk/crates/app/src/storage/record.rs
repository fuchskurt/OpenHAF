//! Content of the records.

use crate::storage::Memory;
use deskshift_control::{
    desk::{Experience, Note},
    obstacle::{
        observer::Normal,
        start::{Extent, Habit},
    },
    speed::Model,
};
use deskshift_model::{
    legs::Legs,
    observation::Lifetime,
    settings::{Lock, Sensitivity, Settings, Share},
    units::{Duty, Height, Level, Speed, Steps},
};

/// Size of a record in the flash.
pub const SIZE: usize = 136;

/// Size of its content.
const CONTENT: usize = SIZE.strict_sub(8);

/// Size of a note in it.
const NOTE: usize = 24;

/// Size of the settings in it.
const SETTINGS: usize = 18;

/// Size of what the desk has learned in it.
const EXPERIENCE: usize = 84;

/// Words of a habit.
const HABIT: usize = 11;

/// Position that there is not.
const NOWHERE: i16 = i16::MIN;

/// Highest count of 24 bits.
const COUNT: u32 = 0xFF_FFFF;

/// Height that there is not.
const NONE: u16 = u16::MAX;

/// Version of the settings.
const VERSION: u8 = 1;

/// Get the content of a record.
#[must_use = "the record is only made"]
#[optimize(size)]
pub(crate) fn from_memory(memory: &Memory) -> [u8; CONTENT] {
    let Memory { ref experience, ref note, ref settings } = *memory;
    let mut content = [0; CONTENT];
    let bytes = from_note(note).into_iter().chain(from_settings(settings)).chain(from_experience(experience));
    for (into, byte) in content.iter_mut().zip(bytes) {
        *into = byte;
    }
    content
}

/// Get the values of a record.
#[must_use = "the values are only read"]
#[optimize(size)]
pub(crate) fn to_memory(content: &[u8]) -> Option<Memory> {
    let (note, rest) = content.split_first_chunk::<NOTE>()?;
    let (settings, experience) = rest.split_first_chunk::<SETTINGS>()?;
    Some(Memory {
        experience: to_experience(experience)?,
        note:       to_note(note)?,
        settings:   to_settings(settings).unwrap_or_default(),
    })
}

/// Fill a part of a record with `bytes`.
fn fill<const LENGTH: usize, B>(bytes: B) -> [u8; LENGTH]
where
    B: Iterator<Item = u8>,
{
    let mut content = [0; LENGTH];
    for (into, byte) in content.iter_mut().zip(bytes) {
        *into = byte;
    }
    content
}

/// Get the bytes of a note.
#[must_use = "the bytes are only made"]
fn from_note(note: &Note) -> [u8; NOTE] {
    let Lifetime { distance, faults, homings, movements, obstacles, worked } = note.lifetime;
    let position = |leg: fn(&Legs<Steps>) -> Steps| {
        note.place.as_ref().map_or(NOWHERE, |place| leg(place).get().saturating_cast()).cast_unsigned()
    };
    let [newest, newer, older, oldest] = note.recent;
    let recent = u16::from_le_bytes([newest, newer]);
    let words = [position(|place| place.one), position(|place| place.two), obstacles, faults, homings, recent];
    let numbers = [pack(movements, older), distance, pack(worked, oldest)];
    fill(words.into_iter().flat_map(u16::to_le_bytes).chain(numbers.into_iter().flat_map(u32::to_le_bytes)))
}

/// Get the note of its bytes.
#[must_use = "the note is only read"]
fn to_note(content: &[u8]) -> Option<Note> {
    let (head, tail) = content.split_first_chunk::<12>()?;
    let mut words = head.as_chunks::<2>().0.iter().map(|&bytes| u16::from_le_bytes(bytes));
    let mut position =
        || words.next().map(u16::cast_signed).filter(|&steps| steps != NOWHERE).map(|steps| Steps::new(steps.into()));
    let place = position().zip(position()).map(|(one, two)| Legs { one, two });
    let [obstacles, faults, homings] = [words.next()?, words.next()?, words.next()?];
    let [newest, newer] = words.next()?.to_le_bytes();
    let mut numbers = tail.as_chunks::<4>().0.iter().map(|&bytes| u32::from_le_bytes(bytes));
    let (movements, older) = unpack(numbers.next()?);
    let distance = numbers.next()?;
    let (worked, oldest) = unpack(numbers.next()?);
    let lifetime = Lifetime { distance, faults, homings, movements, obstacles, worked };
    Some(Note { is_resting: true, lifetime, number: 0, place, recent: [newest, newer, older, oldest] })
}

/// Put a `byte` behind the 24 bits of a `count`.
fn pack(count: u32, byte: u8) -> u32 {
    let [low, middle, high, _] = count.min(COUNT).to_le_bytes();
    u32::from_le_bytes([low, middle, high, byte])
}

/// Get the count and the byte of [`pack`].
const fn unpack(number: u32) -> (u32, u8) {
    let [low, middle, high, byte] = number.to_le_bytes();
    (u32::from_le_bytes([low, middle, high, 0]), byte)
}

/// Get the words of a habit, with the speed 0 if there is none.
const fn habit_words(habit: Option<Habit>) -> [u16; HABIT] {
    let Some(Habit { cruise, push, rest, seen }) = habit else { return [0; HABIT] };
    let word = i32::saturating_cast::<u16>;
    [
        word(cruise.get()),
        push.one.get(),
        push.two.get(),
        rest.one.get(),
        rest.two.get(),
        word(seen.one.current),
        word(seen.one.high),
        word(seen.one.low),
        word(seen.two.current),
        word(seen.two.high),
        word(seen.two.low),
    ]
}

/// Get the bytes of what the desk has learned.
#[must_use = "the bytes are only made"]
fn from_experience(experience: &Experience) -> [u8; EXPERIENCE] {
    let Experience { habits, models, normals, runs } = *experience;
    let word = |number: i32| number.saturating_cast::<i16>().cast_unsigned();
    let legs = models.into_iter().flat_map(|Legs { one, two }| [one, two]);
    let words = habits
        .into_iter()
        .flat_map(habit_words)
        .chain(legs.flat_map(|Model { offset, slope, ways }| [word(offset), word(slope), ways.into()]))
        .chain(normals.into_iter().flat_map(|Normal { count, fall }| [count.into(), word(fall)]))
        .chain(runs.into_iter().flat_map(|Legs { one, two }| [word(one), word(two)]));
    fill(words.flat_map(u16::to_le_bytes))
}

/// Get what the desk has learned from its bytes.
#[must_use = "the values are only read"]
fn to_experience(content: &[u8]) -> Option<Experience> {
    let mut words = content.as_chunks::<2>().0.iter().map(|&bytes| u16::from_le_bytes(bytes));
    let mut next = || words.next();
    let mut habit = || {
        let cruise = Speed::new(next()?.into());
        let push = Legs { one: Duty::new(next()?), two: Duty::new(next()?) };
        let rest = Legs { one: Level::new(next()?), two: Level::new(next()?) };
        let mut extent = || Some(Extent { current: next()?.into(), high: next()?.into(), low: next()?.into() });
        let seen = Legs { one: extent()?, two: extent()? };
        Some((cruise != Speed::default()).then_some(Habit { cruise, push, rest, seen }))
    };
    let habits = [habit()?, habit()?];
    let mut number = || Some(i32::from(next()?.cast_signed()));
    let mut model = || Some(Model { offset: number()?, slope: number()?, ways: number()?.saturating_cast() }.bounded());
    let mut legs = || Some(Legs { one: model()?, two: model()? });
    let models = [legs()?, legs()?];
    let mut normal = || Some(Normal { count: number()?.saturating_cast(), fall: number()? });
    let normals = [normal()?, normal()?];
    let mut run = || Some(Legs { one: number()?, two: number()? });
    Some(Experience { habits, models, normals, runs: [run()?, run()?] })
}

/// Get the bytes of the settings.
#[must_use = "the bytes are only made"]
fn from_settings(settings: &Settings) -> [u8; SETTINGS] {
    let Settings { descent, highest, lock, lowest, presets, sensitivity, speed } = *settings;
    let sensitivity_code = match sensitivity {
        Sensitivity::Low => 1,
        Sensitivity::Medium => 2,
        Sensitivity::High => 3,
    };
    let bytes = [VERSION, u8::from(lock == Lock::Locked), sensitivity_code, speed.get()];
    let heights = [lowest, highest].into_iter().chain(presets);
    let words = heights.map(|height| height.map_or(NONE, Height::get)).flat_map(u16::to_le_bytes);
    fill(bytes.into_iter().chain(words).chain([descent.get()]))
}

/// Get the settings of their bytes, `None` for another version.
#[must_use = "the settings are only read"]
fn to_settings(content: &[u8]) -> Option<Settings> {
    let (&[version, lock, sensitivity, speed], tail) = content.split_first_chunk::<4>()?;
    if version != VERSION {
        return None;
    }
    let descent = tail.get(12).copied().and_then(Share::new).unwrap_or_default();
    let mut heights = tail.as_chunks::<2>().0.iter().map(|&bytes| u16::from_le_bytes(bytes));
    let mut height = || heights.next().filter(|&word| word != NONE).map(Height::from_tenths);
    Some(Settings {
        descent,
        lowest: height(),
        highest: height(),
        presets: [height(), height(), height(), height()],
        lock: if lock == 0 { Lock::Open } else { Lock::Locked },
        sensitivity: match sensitivity {
            1 => Sensitivity::Low,
            2 => Sensitivity::Medium,
            _ => Sensitivity::High,
        },
        speed: Share::new(speed).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::{
        EXPERIENCE,
        from_experience,
        from_memory,
        from_note,
        from_settings,
        to_experience,
        to_memory,
        to_note,
        to_settings,
    };
    use crate::storage::Memory;
    use deskshift_control::{
        desk::{Experience, Note},
        obstacle::{
            observer::Normal,
            start::{Extent, Habit},
        },
        speed::Model,
    };
    use deskshift_model::{
        legs::Legs,
        observation::Lifetime,
        settings::{Lock, Sensitivity, Settings, Share},
        units::{Duty, Height, Level, Speed, Steps},
    };

    #[test]
    fn what_is_written_is_read() {
        let lifetime =
            Lifetime { distance: 1, faults: 2, homings: 3, movements: 0x12_3456, obstacles: 5, worked: 6 };
        for place in [None, Some(Legs { one: Steps::new(-7), two: Steps::new(10_093) })] {
            let note = Note { is_resting: true, lifetime, number: 0, place, recent: [119, 0, 255, 7] };
            assert_eq!(to_note(&from_note(&note)), Some(note), "a note");
        }
        for sensitivity in [Sensitivity::Low, Sensitivity::Medium, Sensitivity::High] {
            let settings = Settings {
                descent: Share::LEAST,
                highest: Some(Height::from_tenths(12_000)),
                lock: Lock::Locked,
                lowest: None,
                presets: [Some(Height::from_tenths(7_130)), None, None, Some(Height::from_tenths(11_210))],
                sensitivity,
                speed: Share::LEAST,
            };
            assert_eq!(to_settings(&from_settings(&settings)), Some(settings), "settings");
        }
    }

    #[test]
    fn what_is_learned_is_read_as_it_was_written() {
        let extent = |current: i32| Extent { current, high: 200, low: 4_095 };
        let habit = Habit {
            cruise: Speed::new(600),
            push:   Legs { one: Duty::new(900), two: Duty::FULL },
            rest:   Legs { one: Level::new(2_630), two: Level::new(2_624) },
            seen:   Legs { one: extent(1_000_i32), two: extent(0_i32) },
        };
        let model = |offset| Model { offset, slope: 1_900, ways: 4 };
        let legs = Legs { one: model(-700_i32), two: model(1_100_i32) };
        let experience = Experience {
            habits:  [None, Some(habit)],
            models:  [Legs::default(), legs],
            normals: [Normal { count: 200, fall: 41 }, Normal::default()],
            runs:    [Legs { one: -6_i32, two: 12_i32 }, Legs { one: 3_i32, two: 0_i32 }],
        };
        assert_eq!(to_experience(&from_experience(&experience)), Some(experience), "the same");
        assert_eq!(to_experience(&[0; EXPERIENCE]), Some(Experience::default()), "nothing");
        assert_eq!(to_experience(&[0; 71]), None, "a short record");
        let settings = Settings { speed: Share::LEAST, ..Settings::default() };
        let memory = Memory { experience, note: Note { is_resting: true, ..Note::default() }, settings };
        assert_eq!(to_memory(&from_memory(&memory)), Some(memory), "all together");
    }

    #[test]
    fn another_version_is_not_read() {
        let mut record = from_settings(&Settings::default());
        let [ref mut version, ..] = record;
        *version = 2;
        assert_eq!(to_settings(&record), None, "unknown settings");
        assert_eq!(to_note(&[0; 9]), None, "a short record");
    }
}
