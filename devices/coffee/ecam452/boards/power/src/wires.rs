//! Channels between the tasks. Each state has one writer.

use crate::tasks::{control, converter, counter, guard, office, power, radio, storage, switches};
use ecam_control::{
    fresh::Fresh,
    guard::{Sample, Switched, permit::Permit},
    liveness::{Rounds, TASKS},
    machinery::Outputs,
};
use ecam_model::{
    command::Command,
    demand::{Demand, Heat},
    fault::Fault,
    observation::{FlowMeter, Inputs, Observation},
    record::Record,
    report::Report,
    settings::{Change, Settings},
    thermistor::Reading,
    time::Millis,
    units::Volts,
    view::View,
};
use ecam_protocol::packet::Packet;
use embassy_sync::{
    blocking_mutex::{Mutex, raw::CriticalSectionRawMutex},
    channel::Channel,
    signal::Signal,
};
use portable_atomic::{AtomicU32, Ordering};

/// What the control asks of the loads.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asked {
    /// Use of the boiler, for the guard.
    pub heat:    Heat,
    /// Outputs.
    pub outputs: Outputs,
}

/// Supply of the other boards and of the sensors.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Auxiliary {
    /// Off, only in deep standby.
    Off,
    /// On.
    #[default]
    On,
}

/// Last sign of the control board.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heard {
    /// Time of the last valid frame.
    pub at:             Millis,
    /// Whether somebody uses the machine.
    pub is_user_active: bool,
}

/// Filtered readings of the converter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Measured {
    /// Boiler temperature, `None` for a broken sensor.
    pub boiler:  Option<Reading>,
    /// Mains voltage.
    pub voltage: Option<Volts>,
}

/// State of the machine for the telegrams.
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

/// State that one task writes and others read.
pub struct State<T>(Mutex<CriticalSectionRawMutex, T>);

impl<T: Copy> State<T> {
    /// Create a state with its first value.
    const fn new(value: T) -> Self { Self(Mutex::new(value)) }

    /// Split into the writer, which is given once, and a reader.
    #[expect(clippy::needless_pass_by_ref_mut, reason = "the writer is given once")]
    const fn split(&'static mut self) -> (Writer<T>, Reader<T>) {
        let place = &self.0;
        (Writer(place), Reader(place))
    }
}

/// Read handle.
#[derive(Clone, Copy)]
pub struct Reader<T: 'static>(&'static Mutex<CriticalSectionRawMutex, T>);

impl<T: Copy> Reader<T> {
    /// Get the value.
    pub fn get(self) -> T { self.0.lock(|place| *place) }
}

/// Write handle, not clonable.
pub struct Writer<T: 'static>(&'static Mutex<CriticalSectionRawMutex, T>);

impl<T: Copy> Writer<T> {
    /// Set the value.
    pub fn set(&self, value: T) { self.0.lock(|place| *place = value); }
}

/// Liveness handle of one task, not clonable.
pub struct Sign(&'static AtomicU32);

impl Sign {
    /// Count a round of the task.
    pub fn count(&self) { self.0.fetch_add(1, Ordering::Relaxed); }
}

/// Counters of all supervised tasks.
pub struct Watch(&'static [AtomicU32; TASKS]);

impl Watch {
    /// Get the counts.
    pub fn rounds(&self) -> Rounds { self.0.each_ref().map(|count| count.load(Ordering::Relaxed)) }
}

/// Event without a content.
pub type Event = Signal<CriticalSectionRawMutex, ()>;

/// Queue of commands.
pub type Commands = Channel<CriticalSectionRawMutex, Command, 4>;

/// Queue of changes for the EEPROM.
pub type Records = Channel<CriticalSectionRawMutex, Record, 16>;

/// Settings before and after a telegram has changed them.
pub type Written = Signal<CriticalSectionRawMutex, Change>;

/// Messages for the radio module.
pub type Deliveries = Channel<CriticalSectionRawMutex, Packet, 4>;

/// Storage of all channels.
pub struct Wires {
    /// Number of acknowledged faults.
    acknowledged: State<u8>,
    /// Change of a switch of the brew unit.
    arrival:      Event,
    /// What the control asks of the loads.
    asked:        State<Fresh<Asked>>,
    /// Last conversion of the boiler sensor.
    boiler:       State<Option<Sample>>,
    /// Change of a parameter by a telegram.
    changed:      Event,
    /// Commands for the running program.
    commands:     Commands,
    /// Change of the settings, for the radio module.
    configured:   Event,
    /// Encoder edges.
    encoder:      State<u32>,
    /// Fault of the guard.
    fault:        State<Option<Fault>>,
    /// Flow meter.
    flow:         State<FlowMeter>,
    /// Length of the last half wave.
    half_wave:    State<Option<u16>>,
    /// Last sign of the control board.
    heard:        State<Heard>,
    /// Filtered inputs.
    inputs:       State<Fresh<Inputs>>,
    /// Filtered readings.
    measured:     State<Fresh<Measured>>,
    /// Permission of the guard.
    permit:       State<Option<Permit>>,
    /// Messages for the radio module.
    radio:        Deliveries,
    /// Changes by the program and the mechanics.
    records:      Records,
    /// Round counters.
    rounds:       [AtomicU32; TASKS],
    /// Changed settings.
    settings:     Signal<CriticalSectionRawMutex, Settings>,
    /// End of a step in which nothing may be written to the EEPROM.
    settled:      Event,
    /// State for the telegrams.
    snapshot:     State<Snapshot>,
    /// Supply of the other boards.
    supplied:     State<Auxiliary>,
    /// Loads that are on.
    switched:     State<Switched>,
    /// Settings before and after a telegram has changed them.
    written:      Written,
}

impl Wires {
    /// Create the channels.
    pub fn new() -> Self {
        Self {
            acknowledged: State::new(0),
            arrival:      Signal::new(),
            asked:        State::new(Fresh::default()),
            boiler:       State::new(None),
            changed:      Signal::new(),
            commands:     Channel::new(),
            configured:   Signal::new(),
            encoder:      State::new(0),
            fault:        State::new(None),
            flow:         State::new(FlowMeter { pulses: 0, rate: 0 }),
            half_wave:    State::new(None),
            heard:        State::new(Heard::default()),
            inputs:       State::new(Fresh::default()),
            measured:     State::new(Fresh::default()),
            permit:       State::new(None),
            radio:        Channel::new(),
            records:      Channel::new(),
            rounds:       [const { AtomicU32::new(0) }; TASKS],
            settings:     Signal::new(),
            settled:      Signal::new(),
            snapshot:     State::new(Snapshot::default()),
            supplied:     State::new(Auxiliary::default()),
            switched:     State::new(Switched::default()),
            written:      Signal::new(),
        }
    }
}

/// Channels of all tasks.
pub struct Ports {
    /// Program and actuators.
    pub control:   control::Ports,
    /// Converter.
    pub converter: converter::Ports,
    /// Encoder of the brew unit.
    pub encoder:   counter::Ports,
    /// Flow meter.
    pub flow:      counter::FlowPorts,
    /// Guard.
    pub guard:     guard::Ports,
    /// Telegrams.
    pub office:    office::Ports,
    /// Half waves.
    pub power:     power::Ports,
    /// Radio module.
    pub radio:     radio::Ports,
    /// Parameters in the EEPROM.
    pub storage:   storage::Ports,
    /// Slow inputs.
    pub switches:  switches::Ports,
    /// Round counters.
    pub watch:     Watch,
}

/// Connect the tasks.
pub fn connect(wires: &'static mut Wires) -> Ports {
    let (acknowledged_writer, acknowledged) = wires.acknowledged.split();
    let (asked_writer, asked) = wires.asked.split();
    let (boiler_writer, boiler) = wires.boiler.split();
    let (encoder_writer, encoder) = wires.encoder.split();
    let (fault_writer, fault) = wires.fault.split();
    let (flow_writer, flow) = wires.flow.split();
    let (half_wave_writer, half_wave) = wires.half_wave.split();
    let (heard_writer, heard) = wires.heard.split();
    let (inputs_writer, inputs) = wires.inputs.split();
    let (measured_writer, measured) = wires.measured.split();
    let (permit_writer, permit) = wires.permit.split();
    let (snapshot_writer, snapshot) = wires.snapshot.split();
    let (supplied_writer, supplied) = wires.supplied.split();
    let (switched_writer, switched) = wires.switched.split();
    let counts = &wires.rounds;
    let [first, second, third, fourth, fifth] = counts.each_ref().map(Sign);
    let arrival = &wires.arrival;
    let changed = &wires.changed;
    let commands = &wires.commands;
    let configured = &wires.configured;
    let records = &wires.records;
    let settings = &wires.settings;
    let settled = &wires.settled;
    let written = &wires.written;
    Ports {
        control:   control::Ports {
            acknowledged: acknowledged_writer,
            arrival,
            asked: asked_writer,
            commands,
            encoder,
            fault,
            flow,
            half_wave,
            heard,
            inputs,
            measured,
            records,
            settings,
            settled,
            sign: first,
            snapshot: snapshot_writer,
            supplied: supplied_writer,
            written,
        },
        converter: converter::Ports { boiler: boiler_writer, measured: measured_writer, sign: second },
        encoder:   counter::Ports { count: encoder_writer },
        flow:      counter::FlowPorts { state: flow_writer },
        guard:     guard::Ports {
            acknowledged,
            asked,
            boiler,
            fault: fault_writer,
            flow,
            half_wave,
            inputs,
            measured,
            permit: permit_writer,
            sign: third,
            switched,
        },
        office:    office::Ports {
            boiler,
            changed,
            commands,
            configured,
            heard: heard_writer,
            radio: &wires.radio,
            settings,
            snapshot,
            supplied,
            switched,
            written,
        },
        power:     power::Ports {
            asked,
            half_wave: half_wave_writer,
            permit,
            sign: fourth,
            supplied,
            switched: switched_writer,
        },
        radio:     radio::Ports { configured, messages: &wires.radio },
        storage:   storage::Ports { changed, records, settled, snapshot },
        switches:  switches::Ports { arrival, inputs: inputs_writer, sign: fifth },
        watch:     Watch(counts),
    }
}
