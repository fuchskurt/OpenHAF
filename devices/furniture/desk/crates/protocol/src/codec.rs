//! Numbers of the values in a message.

use crate::frame::{Bytes, LONGEST};
use deskshift_model::{
    command::Direction,
    fault::Fault,
    legs::{Leg, Legs},
    observation::{Activity, Outcome, Readings, Refusal},
    settings::{Lock, Sensitivity, Share, Slot},
    units::{Height, Level, Milliamperes, Millivolts, Temperature},
};

/// Implement [`Code`] for the values of an enum.
macro_rules! codes {
    ($name:ty { $($value:pat => $code:literal => $made:expr),+ $(,)? }) => {
        impl Code for $name {
            fn code(self) -> u8 {
                match self {
                    $($value => $code,)+
                }
            }

            fn from_code(code: u8) -> Option<Self> {
                match code {
                    $($code => Some($made),)+
                    _ => None,
                }
            }
        }
    };
}

/// Number of a value that there is not.
const NONE: u16 = u16::MAX;

/// Bit of a movement that did not start, with its reason in the lower half.
const REFUSED: u8 = 0x10;

/// Bit of a movement that was taken back, with its reason in the lower half.
const WITHDRAWN: u8 = 0x20;

/// Value with a number in a message.
pub trait Code: Sized {
    /// Get the number.
    fn code(self) -> u8;

    /// Get the value of a number, `None` for an unknown one.
    fn from_code(code: u8) -> Option<Self>;
}

/// Reads the values of a content.
pub struct Reader<'bytes>(&'bytes [u8]);

impl<'bytes> Reader<'bytes> {
    /// Get the next byte.
    pub const fn byte(&mut self) -> Option<u8> {
        let (&first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first)
    }

    /// Finish with `value`, `None` if bytes are left.
    pub fn end<T>(self, value: T) -> Option<T> { self.0.is_empty().then_some(value) }

    /// Get the next height.
    pub const fn height(&mut self) -> Option<Wish> {
        let number = self.word()?;
        Some(if number == NONE { Wish::Default } else { Wish::Height(Height::from_tenths(number)) })
    }

    /// Get the next number with 32 bits.
    pub const fn long(&mut self) -> Option<u32> {
        let (bytes, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*bytes))
    }

    /// Read `content`.
    pub const fn new(content: &'bytes [u8]) -> Self { Self(content) }

    /// Get the next number of each leg.
    pub const fn pair(&mut self) -> Option<Legs<u16>> { Some(Legs { one: self.word()?, two: self.word()? }) }

    /// Get the next readings of the converter, `None` while it is off.
    pub fn readings(&mut self) -> Option<Measured> {
        let currents = self.pair()?.map(Milliamperes::new);
        let pressures = self.pair()?.map(Level::new);
        let supply = Millivolts::new(self.word()?);
        let temperature = Temperature::from_tenths(self.word()?.cast_signed());
        let is_off = supply == Millivolts::new(NONE);
        Some(Measured((!is_off).then_some(Readings { currents, pressures, supply, temperature })))
    }

    /// Get the next value.
    pub fn value<T>(&mut self) -> Option<T>
    where
        T: Code,
    {
        T::from_code(self.byte()?)
    }

    /// Get the next number with 16 bits.
    pub const fn word(&mut self) -> Option<u16> {
        let (bytes, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u16::from_le_bytes(*bytes))
    }
}

/// Readings of the converter, `None` while it is off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Measured(pub Option<Readings>);

/// Height that may be missing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wish {
    /// There is none.
    Default,
    /// This one.
    Height(Height),
}

impl Wish {
    /// Get the height.
    pub const fn get(self) -> Option<Height> {
        match self {
            Self::Default => None,
            Self::Height(height) => Some(height),
        }
    }
}

/// Writes the values of a content.
pub struct Writer(Bytes<LONGEST>);

impl Writer {
    /// Add a byte.
    pub fn byte(mut self, byte: u8) -> Self {
        // No message is longer than `LONGEST`, which the tests check.
        let _added: Option<()> = self.0.append(&[byte]);
        self
    }

    /// Get the content.
    pub const fn end(self) -> Bytes<LONGEST> { self.0 }

    /// Add a height, which may be missing.
    pub fn height(self, height: Option<Height>) -> Self { self.word(height.map_or(NONE, Height::get)) }

    /// Add a number with 32 bits.
    pub fn long(self, number: u32) -> Self {
        let [low, high] = [number, number.wrapping_shr(16)].map(|part| u16::try_from(part & 0xFFFF).unwrap_or(0));
        self.word(low).word(high)
    }

    /// Create an empty content.
    pub const fn new() -> Self { Self(Bytes::new()) }

    /// Add a number of each leg.
    pub fn pair(self, pair: Legs<u16>) -> Self { self.word(pair.one).word(pair.two) }

    /// Add the readings of the converter, `None` while it is off.
    pub fn readings(self, readings: Option<Readings>) -> Self {
        let words = readings.map_or([Legs::both(NONE); 3], |known| {
            [known.currents.map(Milliamperes::get), known.pressures.map(Level::get), Legs {
                one: known.supply.get(),
                two: known.temperature.get().cast_unsigned(),
            }]
        });
        words.into_iter().fold(self, Self::pair)
    }

    /// Add a value.
    pub fn value<T>(self, value: T) -> Self
    where
        T: Code,
    {
        self.byte(value.code())
    }

    /// Add a number with 16 bits.
    pub fn word(self, word: u16) -> Self {
        let [low, high] = word.to_le_bytes();
        self.byte(low).byte(high)
    }
}

codes!(Direction {
    Self::Down => 0 => Self::Down,
    Self::Up => 1 => Self::Up,
});

codes!(Lock {
    Self::Open => 0 => Self::Open,
    Self::Locked => 1 => Self::Locked,
});

codes!(Sensitivity {
    Self::Low => 1 => Self::Low,
    Self::Medium => 2 => Self::Medium,
    Self::High => 3 => Self::High,
});

codes!(Activity {
    Self::Sleeping => 0 => Self::Sleeping,
    Self::Resting => 1 => Self::Resting,
    Self::Moving(Direction::Down) => 2 => Self::Moving(Direction::Down),
    Self::Moving(Direction::Up) => 3 => Self::Moving(Direction::Up),
    Self::BackingOff(Direction::Down) => 4 => Self::BackingOff(Direction::Down),
    Self::BackingOff(Direction::Up) => 5 => Self::BackingOff(Direction::Up),
    Self::Homing => 6 => Self::Homing,
});

codes!(Fault {
    Self::Overcurrent(Leg::One) => 1 => Self::Overcurrent(Leg::One),
    Self::Overcurrent(Leg::Two) => 2 => Self::Overcurrent(Leg::Two),
    Self::CombinedCurrent => 3 => Self::CombinedCurrent,
    Self::Stall(Leg::One) => 4 => Self::Stall(Leg::One),
    Self::Stall(Leg::Two) => 5 => Self::Stall(Leg::Two),
    Self::Speed(Leg::One) => 6 => Self::Speed(Leg::One),
    Self::Speed(Leg::Two) => 7 => Self::Speed(Leg::Two),
    Self::WrongWay(Leg::One) => 8 => Self::WrongWay(Leg::One),
    Self::WrongWay(Leg::Two) => 9 => Self::WrongWay(Leg::Two),
    Self::Sensor(Leg::One) => 10 => Self::Sensor(Leg::One),
    Self::Sensor(Leg::Two) => 11 => Self::Sensor(Leg::Two),
    Self::Position(Leg::One) => 12 => Self::Position(Leg::One),
    Self::Position(Leg::Two) => 13 => Self::Position(Leg::Two),
    Self::Crooked => 14 => Self::Crooked,
    Self::HomingTime => 15 => Self::HomingTime,
    Self::Converter => 16 => Self::Converter,
    Self::Storage => 17 => Self::Storage,
    Self::Lapse => 18 => Self::Lapse,
});

codes!(Refusal {
    Self::AtTarget => 1 => Self::AtTarget,
    Self::Fault => 2 => Self::Fault,
    Self::Hot => 3 => Self::Hot,
    Self::Locked => 4 => Self::Locked,
    Self::NoReference => 5 => Self::NoReference,
    Self::NotReady => 6 => Self::NotReady,
    Self::Supply => 7 => Self::Supply,
});

impl Code for Outcome {
    fn code(self) -> u8 {
        match self {
            Self::Running => 1,
            Self::Arrived => 2,
            Self::Stopped => 3,
            Self::Expired => 4,
            Self::Obstacle => 5,
            Self::Failed => 6,
            Self::Refused(reason) => reason.code() | REFUSED,
            Self::Withdrawn(reason) => reason.code() | WITHDRAWN,
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Running),
            2 => Some(Self::Arrived),
            3 => Some(Self::Stopped),
            4 => Some(Self::Expired),
            5 => Some(Self::Obstacle),
            6 => Some(Self::Failed),
            _ => {
                let reason = Refusal::from_code(code & 0x0F)?;
                match code & 0xF0 {
                    REFUSED => Some(Self::Refused(reason)),
                    WITHDRAWN => Some(Self::Withdrawn(reason)),
                    _ => None,
                }
            },
        }
    }
}

impl Code for Share {
    fn code(self) -> u8 { self.get() }

    fn from_code(code: u8) -> Option<Self> { Self::new(code) }
}

impl Code for Slot {
    fn code(self) -> u8 { self.get() }

    fn from_code(code: u8) -> Option<Self> { Self::new(code) }
}

#[cfg(test)]
mod tests {
    use super::Code;
    use core::fmt::Debug;
    use deskshift_model::{
        command::Direction,
        fault::Fault,
        observation::{Activity, Outcome, Refusal},
        settings::{Lock, Sensitivity, Share, Slot},
    };

    /// Check that `count` numbers have a value, which has the same number.
    fn check<T>(count: usize)
    where
        T: Code + Copy + PartialEq + Debug,
    {
        let known = (0..=u8::MAX).filter_map(|code| T::from_code(code).map(|value| (code, value)));
        assert_eq!(known.clone().count(), count, "all values");
        for (code, value) in known {
            assert_eq!(value.code(), code, "{value:?}");
        }
    }

    #[test]
    fn each_value_has_one_number() {
        check::<Activity>(7);
        check::<Direction>(2);
        check::<Fault>(18);
        check::<Lock>(2);
        check::<Outcome>(20);
        check::<Refusal>(7);
        check::<Sensitivity>(3);
        check::<Share>(84);
        check::<Slot>(4);
    }
}
