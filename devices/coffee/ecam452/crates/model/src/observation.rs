//! Filtered measurements of the board.

use crate::{thermistor::Reading, units::Volts};

/// Accessory at the outlet, with the codes for the other boards.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Accessory {
    /// Nothing.
    #[default]
    None             = 0,
    /// Hot water spout.
    Spout            = 1,
    /// Milk container for hot milk.
    HotMilk          = 2,
    /// Milk container for hot milk in the cleaning position.
    HotMilkCleaning  = 4,
    /// Something, but no known pattern.
    Unknown          = 5,
    /// Milk container for cold foam.
    ColdMilk         = 6,
    /// Milk container for cold foam in the cleaning position.
    ColdMilkCleaning = 7,
}

/// State of the flow meter.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct FlowMeter {
    /// Pulses since the start, wrapping.
    pub pulses: u32,
    /// Filtered pulses in 10 s, which stay after the last pulse.
    pub rate:   u16,
}

/// Filtered inputs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each input is a pin of its own")]
pub struct Inputs {
    /// Accessory at the outlet.
    pub accessory:    Accessory,
    /// Raw levels of PB14, PB10, PB11 and PA8, `true` for high.
    pub codes:        [bool; 4],
    /// Whether the grounds container is in place.
    pub container:    bool,
    /// Whether the brew unit is at its home switch, PB2 low.
    pub home:         bool,
    /// Whether the power key was just released after a press, for one sample of
    /// 50 ms.
    pub is_clicked:   bool,
    /// Whether [`Self::pb12`] has been steady with the tank in place.
    pub is_full_sure: bool,
    /// Whether [`Self::is_water_low`] has been steady with the tank in place.
    pub is_low_sure:  bool,
    /// Whether the water in the tank is low, PB13 high.
    pub is_water_low: bool,
    /// Whether the power key is pressed, PF1 low.
    pub key:          bool,
    /// Whether PB12 is high, its level below a full tank.
    pub pb12:         bool,
    /// Whether the upper switch of the brew unit reports pressure, PB1 high.
    pub pressed:      bool,
    /// Whether the water tank is in place.
    pub tank:         bool,
}

impl Inputs {
    /// Whether tank and grounds container are in place.
    #[inline]
    #[must_use = "the inputs are only read"]
    pub const fn is_closed(&self) -> bool { self.tank && self.container }
}

/// State of the mains.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mains {
    /// Length of the last valid half wave in µs, `None` without valid mains.
    pub half_wave: Option<u16>,
    /// Voltage, `None` without a recent conversion.
    pub voltage:   Option<Volts>,
}

/// Measurements for one step of the control.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Observation {
    /// Mean of the boiler sensor, `None` without a recent and plausible
    /// conversion.
    pub boiler:  Option<Reading>,
    /// Encoder edges since the start, wrapping.
    pub encoder: u32,
    /// Flow meter.
    pub flow:    FlowMeter,
    /// Filtered inputs.
    pub inputs:  Inputs,
    /// State of the mains.
    pub mains:   Mains,
}
