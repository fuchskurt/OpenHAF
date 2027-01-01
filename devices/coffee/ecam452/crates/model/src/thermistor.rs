//! Boiler thermistor. The reading rises with the temperature.

use crate::units::Temperature;

/// Lowest reading of a connected sensor.
const LOWEST: u16 = 15;
/// Highest reading of a working sensor.
const HIGHEST: u16 = 1_004;

/// Hundredths of a degree at the end of the table.
const HOTTEST: i32 = 20_000;

/// Readings at 0 to 200 °C in steps of 1 K, little-endian sums of 16
/// conversions. `build.rs` has the curve of the sensor.
const TABLE: &[[u8; 2]] = include_bytes!(concat!(env!("OUT_DIR"), "/thermistor")).as_chunks().0;

const _: () = assert!(TABLE.len() == 201, "each degree has a reading");

/// Reading at the end of the table.
const LAST: u16 = match *TABLE {
    [.., last] => u16::from_le_bytes(last),
    [] => 0,
};

/// Steps of the converter for each count of 10 bits.
const FINE: u16 = 64;

/// Reading of the converter in counts of 10 bits, with a fraction.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Reading(u16);

impl Reading {
    /// Get the reading at `temperature`, from 0 to 200 °C.
    #[inline]
    #[must_use = "the reading is only computed"]
    pub const fn at(temperature: Temperature) -> Self {
        let hundredths = temperature.hundredths().saturating_cast::<u32>();
        let (degrees, share) = (hundredths.wrapping_div(100), hundredths.wrapping_rem(100));
        let Some((_, above)) = TABLE.split_at_checked(degrees.saturating_cast()) else { return Self(LAST) };
        match *above {
            [begin, end, ..] => {
                let (low, high) = (u16::from_le_bytes(begin), u16::from_le_bytes(end));
                let step = high.saturating_sub(low).saturating_cast::<u32>();
                Self(low.saturating_add(step.saturating_mul(share).wrapping_div(100).saturating_cast()))
            },
            _ => Self(LAST),
        }
    }

    /// Create from the sum of 16 conversions with 12 bits.
    #[inline]
    #[must_use = "the reading is only made"]
    pub const fn fine(sum: u16) -> Self { Self(sum) }

    /// Get the whole counts.
    #[inline]
    #[must_use = "the reading is only read"]
    pub const fn get(self) -> u16 { self.0.wrapping_div(FINE) }

    /// Create from whole counts.
    #[inline]
    #[must_use = "the reading is only made"]
    pub const fn new(number: u16) -> Self { Self(number.saturating_mul(FINE)) }

    /// Get the sum of 16 conversions with 12 bits.
    #[inline]
    #[must_use = "the sum is only read"]
    pub const fn raw(self) -> u16 { self.0 }

    /// Add counts of the converter, saturating.
    #[inline]
    #[must_use = "the reading is only computed"]
    pub const fn saturating_add(self, counts: u16) -> Self { Self(self.0.saturating_add(counts.saturating_mul(FINE))) }

    /// Subtract counts of the converter, saturating at 0.
    #[inline]
    #[must_use = "the reading is only computed"]
    pub const fn saturating_sub(self, counts: u16) -> Self { Self(self.0.saturating_sub(counts.saturating_mul(FINE))) }

    /// Get the temperature, from 0 to 200 °C also for readings that no working
    /// sensor gives.
    #[inline]
    #[must_use = "the temperature is only computed"]
    pub fn temperature(self) -> Temperature {
        let above = TABLE.partition_point(|&entry| u16::from_le_bytes(entry) <= self.0);
        let below = above.saturating_sub(1);
        // Above its end the table gives 200 °C.
        let Some(&[begin, end, ..]) = TABLE.get(below..) else { return Temperature::new(HOTTEST) };
        let (low, high) = (u16::from_le_bytes(begin), u16::from_le_bytes(end));
        let distance = u32::from(self.0.saturating_sub(low)).saturating_mul(100);
        // nonzero: each degree has a reading of its own.
        let share = distance.checked_div(high.saturating_sub(low).into()).unwrap_or(0);
        let hundredths = below.saturating_cast::<u32>().saturating_mul(100).saturating_add(share);
        Temperature::new(hundredths.saturating_cast())
    }
}

/// Fault of the sensor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SensorFault {
    /// Interrupted, which reads like cold.
    Open,
    /// Shorted, which reads like hot.
    Shorted,
}

/// Convert `reading` to a temperature, at least 0 °C.
///
/// # Errors
///
/// Returns the fault if no working sensor gives this reading.
#[inline]
pub fn temperature(reading: Reading) -> Result<Temperature, SensorFault> {
    match reading.get() {
        ..LOWEST => Err(SensorFault::Open),
        LOWEST..=HIGHEST => Ok(reading.temperature()),
        _ => Err(SensorFault::Shorted),
    }
}

#[cfg(test)]
mod tests {
    use super::{FINE, HIGHEST, LAST, LOWEST, Reading, SensorFault, TABLE, temperature};
    use crate::units::Temperature;

    /// Resistor from the sensor to ground in ohms.
    const DIVIDER: u32 = 10_000;

    #[test]
    fn the_table_rises() {
        let mut last = 0;
        for &entry in TABLE {
            let next = u16::from_le_bytes(entry);
            assert!(next.strict_sub(last) >= FINE, "{next} after {last}: each degree has a count of its own");
            last = next;
        }
        assert_eq!(last, LAST, "the last one");
    }

    #[test]
    fn the_sensor_has_its_resistance() {
        // Hundredths of a degree and ohms from the service manual of the
        // ECAM450.
        for (hundredths, resistance) in [(2_000_i32, 124_600_u32), (10_000_i32, 6_690)] {
            let whole = u32::from(u16::MAX).strict_mul(DIVIDER).strict_div(resistance.strict_add(DIVIDER));
            let shown = Reading::fine(whole.saturating_cast()).temperature();
            assert!(shown.hundredths().abs_diff(hundredths) <= 3, "{hundredths} is {shown:?}");
        }
    }

    #[test]
    fn known_readings_have_their_temperature() {
        let known: [(u16, i32); 11] = [
            (15, 0),
            (30, 0),
            (31, 49),
            (93, 2_486),
            (137, 3_502),
            (584, 9_599),
            (790, 12_976),
            (895, 15_991),
            (962, 19_888),
            (964, 20_000),
            (1_004, 20_000),
        ];
        for (reading, hundredths) in known {
            assert_eq!(temperature(Reading::new(reading)), Ok(Temperature::new(hundredths)), "{reading}");
        }
    }

    #[test]
    fn a_fraction_of_a_count_changes_the_temperature() {
        // 54677 is 146 °C, 54890 is 147 °C.
        let most = Reading::fine(54_784);
        assert_eq!((most.get(), most.temperature()), (856, Temperature::new(14_650)), "half a degree");
        assert_eq!(Reading::fine(54_688).temperature(), Temperature::new(14_605), "a sixth of a count");
        assert_eq!(Reading::fine(u16::MAX).get(), 1_023, "the highest one");
    }

    #[test]
    fn a_broken_sensor_has_no_temperature() {
        for reading in 0..LOWEST {
            assert_eq!(temperature(Reading::new(reading)), Err(SensorFault::Open), "{reading} is no cold boiler");
        }
        for reading in [HIGHEST.strict_add(1), 1_023, u16::MAX] {
            assert_eq!(temperature(Reading::new(reading)), Err(SensorFault::Shorted), "{reading}");
        }
    }

    #[test]
    fn a_higher_reading_is_never_colder() {
        let mut last = Temperature::new(0);
        for reading in LOWEST..=HIGHEST {
            let next = Reading::new(reading).temperature();
            assert!(next >= last, "{reading} after {last:?}");
            last = next;
        }
        assert_eq!(last, Temperature::from_degrees(200), "the last one");
    }

    #[test]
    fn each_whole_degree_has_its_reading() {
        for (degrees, &entry) in TABLE.iter().enumerate() {
            let celsius = Temperature::from_degrees(degrees.saturating_cast());
            let reading = Reading::at(celsius);
            assert_eq!(reading.raw(), u16::from_le_bytes(entry), "{degrees} °C");
            assert_eq!(reading.temperature(), celsius, "{reading:?}");
        }
        assert_eq!(Reading::at(Temperature::new(3_050)), Reading::fine(7_417), "between two entries");
        assert_eq!(Reading::at(Temperature::new(-5)), Reading::fine(1_935), "below the table");
        assert_eq!(Reading::at(Temperature::new(30_000)), Reading::fine(LAST), "above the table");
        assert_eq!(Reading::new(538).saturating_sub(41), Reading::new(497), "an offset down");
        assert_eq!(Reading::new(591).saturating_add(44), Reading::new(635), "an offset up");
    }
}
