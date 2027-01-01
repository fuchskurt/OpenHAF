//! State of the machine for the messages.

use ecam_messages::{
    drink::Drink,
    request::{Greeting, Stock, VERSION},
    state::{Display, Function, Loads, Measures, State, Switches},
};
use ecam_model::{
    demand::{Demand, Direction, Heat, Pattern, Valves},
    fault::Fault,
    observation::Observation,
    report::{Progress, Report},
    thermistor::Reading,
    units::Level,
    view::{Alarm, View},
};
use ecam_settings::{id::Id, parameters::Parameters};

/// Version of the firmware, that of the workspace.
const FIRMWARE: [u8; 3] = [
    number(env!("CARGO_PKG_VERSION_MAJOR")),
    number(env!("CARGO_PKG_VERSION_MINOR")),
    number(env!("CARGO_PKG_VERSION_PATCH")),
];

/// Code of a load that was on for too long.
const LOAD_TIME: u8 = 0x40;
/// Code of a tank that is full and empty.
const TANK_SWITCHES: u8 = 0x41;

/// Raw values of the board for the other boards.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_structs, reason = "the firmware builds it")]
pub struct Board {
    /// Last conversion of the boiler sensor, 10 bits.
    pub boiler:      u16,
    /// Whether the auxiliary supply is on.
    pub is_supplied: bool,
    /// Cause of the last reset, the register CSR2.
    pub reset:       u32,
    /// Valves that are open.
    pub valves:      Valves,
}

/// What the link adds to the state of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Context {
    /// Display board.
    pub display:        Display,
    /// Whether the radio module is missing.
    pub is_module_lost: bool,
    /// Damaged blocks of the display board and packets of the radio module.
    pub losses:         [u16; 2],
    /// How often the user has told that the hopper is full.
    pub refills:        u8,
    /// Beans that the radio module has counted.
    pub stock:          Stock,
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
    /// Get the code of `fault`.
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
            Fault::LoadTime => LOAD_TIME,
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

    /// Get the code of the present fault.
    fn fault(&self) -> Option<u8> {
        let inputs = &self.observation.inputs;
        let is_torn = !inputs.pb12 && inputs.is_water_low && self.view.alarms.contains(Alarm::Service);
        self.view.fault.map(|fault| self.code_of(fault)).or_else(|| is_torn.then_some(TANK_SWITCHES))
    }

    /// Get the answer to a Hello.
    pub(crate) const fn greeting(&self) -> Greeting {
        let [cause, ..] = self.board.reset.to_be_bytes();
        // The highest cause is the lowest bit. The last bit of the byte is
        // none.
        Greeting { firmware: FIRMWARE, reset: cause.reverse_bits() & 0x7F, version: VERSION }
    }

    /// Whether the ready machine has a fault that the user can acknowledge.
    pub(crate) fn has_open_fault(&self) -> bool {
        self.view.function == Function::Ready && self.report.fault.is_some_and(|fault| !fault.is_permanent())
    }

    /// Whether the pump finds out whether water flows again.
    fn is_retrying(&self) -> bool { self.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Retry) }

    /// Leave the code of the fault in `parameters` if the machine needs
    /// service.
    pub(crate) fn keep_fault(&self, parameters: &mut Parameters) {
        if self.view.alarms.contains(Alarm::Service)
            && self.view.function != Function::Standby
            && let Some(fault) = self.fault()
        {
            // Every code is valid.
            _ = parameters.set(Id::FAULT, fault.into());
        }
    }

    /// Get the loads that are on.
    fn loads(&self) -> Loads {
        let Board { boiler: _, is_supplied: auxiliary, reset: _, valves } = self.board;
        let direction = self.report.direction;
        Loads {
            auxiliary,
            boiler: self.report.heater.level != Level::OFF,
            boiler_valve: valves.boiler,
            brew_home: direction == Some(Direction::Down),
            brew_up: direction == Some(Direction::Up),
            grinder: is_running(self.report.grinder),
            outlet_valve: valves.outlet,
            pump: is_running(self.report.pump),
        }
    }

    /// Get the measurements.
    fn measures(&self, losses: [u16; 2], parameters: &Parameters) -> Measures {
        let Self { board, demand, observation, report, view } = *self;
        let boiler = report.heater;
        let shown = observation.boiler.unwrap_or_else(|| Reading::new(board.boiler));
        let is_over = matches!(demand.heat, Heat::HeatUp(_) | Heat::SteamUp(_)) && boiler.heating == 0;
        let raised = boiler.raised.filter(|_| matches!(demand.heat, Heat::SteamUp(_)));
        let target = raised.or_else(|| demand.heat.target()).filter(|_| !is_over);
        let [thickness, _] = Id::GRINDING_THICKNESSES;
        Measures {
            boiler: tenths(shown),
            coffee: view.coffee.get(),
            expected: report.expected,
            flow: boiler.flow,
            frequency: observation.mains.half_wave.map_or(0, |length| if length < 9_090 { 60 } else { 50 }),
            heater: boiler.level.get(),
            left: report.tank.left.get(),
            losses,
            milk: view.milk,
            ordered: [view.ordered.coffee.get(), view.ordered.milk, view.ordered.water.get()],
            position: report.position.unwrap_or_default(),
            pumped: report.dispensed.get(),
            target: target.map_or(0, tenths),
            thickness: parameters.get(thickness).saturating_cast(),
            until_off: view.until_off,
            voltage: observation.mains.voltage.unwrap_or_default().get(),
            water: view.water.get(),
        }
    }

    /// Get the state for the other boards.
    pub(crate) fn state(&self, context: Context, parameters: &Parameters) -> State {
        let Context { display, is_module_lost, losses, refills, stock } = context;
        let view = self.view;
        let inputs = &self.observation.inputs;
        let mut alarms = view.alarms;
        alarms.set(Alarm::Module, is_module_lost);
        alarms.set(Alarm::Storage, parameters.is_faulty());
        // It must not disturb a program.
        alarms.set(Alarm::BeansEmpty, stock == Stock::Low && view.function == Function::Ready);
        State {
            accessory: inputs.accessory,
            alarms,
            display,
            drink: Drink::new(view.drink),
            fault: self.fault().unwrap_or_default(),
            function: view.function,
            loads: self.loads(),
            measures: self.measures(losses, parameters),
            progress: view.progress.min(100),
            question: view.question,
            refills,
            step: view.step,
            switches: Switches {
                has_container: inputs.container,
                has_tank:      inputs.tank,
                is_home:       inputs.home,
                is_pressed:    inputs.pressed,
                is_tank_full:  !inputs.pb12,
                is_water_low:  inputs.is_water_low,
            },
        }
    }
}

/// Whether an actuator works on a job.
const fn is_running(progress: Progress) -> bool { matches!(progress, Progress::Running(_)) }

/// Get the number in `text`.
const fn number(text: &str) -> u8 {
    match u8::from_str_radix(text, 10) {
        Ok(value) => value,
        Err(_) => 0,
    }
}

/// Get the temperature of `reading` in tenths of a degree, 0 below 0 °C.
fn tenths(reading: Reading) -> u16 { reading.temperature().hundredths().wrapping_div(10).saturating_cast() }
