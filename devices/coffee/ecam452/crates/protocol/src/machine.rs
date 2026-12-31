//! State of the machine for the telegrams.

use ecam_model::{
    demand::{Demand, Direction, Pattern, Valves},
    fault::Fault,
    observation::{Accessory, Inputs, Observation},
    report::{Progress, Report},
    units::Level,
    view::{Alarm, View},
};
use ecam_settings::{id::Id, parameters::Parameters};

/// Function code of the standby.
pub const STANDBY: u8 = 0x69;

/// Raw values of the board for the radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_structs, reason = "the firmware builds it")]
pub struct Board {
    /// Last conversion of the boiler sensor, 10 bits.
    pub boiler:      u16,
    /// Whether the supply of the other boards is on.
    pub is_supplied: bool,
    /// Cause of the last reset, the register CSR2.
    pub reset:       u32,
    /// Valves that are open.
    pub valves:      Valves,
}

/// State of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_structs, reason = "the firmware builds it")]
pub struct Machine<'state> {
    /// Raw values.
    pub board:       Board,
    /// What the program asks of the actuators.
    pub demand:      &'state Demand,
    /// Measurements.
    pub observation: &'state Observation,
    /// What the actuators report.
    pub report:      &'state Report,
    /// State for the other boards.
    pub view:        &'state View,
}

impl Machine<'_> {
    /// Get the code of `fault`, 0 if it has none.
    fn code_of(&self, fault: Fault) -> u8 {
        match fault {
            Fault::BoilerSensor => 0x29,
            Fault::BrewBlocked => 0x02,
            Fault::BrewMissing => 0x01,
            Fault::BrewOvershoot => 0x07,
            Fault::BrewStall => 0x0B,
            Fault::BrewSwitches => 0x09,
            Fault::BrewTimeout => 0x08,
            Fault::BrewTries => 0x0C,
            Fault::HeaterStuck | Fault::HeaterTime | Fault::NoRise | Fault::OverTemperature => 0x2A,
            Fault::LoadTime => 0,
            Fault::NoFlow => {
                if self.is_retrying() {
                    0x16
                } else {
                    0x15
                }
            },
            Fault::TankEmpty => 0x17,
        }
    }

    /// Get the code of the fault, `None` if it has none.
    pub(crate) fn fault(&self) -> Option<u8> {
        self.report.fault.map(|fault| self.code_of(fault)).filter(|&code| code != 0)
    }

    /// Whether the pump finds out whether water flows again.
    fn is_retrying(&self) -> bool { self.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Retry) }

    /// Leave the code of the fault in `parameters` if the machine needs
    /// service.
    pub(crate) fn keep_fault(&self, parameters: &mut Parameters) {
        if self.view.alarms.contains(Alarm::Service)
            && self.view.function != STANDBY
            && let Some(fault) = self.fault()
        {
            // Every code is valid.
            _ = parameters.set(Id::FAULT, fault.into());
        }
    }

    /// Get both bytes with the loads that are on.
    pub(crate) fn loads(&self) -> [u8; 2] {
        let direction = self.report.direction;
        let loads = byte([
            direction == Some(Direction::Up),
            direction == Some(Direction::Down),
            self.report.heater.level != Level::OFF,
            is_running(self.report.pump),
            is_running(self.report.grinder),
            false,
            self.board.valves.boiler,
            self.board.valves.outlet,
        ]);
        let supply = if self.board.is_supplied { 0x80 } else { 0 };
        [loads, supply | u8::from(self.board.valves.spare)]
    }
}

/// Get the code of `accessory`.
#[expect(clippy::as_conversions, reason = "the discriminant is the code")]
pub(crate) const fn code(accessory: Accessory) -> u8 { accessory as u8 }

/// Get the three input bytes of the status frame.
pub(crate) fn inputs(inputs: &Inputs) -> [u8; 3] {
    let [spout, first, second, third] = inputs.codes;
    [
        byte([!spout, !first, !second, !inputs.tank, !inputs.pb12, inputs.is_water_low, !inputs.container, !third]),
        byte([!inputs.is_full_sure, false, false, false, !inputs.is_low_sure, !inputs.home, inputs.pressed, false]),
        byte([false, false, false, false, false, inputs.key, false, false]),
    ]
}

/// Get the byte with the switches for the radio module.
pub(crate) fn switches(inputs: &Inputs) -> u8 {
    byte([
        inputs.accessory == Accessory::Spout,
        inputs.pressed,
        !inputs.home,
        !inputs.container,
        !inputs.tank,
        false,
        inputs.is_water_low,
        !inputs.pb12,
    ])
}

/// Get the byte with `bits`, the lowest first.
fn byte(bits: [bool; 8]) -> u8 { bits.into_iter().rfold(0, |sum: u8, is_set| sum.wrapping_shl(1) | u8::from(is_set)) }

/// Whether an actuator works on a job.
const fn is_running(progress: Progress) -> bool { matches!(progress, Progress::Running(_)) }
