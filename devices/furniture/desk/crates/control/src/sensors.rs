//! Measurements from the readings of the converter.

use crate::hall::{Counter, Windows};
use deskshift_model::{
    legs::Legs,
    units::{Level, Steps},
};

/// Number of scans in a frame. Each reading is a mean of the converter already.
pub const SCANS: usize = 4;

/// Shift of the mean of a frame with [`SCANS`] readings.
const FRAME_SHIFT: u32 = SCANS.ilog2();

/// Readings of all inputs, one after the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Scan {
    /// Currents of the motors.
    pub currents:    Legs<Level>,
    /// Voltages of the Hall sensors.
    pub halls:       Legs<Level>,
    /// Voltages of the obstacle sensors.
    pub pressures:   Legs<Level>,
    /// Supply.
    pub supply:      Level,
    /// Temperature.
    pub temperature: Level,
}

/// Scans that are handled together.
pub type Frame = [Scan; SCANS];

/// Moving mean, in which each reading has a share of 1 / 2^`SHIFT`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mean<const SHIFT: u32>(Option<u32>);

impl<const SHIFT: u32> Mean<SHIFT> {
    /// Add a reading, which the first time is the mean.
    #[inline]
    pub fn add(&mut self, level: Level) {
        let reading = u32::from(level.get());
        let sum = self.0.unwrap_or_else(|| reading.wrapping_shl(SHIFT));
        self.0 = Some(sum.saturating_sub(sum.wrapping_shr(SHIFT)).saturating_add(reading));
    }

    /// Get the mean, 0 before the first reading.
    #[inline]
    #[must_use = "the mean is only read"]
    pub fn get(&self) -> Level { Level::new(self.0.unwrap_or(0).wrapping_shr(SHIFT).saturating_cast()) }
}

/// Measurements of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Reading {
    /// Frames in a row without a state of the Hall sensors.
    pub blind:       Legs<u16>,
    /// Mean currents of the last 1.5 ms.
    pub currents:    Legs<Level>,
    /// Whether both legs have a state of their Hall sensors.
    pub is_ready:    bool,
    /// Positions.
    pub positions:   Legs<Steps>,
    /// Voltages of the obstacle sensors.
    pub pressures:   Legs<Level>,
    /// Jumps of the Hall sensors, after which a position is wrong.
    pub skips:       Legs<u8>,
    /// Mean supply of the last 6 ms.
    pub supply:      Level,
    /// Mean temperature of the last 0.4 s.
    pub temperature: Level,
    /// Steps since the start, whatever the positions were set to.
    pub travelled:   Legs<Steps>,
}

/// Filters of all inputs.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Sensors {
    /// Counters of the legs.
    counters:    Legs<Counter>,
    /// Currents.
    currents:    Legs<Mean<2>>,
    /// Supply.
    supply:      Mean<4>,
    /// Temperature.
    temperature: Mean<10>,
}

impl Sensors {
    /// Forget all but the positions, before the sensors are off.
    #[inline]
    pub fn pause(&mut self) {
        let mut counters = self.counters.clone();
        counters.one.pause();
        counters.two.pause();
        *self = Self { counters, ..Self::default() };
    }

    /// Set the positions.
    #[inline]
    pub const fn set(&mut self, positions: Legs<Steps>) {
        self.counters.one.set(positions.one);
        self.counters.two.set(positions.two);
    }

    /// Take a `frame`.
    #[inline]
    pub fn take(&mut self, windows: &Windows, frame: &Frame) -> Reading {
        self.counters.one.count(windows, frame.iter().map(|scan| scan.halls.one));
        self.counters.two.count(windows, frame.iter().map(|scan| scan.halls.two));
        self.currents.one.add(mean(frame, |scan| scan.currents.one));
        self.currents.two.add(mean(frame, |scan| scan.currents.two));
        self.supply.add(mean(frame, |scan| scan.supply));
        self.temperature.add(mean(frame, |scan| scan.temperature));
        let counters = Legs { one: &self.counters.one, two: &self.counters.two };
        Reading {
            blind:       counters.map(Counter::blind),
            currents:    self.currents.map(|current| current.get()),
            is_ready:    counters.all(|counter| counter.is_ready()),
            positions:   counters.map(Counter::position),
            pressures:   Legs {
                one: mean(frame, |scan| scan.pressures.one),
                two: mean(frame, |scan| scan.pressures.two),
            },
            skips:       counters.map(Counter::skips),
            supply:      self.supply.get(),
            temperature: self.temperature.get(),
            travelled:   counters.map(Counter::travelled),
        }
    }
}

/// Get the mean of an input in a `frame`.
fn mean<F>(frame: &Frame, input: F) -> Level
where
    F: Fn(&Scan) -> Level,
{
    let sum = frame.iter().map(input).fold(0_u32, |sum, level| sum.saturating_add(level.get().into()));
    Level::new(sum.wrapping_shr(FRAME_SHIFT).saturating_cast())
}

#[cfg(test)]
mod tests {
    use super::{Mean, SCANS, Scan, mean};
    use deskshift_model::units::Level;

    #[test]
    fn a_frame_has_one_mean() {
        let mut frame = [Scan::default(); SCANS];
        for (number, scan) in (0_u16..).zip(&mut frame) {
            scan.supply = Level::new(number.strict_mul(100));
        }
        assert_eq!(mean(&frame, |scan| scan.supply), Level::new(150), "0 to 300");
        assert_eq!(mean(&frame, |scan| scan.temperature), Level::new(0), "another input");
    }

    #[test]
    fn a_mean_follows_its_readings() {
        let mut slow = Mean::<4>::default();
        assert_eq!(slow.get(), Level::new(0), "nothing yet");
        slow.add(Level::new(4_095));
        assert_eq!(slow.get(), Level::new(4_095), "the first one");
        for _ in 0_u8..16 {
            slow.add(Level::new(0));
        }
        assert!((1_300..1_600).contains(&slow.get().get()), "a third is left: {slow:?}");
        for _ in 0_u8..250 {
            slow.add(Level::new(2_000));
        }
        assert!(slow.get().get().abs_diff(2_000) <= 1, "at the end: {slow:?}");
    }
}
