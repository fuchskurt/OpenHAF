//! Boiler thermistor. The reading rises with the temperature.

use crate::units::Temperature;

/// Lowest reading of a connected sensor.
const LOWEST: u16 = 15;
/// Highest reading of a working sensor.
const HIGHEST: u16 = 1_004;

/// Hundredths of a degree at the end of the table.
const HOTTEST: i32 = 20_000;

/// Readings at 0 to 200 °C in steps of 1 K.
const TABLE: [u16; 201] = [
    30, 32, 33, 35, 37, 39, 41, 43, 45, 47, 49, 51, 54, 56, 59, 61, 64, 67, 70, 73, // 0 °C
    76, 79, 83, 86, 90, 93, 97, 101, 105, 109, 114, 118, 123, 127, 132, 137, 142, 147, 152, 157, // 20 °C
    163, 169, 174, 180, 186, 192, 198, 205, 211, 218, 224, 231, 238, 245, 252, 259, 266, 273, 281, 288, // 40 °C
    296, 303, 311, 319, 327, 335, 343, 351, 359, 367, 375, 383, 391, 399, 408, 416, 424, 432, 440, 449, // 60 °C
    457, 465, 473, 482, 490, 498, 506, 514, 522, 530, 538, 546, 553, 561, 569, 576, 584, 591, 599, 606, // 80 °C
    614, 621, 628, 635, 642, 649, 655, 662, 669, 675, 682, 688, 694, 700, 706, 712, 718, 724, 730, 735, // 100 °C
    741, 746, 752, 757, 762, 767, 772, 777, 782, 786, 791, 796, 800, 804, 809, 813, 817, 821, 825, 829, // 120 °C
    833, 837, 840, 844, 847, 851, 854, 858, 861, 864, 867, 870, 873, 876, 879, 882, 885, 887, 890, 893, // 140 °C
    895, 898, 900, 903, 905, 907, 909, 912, 914, 916, 918, 920, 922, 924, 926, 928, 929, 931, 933, 935, // 160 °C
    936, 938, 940, 941, 943, 944, 946, 947, 948, 950, 951, 952, 954, 955, 956, 957, 959, 960, 961, 962, // 180 °C
    963,
];

/// Steps of the converter for each count of 10 bits.
const FINE: u16 = 64;

/// Reading of the converter in counts of 10 bits, with a fraction.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub struct Reading(u16);

impl Reading {
    /// Get the reading at `temperature`, or the one below it.
    #[inline]
    #[must_use = "the reading is only computed"]
    pub const fn at(temperature: Temperature) -> Self {
        let hundredths = temperature.hundredths().saturating_cast::<u32>();
        let (degrees, share) = (hundredths.wrapping_div(100), hundredths.wrapping_rem(100));
        let Some((_, above)) = TABLE.split_at_checked(degrees.saturating_cast()) else {
            let [.., last] = TABLE;
            return Self::new(last);
        };
        let (low, step) = match *above {
            [low, high, ..] => (low, high.saturating_sub(low).saturating_cast::<u32>()),
            [last] => (last, 0),
            [] => (HIGHEST, 0),
        };
        Self::new(low.saturating_add(step.saturating_mul(share).wrapping_div(100).saturating_cast()))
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
        let above = TABLE.partition_point(|&entry| entry <= self.get());
        let below = above.saturating_sub(1);
        let low = TABLE.get(below).copied().unwrap_or_default();
        let high = TABLE.get(above).copied().unwrap_or(u16::MAX);
        let distance = u32::from(self.0.saturating_sub(low.saturating_mul(FINE))).saturating_mul(100);
        let step = u32::from(high.saturating_sub(low)).saturating_mul(FINE.into());
        let share = distance.checked_div(step).unwrap_or(0).min(100);
        let hundredths = below.saturating_cast::<u32>().saturating_mul(100).saturating_add(share);
        // Above its end the table gives 200 °C.
        Temperature::new(if above < TABLE.len() { hundredths.saturating_cast() } else { HOTTEST })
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
    use super::{HIGHEST, LOWEST, Reading, SensorFault, TABLE, temperature};
    use crate::units::Temperature;

    #[test]
    fn the_table_rises() {
        assert!(TABLE.array_windows().all(|&[low, high]| low < high), "each degree has a reading of its own");
    }

    #[test]
    fn known_readings_have_their_temperature() {
        let known: [(u16, i32); 11] = [
            (15, 0),
            (30, 0),
            (31, 50),
            (93, 2_500),
            (137, 3_500),
            (584, 9_600),
            (790, 12_980),
            (895, 16_000),
            (962, 19_900),
            (963, 20_000),
            (1_004, 20_000),
        ];
        for (reading, hundredths) in known {
            assert_eq!(temperature(Reading::new(reading)), Ok(Temperature::new(hundredths)), "{reading}");
        }
    }

    #[test]
    fn a_fraction_of_a_count_changes_the_temperature() {
        // 854 counts are 146 °C, 858 are 147 °C.
        let half = Reading::fine(54_784);
        assert_eq!((half.get(), half.temperature()), (856, Temperature::new(14_650)), "two counts");
        assert_eq!(Reading::fine(54_688).temperature(), Temperature::new(14_612), "half a count");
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
        for (degrees, &reading) in TABLE.iter().enumerate() {
            let celsius = Temperature::from_degrees(degrees.saturating_cast());
            assert_eq!(Reading::at(celsius).get(), reading, "{degrees} °C");
        }
        assert_eq!(Reading::at(Temperature::new(3_050)), Reading::new(116), "between two entries");
        assert_eq!(Reading::at(Temperature::new(-5)), Reading::new(30), "below the table");
        assert_eq!(Reading::at(Temperature::new(30_000)), Reading::new(963), "above the table");
        assert_eq!(Reading::new(538).saturating_sub(41), Reading::new(497), "an offset down");
        assert_eq!(Reading::new(591).saturating_add(44), Reading::new(635), "an offset up");
    }
}
