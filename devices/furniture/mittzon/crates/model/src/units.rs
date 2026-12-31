//! Physical quantities with saturating arithmetic.

use crate::{command::Direction, time::Span};

/// Height of the tabletop above the floor in tenths of a millimetre.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Height(u16);

impl Height {
    /// Create from whole millimetres.
    #[inline]
    #[must_use = "the quantity is only made"]
    pub const fn from_millimetres(number: u16) -> Self { Self(number.saturating_mul(10)) }

    /// Create from tenths of a millimetre.
    #[inline]
    #[must_use = "the quantity is only made"]
    pub const fn from_tenths(number: u16) -> Self { Self(number) }

    /// Get the value in tenths of a millimetre.
    #[inline]
    #[must_use = "the quantity is only read"]
    pub const fn get(self) -> u16 { self.0 }
}

/// Reading of the converter, 0 to 4095.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Level(u16);

impl Level {
    /// Create from the thresholds of the original firmware, which have 8 bits.
    #[inline]
    #[must_use = "the reading is only made"]
    pub const fn from_byte(byte: u8) -> Self { Self(byte.saturating_cast::<u16>().saturating_mul(16)) }

    /// Get the reading.
    #[inline]
    #[must_use = "the reading is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from a reading.
    #[inline]
    #[must_use = "the reading is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }

    /// Get `percent` of the reading.
    #[inline]
    #[must_use = "the reading is only computed"]
    pub const fn percent(self, percent: u8) -> Self {
        Self(
            self.0.saturating_cast::<u32>().saturating_mul(percent.saturating_cast()).div_euclid(100).saturating_cast(),
        )
    }
}

/// Current in milliamperes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Milliamperes(u16);

impl Milliamperes {
    /// Get the milliamperes.
    #[inline]
    #[must_use = "the current is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from milliamperes.
    #[inline]
    #[must_use = "the current is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }
}

/// Voltage in millivolts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Millivolts(u16);

impl Millivolts {
    /// Get the millivolts.
    #[inline]
    #[must_use = "the voltage is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from millivolts.
    #[inline]
    #[must_use = "the voltage is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }
}

/// Temperature in tenths of a degree Celsius.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Temperature(i16);

impl Temperature {
    /// Create from tenths of a degree.
    #[inline]
    #[must_use = "the temperature is only made"]
    pub const fn from_tenths(tenths: i16) -> Self { Self(tenths) }

    /// Get the tenths of a degree.
    #[inline]
    #[must_use = "the temperature is only read"]
    pub const fn get(self) -> i16 { self.0 }
}

/// Relation of the readings of a thermistor to temperatures: points that rise
/// in both values, with straight lines between them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thermistor(pub &'static [(Temperature, Level)]);

impl Thermistor {
    /// Whether a reading belongs to a temperature. One below the first point
    /// comes from an open line.
    #[inline]
    #[must_use = "the reading is only judged"]
    pub fn knows(self, level: Level) -> bool { self.0.first().is_some_and(|&(_, least)| level >= least) }

    /// Get the temperature of a reading, at most that of the last point.
    #[inline]
    #[must_use = "the temperature is only computed"]
    pub fn value(self, level: Level) -> Temperature {
        let above = self.0.iter().find(|&&(_, reading)| reading >= level).or_else(|| self.0.last());
        let below = self.0.iter().rfind(|&&(_, reading)| reading <= level).or_else(|| self.0.first());
        let (Some(&(high, top)), Some(&(low, bottom))) = (above, below) else { return Temperature::default() };
        let part = i32::from(level.0).saturating_sub(bottom.0.into());
        let width = i32::from(top.0).saturating_sub(bottom.0.into());
        let rise = i32::from(high.0).saturating_sub(low.0.into());
        let way = part.saturating_mul(rise).checked_div(width).unwrap_or(0_i32);
        Temperature(i32::from(low.0).saturating_add(way).saturating_cast())
    }
}

/// Relation of the readings of an input to milliamperes or millivolts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gauge(u32);

impl Gauge {
    /// Bits of a reading.
    const BITS: u32 = 12;

    /// Get the reading of a `value`, rounded.
    #[inline]
    #[must_use = "the reading is only computed"]
    pub const fn level(self, value: u16) -> Level {
        let scaled = value.saturating_cast::<u32>().wrapping_shl(Self::BITS);
        let rounded = scaled.saturating_add(self.0.wrapping_shr(1)).checked_div_euclid(self.0);
        Level(if let Some(level) = rounded { level.saturating_cast() } else { 0 })
    }

    /// Create from the value behind the end of the converter.
    #[inline]
    #[must_use = "the relation is only made"]
    pub const fn new(full: u32) -> Self { Self(full) }

    /// Get the value of a reading, rounded.
    #[inline]
    #[must_use = "the value is only computed"]
    pub const fn value(self, level: Level) -> u16 {
        let half = 1_u32.wrapping_shl(Self::BITS.saturating_sub(1));
        let product = level.0.saturating_cast::<u32>().saturating_mul(self.0);
        product.saturating_add(half).wrapping_shr(Self::BITS).saturating_cast()
    }
}

/// Position of a leg in steps of its Hall sensors above the reference.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Steps(i32);

impl Steps {
    /// Reference at the lower end of the leg.
    pub const REFERENCE: Self = Self(0);

    /// Get the distance to `other`.
    #[inline]
    #[must_use = "the distance is only computed"]
    pub const fn apart(self, other: Self) -> u32 { self.0.abs_diff(other.0) }

    /// Get the value in steps.
    #[inline]
    #[must_use = "the position is only read"]
    pub const fn get(self) -> i32 { self.0 }

    /// Create from steps above the reference.
    #[inline]
    #[must_use = "the position is only made"]
    pub const fn new(number: i32) -> Self { Self(number) }

    /// Get the position `steps` further in `direction`.
    #[inline]
    #[must_use = "the position is only computed"]
    pub const fn onward(self, direction: Direction, steps: u32) -> Self {
        Self(match direction {
            Direction::Down => self.0.saturating_sub_unsigned(steps),
            Direction::Up => self.0.saturating_add_unsigned(steps),
        })
    }

    /// Get the way in `direction` from here to `target`, 0 if it is not ahead.
    #[inline]
    #[must_use = "the way is only computed"]
    pub const fn way(self, direction: Direction, target: Self) -> u32 {
        let ahead = match direction {
            Direction::Down => self.0.saturating_sub(target.0),
            Direction::Up => target.0.saturating_sub(self.0),
        };
        ahead.saturating_cast()
    }
}

/// Speed of a leg in steps per second, positive in the direction of its
/// movement.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Speed(i32);

impl Speed {
    /// Get the mean speed in `direction` on the way `from` one position `to`
    /// another in this `time`.
    #[inline]
    #[must_use = "the speed is only computed"]
    pub const fn between(direction: Direction, from: Steps, to: Steps, time: Span) -> Self {
        let way = match direction {
            Direction::Down => from.0.saturating_sub(to.0),
            Direction::Up => to.0.saturating_sub(from.0),
        };
        // Units of 0.1 ms keep the product of 2000 steps within the range.
        let units: i32 = time.micros().div_euclid(100).saturating_cast();
        let speed = way.saturating_mul(10_000).checked_div(units);
        Self(if let Some(known) = speed { known } else { 0 })
    }

    /// Get the speed changed by steps per second, not below 0.
    #[inline]
    #[must_use = "the speed is only computed"]
    pub const fn change(self, steps: i32) -> Self {
        let next = self.0.saturating_add(steps);
        Self(if next < 0 { 0 } else { next })
    }

    /// Get the steps per second.
    #[inline]
    #[must_use = "the speed is only read"]
    pub const fn get(self) -> i32 { self.0 }

    /// Create from steps per second.
    #[inline]
    #[must_use = "the speed is only made"]
    pub const fn new(steps: i32) -> Self { Self(steps) }
}

/// Share of the time for which a motor is on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Duty(u16);

impl Duty {
    /// Always on.
    pub const FULL: Self = Self(4_000);
    /// Off.
    pub const OFF: Self = Self(0);

    /// Create from tenths of a percent: 988 is 98.8 % of the time.
    #[inline]
    #[must_use = "the duty is only made"]
    pub const fn from_permille(number: u16) -> Self { Self::new(Self::FULL.0.div_euclid(1_000).saturating_mul(number)) }

    /// Get the value, of which [`Self::FULL`] is the highest.
    #[inline]
    #[must_use = "the duty is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from a number, at most [`Self::FULL`].
    #[inline]
    #[must_use = "the duty is only made"]
    pub const fn new(number: u16) -> Self { if number > Self::FULL.0 { Self::FULL } else { Self(number) } }
}

#[cfg(test)]
mod tests {
    use super::{Duty, Gauge, Height, Level, Steps, Temperature, Thermistor};
    use crate::command::Direction;

    #[test]
    fn a_thermistor_has_lines_between_its_points() {
        static POINTS: [(Temperature, Level); 3] = [
            (Temperature::from_tenths(-100), Level::new(100)),
            (Temperature::from_tenths(0), Level::new(200)),
            (Temperature::from_tenths(500), Level::new(1_200)),
        ];
        for (number, tenths) in [(100, -100), (150, -50), (200, 0), (700, 250), (1_200, 500), (0, -100), (4_095, 500)] {
            assert_eq!(Thermistor(&POINTS).value(Level::new(number)), Temperature::from_tenths(tenths), "{number}");
        }
    }

    #[test]
    fn a_gauge_leads_there_and_back() {
        let gauge = Gauge::new(11_220);
        for number in 0..4_096 {
            assert_eq!(gauge.level(gauge.value(Level::new(number))), Level::new(number), "{number}");
        }
        assert_eq!((gauge.value(Level::new(4_095)), Gauge::new(0).level(5)), (11_217, Level::new(0)), "the ends");
    }

    #[test]
    fn a_way_leads_only_ahead() {
        let [low, high] = [109_i32, 10_093_i32].map(Steps::new);
        assert_eq!(low.way(Direction::Up, high), 9_984, "up");
        assert_eq!(high.way(Direction::Down, low), 9_984, "down");
        assert_eq!((low.way(Direction::Down, high), high.way(Direction::Up, low)), (0, 0), "not ahead");
        assert_eq!((low.apart(high), high.apart(low)), (9_984, 9_984), "either way");
    }

    #[test]
    fn a_step_leads_onward() {
        let start = Steps::new(5);
        assert_eq!(start.onward(Direction::Down, 9), Steps::new(-4), "below the reference");
        assert_eq!(start.onward(Direction::Up, 9), Steps::new(14), "above it");
        assert_eq!(Steps::new(i32::MAX).onward(Direction::Up, 1), Steps::new(i32::MAX), "the end stays");
    }

    #[test]
    fn values_are_scaled() {
        assert_eq!([0, 1_000, 1_200].map(Duty::from_permille), [Duty::OFF, Duty::FULL, Duty::FULL], "both ends");
        assert_eq!(Duty::from_permille(938).get(), 3_752, "a part");
        assert_eq!(Level::from_byte(215).get(), 3_440, "12 bits for 8");
        assert_eq!(Level::new(3_000).percent(80), Level::new(2_400), "a share");
        assert_eq!(Height::from_millimetres(620).get(), 6_200, "tenths");
    }
}
