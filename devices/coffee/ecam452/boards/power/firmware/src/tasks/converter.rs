//! Measures boiler temperature and mains voltage.

use crate::{
    board::converter::{Converter, Readings},
    tasks::now,
    wires::{Measured, Sign, Writer},
};
use ecam_control::{fresh::Fresh, guard::Sample, mains::volts, mean::Mean};
use ecam_model::thermistor::{Reading, temperature};
use embassy_time::{Duration, Ticker};

/// Interval between two conversions.
const STEP: Duration = Duration::from_millis(50);

/// Channels of the task.
pub struct Ports {
    /// Last conversion of the boiler sensor, for the guard.
    pub boiler:   Writer<Option<Sample>>,
    /// Filtered readings.
    pub measured: Writer<Fresh<Measured>>,
    /// Sign of life.
    pub sign:     Sign,
}

/// Measure for ever. Without an answer of the converter the last values expire.
#[embassy_executor::task]
pub async fn run(mut converter: Converter, ports: Ports) -> ! {
    let mut boilers = Mean::default();
    let mut voltages = Mean::default();
    let mut ticks = Ticker::every(STEP);
    loop {
        ticks.next().await;
        if let Some(Readings { boiler, mains }) = converter.read().await {
            let at = now();
            let reading = Reading::fine(boiler);
            ports.boiler.set(Some(Sample { at, reading }));
            let mean = boilers.add(temperature(reading).is_ok().then_some(boiler)).map(Reading::fine);
            let voltage = voltages.add(Some(mains)).map(volts);
            ports.measured.set(Fresh::new(at, Measured { boiler: mean, voltage }));
        }
        ports.sign.count();
    }
}
