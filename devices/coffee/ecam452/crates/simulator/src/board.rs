//! Tasks of the firmware for the board, with the same steps in the same order.

use crate::{
    defect::{Defect, Task},
    loads::Loads,
};
use alloc::collections::VecDeque;
use core::mem::take;
use ecam_control::{
    brew::Drive,
    fresh::Fresh,
    guard::{Evidence, Guard, Sample, Switched, permit::Permit},
    inputs::{Filters, Levels},
    liveness::{Liveness, Rounds},
    machinery::{Machinery, Outputs},
    mains::{Edge, HalfWaves, Supply, volts},
    mean::Mean,
    pulses::{Encoder, Meter},
    waves::{Gates, Waves},
};
use ecam_model::{
    command::Command,
    demand::{Auxiliary, Demand, Heat, Pattern},
    fault::Fault,
    observation::{FlowMeter, Inputs, Mains, Observation},
    record::Record,
    report::Report,
    settings::Settings,
    thermistor::{Reading, temperature},
    time::Millis,
    units::{Level, Volts},
    view::View,
};
use ecam_protocol::machine;
use ecam_session::{Events, Session};
use ecam_settings::writer::Access;

/// Interval of the control and of the checks of the half waves in ms.
const STEP: u32 = 10;
/// Interval of converter, guard and supervisor in ms.
const PACE: u32 = 50;
/// Interval of the slow inputs in ms.
const SAMPLE: u32 = 1;
/// Timeout of the watchdog in ms.
const TIMEOUT: u32 = 500;
/// Time in ms until the settings are read.
const SETTLING: u32 = 120;
/// Most commands that wait.
const COMMANDS: usize = 4;
/// Most changes that wait for the EEPROM.
const RECORDS: usize = 16;
/// Cause of the reset after the supply came, in the register CSR2.
const POWER: u32 = 0x0800_0000;

/// What the control asks of the loads.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asked {
    /// Use of the boiler, for the guard.
    pub heat:    Heat,
    /// Outputs.
    pub outputs: Outputs,
}

/// Last sign of the control board.
#[derive(Clone, Copy, Debug, Default)]
struct Heard {
    /// Time of the last valid frame.
    at:             Millis,
    /// Whether somebody uses the machine.
    is_user_active: bool,
}

/// Filtered readings of the converter.
#[derive(Clone, Copy, Debug, Default)]
struct Measured {
    /// Mean of the boiler sensor.
    boiler:  Option<Reading>,
    /// Mains voltage.
    voltage: Option<Volts>,
}

/// State of the machine for the messages.
#[derive(Clone, Copy, Debug, Default)]
pub struct Snapshot {
    /// What the program asks of the actuators.
    pub demand:      Demand,
    /// Measurements.
    pub observation: Observation,
    /// What the actuators report.
    pub report:      Report,
    /// State for the other boards.
    pub view:        View,
}

/// First steps of the tasks in ms.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Phases {
    /// Program and actuators.
    pub control:    u32,
    /// Converter.
    pub converter:  u32,
    /// Guard.
    pub guard:      u32,
    /// Checks of the half waves.
    pub power:      u32,
    /// Watchdog.
    pub supervisor: u32,
}

/// State of the task of the half waves.
#[derive(Clone, Debug, Default)]
struct Power {
    /// Judge of the zero crossings.
    half_waves: HalfWaves,
    /// Time of the last edge in µs.
    last:       u32,
    /// Loads that are on.
    switched:   Switched,
    /// Patterns of the triacs.
    waves:      Waves,
}

/// Channels between the tasks.
#[derive(Clone, Debug, Default)]
struct Wires {
    /// Number of acknowledged faults.
    acknowledged: u8,
    /// Change of a switch of the brew unit.
    arrival:      bool,
    /// What the control asks of the loads.
    asked:        Fresh<Asked>,
    /// Last conversion of the boiler sensor.
    boiler:       Option<Sample>,
    /// Commands for the running program.
    commands:     VecDeque<Command>,
    /// Encoder edges.
    encoder:      u32,
    /// Fault of the guard.
    fault:        Option<Fault>,
    /// Flow meter.
    flow:         FlowMeter,
    /// Length of the last half wave.
    half_wave:    Option<u16>,
    /// Last sign of the control board.
    heard:        Heard,
    /// Filtered inputs.
    inputs:       Fresh<Inputs>,
    /// Filtered readings.
    measured:     Fresh<Measured>,
    /// Permission of the guard.
    permit:       Option<Permit>,
    /// Round counters.
    rounds:       Rounds,
    /// State for the messages.
    snapshot:     Snapshot,
    /// Auxiliary supply.
    supplied:     Auxiliary,
    /// Loads that are on.
    switched:     Switched,
}

/// Board with its firmware.
#[derive(Clone, Debug)]
pub struct Board {
    /// Mean of the boiler readings.
    boilers:   Mean,
    /// Encoder of the brew unit.
    encoder:   Encoder,
    /// Ends of the brew unit in the last sample.
    ends:      (bool, bool),
    /// Filters of the slow inputs.
    filters:   Filters,
    /// Flow meter.
    flow:      Meter,
    /// Guard.
    guard:     Guard,
    /// Last count of acknowledged faults that the guard has seen.
    known:     u8,
    /// Supervision of the tasks.
    liveness:  Liveness,
    /// Loads.
    loads:     Loads,
    /// Actuators.
    machinery: Machinery,
    /// Last time that the watchdog was fed.
    pet:       Millis,
    /// First steps of the tasks.
    phases:    Phases,
    /// Half waves.
    power:     Power,
    /// Changes for the EEPROM.
    records:   VecDeque<Record>,
    /// Last report.
    report:    Report,
    /// Program.
    session:   Session,
    /// Mean of the mains readings.
    voltages:  Mean,
    /// Channels.
    wires:     Wires,
}

impl Board {
    /// Whether EEPROM transfers may proceed.
    pub fn access(&self) -> Access { Access::new(&self.report, &self.wires.snapshot.view) }

    /// Take changed `settings`.
    pub fn configure(&mut self, settings: &Settings) { self.session.configure(settings); }

    /// Run the program and the actuators once.
    fn control(&mut self, now: Millis, command: Option<Command>) {
        let wires = &mut self.wires;
        let Measured { boiler, voltage } = wires.measured.get(now);
        let observation = Observation {
            boiler,
            encoder: wires.encoder,
            flow: wires.flow,
            inputs: wires.inputs.get(now),
            mains: Mains { half_wave: wires.half_wave, voltage },
        };
        let Heard { at: heard, is_user_active } = wires.heard;
        let (demand, view) =
            self.session.step(now, &observation, &self.report, Events { command, heard, is_user_active });
        wires.acknowledged = self.session.acknowledged();
        wires.supplied = self.session.supply();
        let (outputs, report) = self.machinery.step(now, &observation, &demand, wires.fault);
        self.report = report;
        wires.asked = Fresh::new(now, Asked { heat: demand.heat, outputs });
        wires.snapshot = Snapshot { demand, observation, report, view };
        self.keep();
    }

    /// Convert both inputs once.
    fn convert(&mut self, now: Millis, boiler: u16, mains: u16) {
        let reading = Reading::fine(boiler);
        self.wires.boiler = Some(Sample { at: now, reading });
        let mean = self.boilers.add(temperature(reading).is_ok().then_some(boiler)).map(Reading::fine);
        let voltage = self.voltages.add(Some(mains)).map(volts);
        self.wires.measured = Fresh::new(now, Measured { boiler: mean, voltage });
    }

    /// Count a round of the task with this `index`.
    fn count(&mut self, index: usize) {
        if let Some(round) = self.wires.rounds.get_mut(index) {
            *round = round.wrapping_add(1);
        }
    }

    /// Handle a zero crossing in µs since the start.
    pub fn cross(&mut self, at: u32, is_high: bool) {
        let interval = at.saturating_sub(self.power.last).saturating_cast();
        self.power.last = at;
        let now = Millis::new(at.wrapping_div(1_000).into());
        if self.power.half_waves.judge(now, Edge { interval, is_high }).is_none() {
            return;
        }
        let outputs = self.outputs(now);
        let on = self.loads.half_wave(at, self.power.waves.next(&outputs));
        let switched = &mut self.power.switched;
        switched.brew = on.brew;
        switched.grinder = on.grinder;
        switched.heater = switched.heater.wrapping_add(on.heater.into());
        switched.pump = outputs.pump.map(|(pattern, _)| pattern);
        self.publish(now);
    }

    /// Handle the levels of encoder and flow meter, which need their supply.
    pub fn edges(&mut self, now: Millis, encoder: Option<bool>, flow: Option<bool>) {
        if !self.is_supplied(now) {
            return;
        }
        if let Some(level) = encoder {
            self.encoder.edge(now, level);
            self.wires.encoder = self.encoder.count();
        }
        if let Some(level) = flow {
            self.flow.edge(now, level);
            self.wires.flow = self.flow.state();
        }
    }

    /// Get the fault of the guard.
    pub const fn fault(&self) -> Option<Fault> { self.wires.fault }

    /// Handle a block of the control board.
    pub fn hear(&mut self, now: Millis, command: Option<Command>, is_user_active: bool) {
        self.wires.heard = Heard { at: now, is_user_active };
        if let Some(wanted) = command {
            if self.wires.commands.len() >= COMMANDS {
                self.wires.commands.clear();
            }
            self.wires.commands.push_back(wanted);
        }
    }

    /// Whether the next step converts the inputs.
    pub fn is_converting(&self, now: Millis) -> bool { is_due(now, self.phases.converter, PACE) }

    /// Whether the auxiliary supply is steady.
    pub const fn is_supplied(&self, now: Millis) -> bool { self.wires.supplied.is_steady(now) }

    /// Hand the changes of the program and of the mechanics over to the EEPROM.
    fn keep(&mut self) {
        while self.records.len() < RECORDS
            && let Some(record) = self.session.record()
        {
            self.machinery.apply(record);
            self.records.push_back(record);
        }
        while self.records.len() < RECORDS
            && let Some(record) = self.machinery.record()
        {
            self.records.push_back(record);
        }
    }

    /// Get the levels of the pins.
    pub const fn loads(&self) -> &Loads { &self.loads }

    /// Get the state for the messages.
    pub fn machine(&self) -> machine::Machine<'_> {
        let wires = &self.wires;
        machine::Machine {
            board:       machine::Board {
                boiler:      wires.boiler.map_or(0, |sample| sample.reading.get()),
                is_supplied: wires.supplied != Auxiliary::Off,
                reset:       POWER,
                valves:      wires.switched.valves,
            },
            demand:      &wires.snapshot.demand,
            observation: &wires.snapshot.observation,
            report:      &wires.snapshot.report,
            view:        &wires.snapshot.view,
        }
    }

    /// Whether the guard and the control allow a pulse of the heater.
    pub fn may_heat(&self, now: Millis) -> bool {
        self.wires.permit.is_some_and(|permit| permit.heater(now))
            && self.wires.asked.get(now).outputs.heater > Level::OFF
    }

    /// Start the firmware, which has `kept` a fault over a reset.
    pub fn new(settings: &Settings, phases: Phases, kept: Option<Fault>) -> Self {
        let machinery = Machinery::new(settings);
        Self {
            boilers: Mean::default(),
            encoder: Encoder::default(),
            ends: (false, false),
            filters: Filters::default(),
            flow: Meter::default(),
            guard: Guard::resumed(kept),
            known: 0,
            liveness: Liveness::new(Millis::START),
            loads: Loads::default(),
            machinery,
            pet: Millis::START,
            phases,
            power: Power::default(),
            records: VecDeque::new(),
            report: Report::default(),
            session: Session::new(settings),
            voltages: Mean::default(),
            wires: Wires::default(),
        }
    }

    /// Get the outputs that the guard permits.
    fn outputs(&self, now: Millis) -> Outputs {
        if !self.is_supplied(now) {
            return Outputs::default();
        }
        self.wires.asked.get(now).outputs.permitted(now, self.wires.permit.as_ref())
    }

    /// Get the rhythm that the loads follow.
    pub fn pattern(&self, now: Millis) -> Option<Pattern> { self.outputs(now).pump.map(|(pattern, _)| pattern) }

    /// Check mains and permission without the zero crossings.
    fn police(&mut self, now: Millis) {
        let mut outputs = self.outputs(now);
        match self.power.half_waves.supply(now) {
            Supply::Good => {},
            Supply::Interrupted => {
                self.loads.withdraw(Gates::default());
                self.power.switched.brew = false;
                self.power.switched.grinder = false;
            },
            Supply::Lost => outputs = Outputs::default(),
        }
        let gates = Gates {
            brew:    matches!(outputs.brew, Drive::Motor(_)),
            grinder: outputs.grinder,
            heater:  outputs.heater != Level::OFF,
            pump:    outputs.pump.is_some(),
        };
        self.loads.withdraw(gates);
        let valves = self.loads.set_relays(outputs.brew, outputs.valves);
        let switched = &mut self.power.switched;
        switched.brew &= gates.brew;
        switched.grinder &= gates.grinder;
        switched.pump = switched.pump.filter(|_| gates.pump);
        switched.valves = valves;
        self.publish(now);
    }

    /// Publish the state of the mains and of the loads.
    fn publish(&mut self, now: Millis) {
        self.wires.half_wave = self.power.half_waves.half_wave(now);
        self.wires.switched = self.power.switched;
    }

    /// Get the next change for the EEPROM.
    pub fn record(&mut self) -> Option<Record> { self.records.pop_front() }

    /// Get the state for the messages.
    pub const fn snapshot(&self) -> &Snapshot { &self.wires.snapshot }

    /// Advance to `now` and get whether the watchdog leaves the chip running.
    pub fn step(&mut self, now: Millis, sensed: &Sensed<'_>) -> bool {
        let is_running =
            |task| !sensed.defects.contains(&Defect::Stopped(task)) && !sensed.defects.contains(&Defect::Hang);
        if is_running(Task::Switches) && is_due(now, 1, SAMPLE) {
            let codes = sensed.levels.codes.filter(|_| self.is_supplied(now));
            let inputs = self.filters.sample(now, &Levels { codes, ..sensed.levels });
            self.wires.inputs = Fresh::new(now, inputs);
            let ends = (inputs.home, inputs.pressed);
            self.wires.arrival |= ends != self.ends;
            self.ends = ends;
            self.count(4);
        }
        if is_running(Task::Converter) && self.is_converting(now) {
            self.convert(now, sensed.boiler, sensed.mains);
            self.count(1);
        }
        if is_running(Task::Guard) && is_due(now, self.phases.guard, PACE) {
            self.watch(now);
            self.count(2);
        }
        if is_running(Task::Power) && is_due(now, self.phases.power, STEP) {
            self.police(now);
            self.count(3);
        }
        if is_running(Task::Control) {
            if now < Millis::new(SETTLING.into()) {
                self.count(0);
            } else {
                let is_tick = is_due(now, self.phases.control, STEP);
                if is_tick {
                    self.control(now, None);
                }
                if take(&mut self.wires.arrival) {
                    self.control(now, None);
                }
                while let Some(command) = self.wires.commands.pop_front() {
                    self.control(now, Some(command));
                }
                if is_tick {
                    self.count(0);
                }
            }
        }
        if is_running(Task::Supervisor)
            && is_due(now, self.phases.supervisor, PACE)
            && self.liveness.check(now, self.wires.rounds)
        {
            self.pet = now;
        }
        now.since(self.pet) < TIMEOUT
    }

    /// Let the guard check the machine once.
    fn watch(&mut self, now: Millis) {
        let wires = &mut self.wires;
        if wires.acknowledged != self.known {
            self.known = wires.acknowledged;
            self.guard.acknowledge();
        }
        let Asked { heat, outputs } = wires.asked.get(now);
        let evidence = Evidence {
            boiler: wires.boiler,
            flow: wires.flow.pulses,
            heat,
            inputs: wires.inputs.get(now),
            level: outputs.heater,
            mains: Mains { half_wave: wires.half_wave, voltage: wires.measured.get(now).voltage },
            switched: wires.switched,
        };
        wires.permit = Some(self.guard.check(now, &evidence));
        wires.fault = self.guard.fault();
    }
}

/// What the inputs of the board show.
#[derive(Clone, Copy, Debug)]
pub struct Sensed<'defects> {
    /// Reading of the boiler sensor.
    pub boiler:  u16,
    /// Defects of the machine.
    pub defects: &'defects [Defect],
    /// Slow inputs.
    pub levels:  Levels,
    /// Reading of the mains voltage.
    pub mains:   u16,
}

/// Whether a task with its first step at `phase` and an interval of `pace` ms
/// runs at `now`.
fn is_due(now: Millis, phase: u32, pace: u32) -> bool {
    now.get().checked_sub(phase.into()).is_some_and(|age| age.is_multiple_of(pace.into()))
}
