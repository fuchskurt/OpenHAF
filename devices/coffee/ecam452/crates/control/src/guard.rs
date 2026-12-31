//! Independent supervision. It only withdraws permission.

mod load;
pub mod permit;
mod power;
mod sensor;
mod water;

use core::ops::RangeInclusive;
use ecam_model::{
    demand::{Heat, Pattern, Valves},
    fault::Fault,
    observation::{Accessory, Inputs, Mains},
    thermistor::Reading,
    time::Millis,
    units::{Level, Volts},
};
use load::Loads;
use permit::{Permit, Scope};
use power::Power;
use sensor::Sensor;

/// Voltages at which the heater may work: 230 V and 10 %, with some room for
/// the error of the measurement. A reading that is too low hides heat from the
/// guard. The original has no limits.
const VOLTAGES: RangeInclusive<Volts> = Volts::new(200)..=Volts::new(265);
/// Time in milliseconds after which an open machine loses pump, grinder and
/// brew unit, whose shortest brake it is. The relay needs the time to end in
/// order.
const OPEN: u32 = 500;
/// Longest time in milliseconds for cold water after a fault of the boiler
/// during steam, as in the original.
const COOLING: u32 = 4_000;

/// Conversion of the boiler sensor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sample {
    /// Time of the conversion.
    pub at:      Millis,
    /// Reading.
    pub reading: Reading,
}

/// Loads that are really on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Switched {
    /// Whether the motor of the brew unit runs.
    pub brew:    bool,
    /// Whether the grinder runs.
    pub grinder: bool,
    /// Pulses for the heater since the start, wrapping.
    pub heater:  u32,
    /// Pattern that the pump follows, also in its pauses.
    pub pump:    Option<Pattern>,
    /// Valves.
    pub valves:  Valves,
}

/// What the guard sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Evidence {
    /// Last conversion of the boiler sensor.
    pub boiler:   Option<Sample>,
    /// Flow meter pulses since the start, wrapping.
    pub flow:     u32,
    /// Use of the boiler that the program demands.
    pub heat:     Heat,
    /// Filtered inputs.
    pub inputs:   Inputs,
    /// Power that the controller asks for.
    pub level:    Level,
    /// Mains.
    pub mains:    Mains,
    /// Loads that are really on.
    pub switched: Switched,
}

/// Supervisor of all loads.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Guard {
    /// Start of the cold water after a fault of the boiler during steam. It
    /// ends for good with its time, or when tank, grounds container or
    /// accessory are missing.
    cooling: Option<Millis>,
    /// Latched fault.
    fault:   Option<Fault>,
    /// Times of the loads.
    loads:   Loads,
    /// Start of the time with an open machine.
    opened:  Option<Millis>,
    /// Checks of the heater's power.
    power:   Power,
    /// Checks of the boiler sensor.
    sensor:  Sensor,
}

impl Guard {
    /// Clear a fault that the user may clear.
    #[inline]
    pub fn acknowledge(&mut self) {
        if self.fault.is_some_and(|fault| !fault.is_permanent()) {
            self.fault = None;
            self.loads = Loads::default();
        }
    }

    /// Check the machine, every 50 ms, and get the next permit.
    #[inline]
    pub fn check(&mut self, now: Millis, seen: &Evidence) -> Permit {
        let faults = [
            self.sensor.check(now, seen),
            self.power.check(now, seen, self.sensor.temperature()),
            self.loads.check(now, seen),
        ];
        let was_sound = self.fault.is_none();
        for fault in faults.into_iter().flatten() {
            self.latch(fault);
        }
        self.follow_cooling(now, seen, was_sound);
        if seen.inputs.is_closed() {
            self.opened = None;
        } else {
            self.opened.get_or_insert(now);
        }
        let is_sound = self.fault.is_none();
        let is_open_long = self.opened.is_some_and(|since| now.since(since) >= OPEN);
        // An open machine heats only still water.
        let is_still = matches!(seen.heat, Heat::HeatUp(_) | Heat::Hold(_));
        let is_fit = self.opened.is_none() || is_still;
        let heater = is_sound && is_fit && self.sensor.allows(seen.heat) && allows(seen.mains);
        let scope = match (is_sound, self.cooling) {
            (true, _) if is_open_long => Scope::Still,
            (true, _) => Scope::All,
            (false, Some(_)) => Scope::Cooling,
            (false, None) => Scope::Nothing,
        };
        Permit::new(now, heater, scope)
    }

    /// Get the latched fault.
    #[inline]
    #[must_use = "the fault is only read"]
    pub const fn fault(&self) -> Option<Fault> { self.fault }

    /// Allow cold water for a boiler whose sensor has a new fault while there
    /// is steam, and end it.
    fn follow_cooling(&mut self, now: Millis, seen: &Evidence, was_sound: bool) {
        if was_sound && seen.heat.is_steam() && matches!(self.fault, Some(Fault::BoilerSensor | Fault::NoRise)) {
            self.cooling = Some(now);
        }
        let is_fitted = !matches!(seen.inputs.accessory, Accessory::None | Accessory::Unknown);
        self.cooling = self.cooling.filter(|&since| now.since(since) < COOLING && seen.inputs.is_closed() && is_fitted);
    }

    /// Keep the first fault, unless `fault` is the first permanent one.
    fn latch(&mut self, fault: Fault) {
        if self.fault.is_none_or(|known| fault.is_permanent() && !known.is_permanent()) {
            self.fault = Some(fault);
        }
    }

    /// Create a guard that knows a permanent `fault` from before a reset.
    #[inline]
    #[must_use = "the guard is only made"]
    pub fn resumed(fault: Option<Fault>) -> Self {
        Self { fault: fault.filter(|known| known.is_permanent()), ..Self::default() }
    }
}

/// Whether half waves and voltage are known and the voltage is one for the
/// heater.
fn allows(mains: Mains) -> bool {
    mains.half_wave.is_some() && mains.voltage.is_some_and(|voltage| VOLTAGES.contains(&voltage))
}

#[cfg(test)] mod tests;
