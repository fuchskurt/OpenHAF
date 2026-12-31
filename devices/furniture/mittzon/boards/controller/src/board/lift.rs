//! Motors and sensors of the desk.

use crate::board::{
    converter::{self, Converter, Memory},
    motors::{self, Motors, Trip},
    surge::Surge,
};
use deskshift_app::board::{Lapse, Lift};
use deskshift_control::{sensors::Frame, stage::Output};
use embassy_stm32::{
    Peri,
    gpio::{Level, Output as Line, Speed},
    peripherals::{ADC1, DMA1_CH1, PA2, PC13},
};
use embassy_time::{Duration, Timer};

/// Time until the sensors are ready.
const SETTLING: Duration = Duration::from_millis(100);

/// Parts of the lift.
pub struct Parts {
    /// Converter.
    pub adc:     Peri<'static, ADC1>,
    /// DMA channel of the converter.
    pub channel: Peri<'static, DMA1_CH1>,
    /// Inputs of the converter.
    pub inputs:  converter::Pins,
    /// Memory of the converter.
    pub memory:  &'static mut Memory,
    /// Pins of the power stage.
    pub motors:  motors::Pins,
    /// Line `PS`, which lowers the supply in the sleep.
    pub ready:   Peri<'static, PA2>,
    /// Supply of the sensors.
    pub sensors: Peri<'static, PC13>,
    /// Timers of the power stage.
    pub timers:  motors::Timers,
}

/// Motors and sensors.
pub struct Desk {
    /// Converter.
    converter: Converter,
    /// Power stage.
    motors:    Motors,
    /// Line `PS`, which lowers the supply in the sleep.
    ready:     Line<'static>,
    /// Supply of the sensors.
    sensors:   Line<'static>,
}

impl Desk {
    /// Set the hardware up with the motors off, and get the watch over their
    /// currents, too.
    pub fn new(parts: Parts) -> (Self, Surge) {
        let motors = Motors::new(parts.motors, parts.timers);
        let (converter, surge) = Converter::new(parts.adc, parts.channel, parts.inputs, parts.memory);
        let desk = Self {
            converter,
            motors,
            ready: Line::new(parts.ready, Level::Low, Speed::Low),
            sensors: Line::new(parts.sensors, Level::Low, Speed::Low),
        };
        (desk, surge)
    }
}

impl Lift for Desk {
    fn drive(&mut self, output: Output) -> Result<(), Lapse> {
        self.motors.drive(output).map_err(|trip| match trip {
            Trip::Lapse => Lapse::Time,
            Trip::Surge => Lapse::Current,
        })
    }

    async fn frame(&mut self) -> Option<Frame> { self.converter.frame().await }

    fn sleep(&mut self) {
        self.converter.stop();
        self.sensors.set_low();
        self.ready.set_low();
    }

    async fn wake(&mut self) {
        self.sensors.set_high();
        self.ready.set_high();
        Timer::after(SETTLING).await;
    }
}
