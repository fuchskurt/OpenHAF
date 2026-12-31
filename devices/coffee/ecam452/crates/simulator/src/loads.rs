//! Pins of the loads, switched like in the firmware for the board.

use ecam_control::{brew::Drive, waves::Gates};
use ecam_model::demand::{Direction, Valves};

/// Length of the pulse for the heater in µs.
const PULSE: u32 = 800;

/// Levels of the pins.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each load is a pin of its own")]
pub struct Loads {
    /// Valve 1.
    pub boiler:  bool,
    /// Triac of the motor of the brew unit.
    pub brew:    bool,
    /// Triac of the grinder.
    pub grinder: bool,
    /// End of the last pulse for the heater in µs.
    pub heater:  u32,
    /// Relay towards home.
    pub home:    bool,
    /// Valve 2.
    pub outlet:  bool,
    /// Pulses for the heater.
    pub pulses:  u32,
    /// Triac of the pump.
    pub pump:    bool,
    /// Valve 3.
    pub spare:   bool,
    /// Relay upwards.
    pub up:      bool,
}

impl Loads {
    /// Switch the triacs for one half wave.
    pub const fn half_wave(&mut self, now: u32, gates: Gates) -> Gates {
        self.brew = gates.brew;
        self.grinder = gates.grinder;
        self.pump = gates.pump;
        if gates.heater {
            self.heater = now.saturating_add(PULSE);
            self.pulses = self.pulses.wrapping_add(1);
        }
        gates
    }

    /// Whether any load is on at `now` in µs.
    pub const fn is_any_on(&self, now: u32) -> bool {
        self.boiler
            || self.brew
            || self.grinder
            || self.is_heating(now)
            || self.home
            || self.outlet
            || self.pump
            || self.spare
            || self.up
    }

    /// Whether the gate of the heater is on at `now` in µs.
    pub const fn is_heating(&self, now: u32) -> bool { now < self.heater }

    /// Set the relays and the valves.
    pub fn set_relays(&mut self, drive: Drive, valves: Valves) -> Valves {
        let direction = drive.direction();
        self.up = direction == Some(Direction::Up);
        self.home = direction == Some(Direction::Down);
        self.boiler = valves.boiler;
        self.outlet = valves.outlet;
        self.spare = valves.spare;
        valves
    }

    /// Turn the triacs off that `gates` does not allow.
    pub const fn withdraw(&mut self, gates: Gates) {
        self.brew &= gates.brew;
        self.grinder &= gates.grinder;
        self.pump &= gates.pump;
        if !gates.heater {
            self.heater = 0;
        }
    }
}
