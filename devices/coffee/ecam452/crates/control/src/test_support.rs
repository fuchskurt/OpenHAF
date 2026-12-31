//! Boiler and mains for the tests.

use crate::{brew::Drive, pulses::Meter, rhythm::Rhythm};
use ecam_model::{
    demand::{Direction, Pattern},
    observation::{FlowMeter, Mains},
    settings::Strokes,
    thermistor::Reading,
    time::Millis,
    units::{Temperature, Volts},
};

/// Steps of 10 ms that the brew unit coasts after its motor.
const COASTING: u16 = 12;

/// Mechanics of the brew unit, 100 edges per second.
#[derive(Clone, Debug)]
pub struct Unit {
    /// Steps that the unit still coasts, and its direction.
    pub coasting:   Option<(Direction, u16)>,
    /// Encoder edges, wrapping.
    pub encoder:    u32,
    /// Whether the unit is blocked.
    pub is_blocked: bool,
    /// Edges above home.
    pub position:   u16,
    /// Position from which the upper switch reports pressure.
    pub resists:    u16,
}

impl Unit {
    /// Whether the unit is at the home switch.
    pub const fn home(&self) -> bool { self.position == 0 }

    /// Create a unit at `position` with pressure from `resists`.
    pub const fn new(position: u16, resists: u16) -> Self {
        Self { coasting: None, encoder: u32::MAX.strict_sub(100), is_blocked: false, position, resists }
    }

    /// Whether the upper switch reports pressure.
    pub const fn pressed(&self) -> bool { self.position >= self.resists }

    /// Advance by 10 ms.
    pub fn step(&mut self, drive: Drive) {
        if let Drive::Motor(direction) = drive {
            self.coasting = Some((direction, COASTING));
        }
        self.coasting = self.coasting.filter(|&(_, rest)| rest > 0 && !self.is_blocked);
        let Some((direction, rest)) = self.coasting else { return };
        self.coasting = Some((direction, rest.strict_sub(1)));
        let next = match direction {
            Direction::Down => self.position.saturating_sub(1),
            Direction::Up => self.position.strict_add(1).min(self.resists.strict_add(20)),
        };
        if next != self.position {
            self.position = next;
            self.encoder = self.encoder.wrapping_add(1);
        }
    }
}

/// Water that drives a flow meter.
#[derive(Clone, Debug, Default)]
pub struct Stream {
    /// Water since the last edge in µl.
    drops: u32,
    /// Level of the flow meter.
    level: bool,
    /// Flow meter.
    meter: Meter,
}

impl Stream {
    /// Move `volume` in µl at `now` while the pump follows `pattern`.
    pub fn feed(&mut self, now: Millis, pattern: Pattern, volume: u32) {
        self.drops = self.drops.strict_add(volume);
        let edge = pulse(pattern).strict_div(2);
        while self.drops >= edge {
            self.drops = self.drops.strict_sub(edge);
            self.level = !self.level;
            self.meter.edge(now, self.level);
        }
    }

    /// Get what the flow meter shows.
    pub const fn state(&self) -> FlowMeter { self.meter.state() }
}

/// Boiler with a slow sensor. Temperatures are in microkelvins above 0 °C. Heat
/// capacity, losses and delay are near the measured ones, the room is that of
/// the original firmware.
#[derive(Clone, Debug)]
pub struct Plant {
    /// Heat capacity in joules per kelvin.
    pub capacity: i64,
    /// Delay of the sensor in milliseconds.
    pub lag:      i64,
    /// Losses in milliwatts per kelvin above 23 °C.
    pub loss:     i64,
    /// What the sensor shows.
    pub shown:    i64,
    /// Temperature of the boiler.
    pub water:    i64,
}

impl Plant {
    /// Create a boiler of `degrees`.
    pub const fn new(degrees: i64) -> Self {
        let micros = degrees.strict_mul(1_000_000);
        Self { capacity: 255, lag: 12_000, loss: 240, shown: micros, water: micros }
    }

    /// Get the reading of the converter.
    pub const fn reading(&self) -> Reading {
        Reading::at(Temperature::new(self.shown.strict_div(10_000).saturating_cast()))
    }

    /// Advance by `millis` with `heat` in millijoules, and `flow` in µl
    /// that leaves as water or, with `is_steam`, as steam.
    pub fn step(&mut self, millis: i64, heat: i64, flow: i64, is_steam: bool) {
        let above = self.water.strict_sub(23_000_000);
        let lost = above.strict_div(1_000).strict_mul(self.loss).strict_div(1_000).strict_mul(millis).strict_div(1_000);
        // 4.19 J per ml and kelvin, 2130 J per ml of steam.
        let warmed = above.strict_div(1_000).strict_mul(flow).strict_div(1_000).strict_mul(419).strict_div(100);
        let boiled = if is_steam { flow.strict_mul(2_130) } else { 0 };
        let gained = heat.strict_sub(lost).strict_sub(warmed).strict_sub(boiled);
        self.water = self.water.strict_add(gained.strict_mul(1_000).strict_div(self.capacity));
        let behind = self.water.strict_sub(self.shown);
        self.shown = self.shown.strict_add(behind.strict_mul(millis).strict_div(self.lag));
    }
}

/// Get the reading at `degrees`.
pub const fn at(degrees: u8) -> Reading { Reading::at(Temperature::from_degrees(degrees)) }

/// Learned strokes that begin with `top`.
pub fn stroke(top: u16) -> Option<Strokes> { Strokes::new(top) }

/// Volume of a pulse of the flow meter with `pattern` in µl.
pub fn pulse(pattern: Pattern) -> u32 {
    let (pulses, millilitres) = Rhythm::new(pattern, None).pulses;
    u32::from(millilitres).strict_mul(1_000).strict_div(pulses.into())
}

/// Mains of 50 Hz with `volts`.
pub const fn mains(volts: u16) -> Mains { Mains { half_wave: Some(10_000), voltage: Some(Volts::new(volts)) } }
