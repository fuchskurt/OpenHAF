//! Physical quantities with saturating arithmetic.

/// Level of the heater's power in percent.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Level(u8);

impl Level {
    /// Full power.
    pub const FULL: Self = Self(100);
    /// No power.
    pub const OFF: Self = Self(0);

    /// Get the level in percent.
    #[inline]
    #[must_use = "the level is only read"]
    pub const fn get(self) -> u8 { self.0 }

    /// Create from percent, at most full power.
    #[inline]
    #[must_use = "the level is only made"]
    pub const fn new(percent: u8) -> Self { if percent > Self::FULL.0 { Self::FULL } else { Self(percent) } }
}

/// Mass of ground coffee in milligrams.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Milligrams(u16);

impl Milligrams {
    /// Dose for one encoder edge of thickness.
    pub const EDGE: Self = Self(237);

    /// Get the value in milligrams.
    #[inline]
    #[must_use = "the quantity is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from milligrams.
    #[inline]
    #[must_use = "the quantity is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }
}

/// Volume of water in millilitres.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Millilitres(u16);

impl Millilitres {
    /// 0 ml.
    pub const ZERO: Self = Self(0);

    /// Get the value in millilitres.
    #[inline]
    #[must_use = "the quantity is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from millilitres.
    #[inline]
    #[must_use = "the quantity is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }

    /// Add `other`, saturating.
    #[inline]
    #[must_use = "the volume is only computed"]
    pub const fn saturating_add(self, other: Self) -> Self { Self(self.0.saturating_add(other.0)) }

    /// Subtract `other`, saturating at 0.
    #[inline]
    #[must_use = "the volume is only computed"]
    pub const fn saturating_sub(self, other: Self) -> Self { Self(self.0.saturating_sub(other.0)) }
}

/// Temperature in hundredths of a degree Celsius.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Temperature(i32);

impl Temperature {
    /// Get the difference to `other` in hundredths of a kelvin, negative if
    /// this temperature is lower.
    #[inline]
    #[must_use = "the difference is only computed"]
    pub const fn above(self, other: Self) -> i32 { self.0.saturating_sub(other.0) }

    /// Create from whole degrees Celsius.
    #[inline]
    #[must_use = "the temperature is only made"]
    pub const fn from_degrees(degrees: u8) -> Self { Self(degrees.saturating_cast::<i32>().saturating_mul(100)) }

    /// Get the value in hundredths of a degree Celsius.
    #[inline]
    #[must_use = "the temperature is only read"]
    pub const fn hundredths(self) -> i32 { self.0 }

    /// Create from hundredths of a degree Celsius.
    #[inline]
    #[must_use = "the temperature is only made"]
    pub const fn new(hundredths: i32) -> Self { Self(hundredths) }

    /// Add hundredths of a kelvin.
    #[inline]
    #[must_use = "the temperature is only computed"]
    pub const fn saturating_add(self, hundredths: i32) -> Self { Self(self.0.saturating_add(hundredths)) }
}

/// Mains voltage in volts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Volts(u16);

impl Volts {
    /// Get the value in volts.
    #[inline]
    #[must_use = "the quantity is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from volts.
    #[inline]
    #[must_use = "the quantity is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }
}

/// Electrical power in watts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Watts(u16);

impl Watts {
    /// Get the value in watts.
    #[inline]
    #[must_use = "the quantity is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from watts.
    #[inline]
    #[must_use = "the quantity is only made"]
    pub const fn new(number: u16) -> Self { Self(number) }
}

#[cfg(test)]
mod tests {
    use super::{Level, Milligrams, Millilitres, Temperature, Volts};

    #[test]
    fn what_goes_in_comes_out() {
        for number in [0_u16, 1, 255, u16::MAX] {
            assert_eq!(Milligrams::new(number).get(), number, "a mass");
            assert_eq!(Millilitres::new(number).get(), number, "a volume");
            assert_eq!(Volts::new(number).get(), number, "a voltage");
            assert_eq!(Temperature::new(number.into()).hundredths(), number.into(), "a temperature");
        }
    }

    #[test]
    fn levels_are_percent() {
        for (percent, level) in [(0, 0), (1, 1), (99, 99), (100, 100), (101, 100), (u8::MAX, 100)] {
            assert_eq!(Level::new(percent).get(), level, "{percent} %");
        }
    }

    #[test]
    fn extremes_saturate() {
        let most = Millilitres::new(u16::MAX);
        assert_eq!(most.saturating_add(Millilitres::new(1)), most, "the most water");
        assert_eq!(Millilitres::new(1).saturating_sub(most), Millilitres::ZERO, "no less than none");
        assert_eq!(Temperature::new(i32::MAX).saturating_add(1), Temperature::new(i32::MAX), "the hottest");
        assert_eq!(Temperature::from_degrees(90).above(Temperature::from_degrees(95)), -500_i32, "5 K below");
    }
}
