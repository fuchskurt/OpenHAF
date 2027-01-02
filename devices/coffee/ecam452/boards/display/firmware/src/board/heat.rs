//! Sensor for the temperature of the chip.

use crate::board::Irqs;
use embassy_stm32::{
    Peri,
    dts::{Config, Dts, SampleTime},
    peripherals::DTS,
    rcc,
};
use embassy_time::{Duration, with_timeout};

/// Longest time of a measurement.
const LIMIT: Duration = Duration::from_millis(50);

/// Periods of the sensor that it counts for a measurement, the most that it
/// takes.
const PERIODS: i32 = 15;

/// Sensor.
pub struct Sensor {
    /// Frequency of the clock that it counts.
    clock: i32,
    /// Driver.
    own:   Dts<'static>,
}

impl Sensor {
    /// Turn the sensor on.
    pub fn new(sensor: Peri<'static, DTS>) -> Self {
        let mut config = Config::default();
        config.sample_time = SampleTime::ClockCycles15;
        let own = Dts::new(sensor, Irqs, config);
        Self { clock: rcc::frequency::<DTS>().0.saturating_cast(), own }
    }

    /// Get the temperature in °C, `None` without a measurement.
    pub async fn read(&mut self) -> Option<i16> {
        let count = with_timeout(LIMIT, self.own.read()).await.ok()?;
        let usual = Dts::factory_calibration();
        let own =
            self.clock.checked_mul(PERIODS)?.checked_div(count.into())?.checked_sub(usual.fmt0.0.try_into().ok()?)?;
        let more = own.checked_div(usual.ramp_coeff.into())?;
        more.checked_add(usual.t0.into())?.try_into().ok()
    }
}
