//! Runs the program and the actuators.

use crate::{
    board::loads::{HAS_HEATER, HAS_MECHANICS},
    tasks::now,
    wires::{Asked, Auxiliary, Commands, Event, Heard, Measured, Reader, Records, Sign, Snapshot, Writer, Written},
};
use ecam_control::{fresh::Fresh, machinery::Machinery};
use ecam_model::{
    demand::{Demand, Heat},
    fault::Fault,
    observation::{FlowMeter, Inputs, Mains, Observation},
    report::Report,
    settings::{Change, Settings, Storage},
    thermistor::Reading,
    time::Millis,
    units::Temperature,
};
use ecam_session::{Events, Session};
use ecam_settings::writer::Access;
use embassy_futures::select::{Either3, select3};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Ticker};

/// Longest interval between two steps.
const STEP: Duration = Duration::from_millis(10);

/// Reading that a program without the heater finds, that of 90 °C.
const BREWING: Reading = Reading::at(Temperature::from_degrees(90));

/// Function code of the commands for the standby.
const STANDBY: u8 = 0x69;

/// Channels of the task.
pub struct Ports {
    /// Number of acknowledged faults.
    pub acknowledged: Writer<u8>,
    /// Change of a switch of the brew unit.
    pub arrival:      &'static Event,
    /// What the control asks of the loads.
    pub asked:        Writer<Fresh<Asked>>,
    /// Commands for the running program.
    pub commands:     &'static Commands,
    /// Encoder edges.
    pub encoder:      Reader<u32>,
    /// Fault of the guard.
    pub fault:        Reader<Option<Fault>>,
    /// Flow meter.
    pub flow:         Reader<FlowMeter>,
    /// Length of the last half wave.
    pub half_wave:    Reader<Option<u16>>,
    /// Last sign of the control board.
    pub heard:        Reader<Heard>,
    /// Filtered inputs.
    pub inputs:       Reader<Fresh<Inputs>>,
    /// Filtered readings.
    pub measured:     Reader<Fresh<Measured>>,
    /// Changes for the EEPROM.
    pub records:      &'static Records,
    /// Changed settings.
    pub settings:     &'static Signal<CriticalSectionRawMutex, Settings>,
    /// End of a step in which nothing may be written to the EEPROM.
    pub settled:      &'static Event,
    /// Sign of life.
    pub sign:         Sign,
    /// State for the telegrams.
    pub snapshot:     Writer<Snapshot>,
    /// Supply of the other boards.
    pub supplied:     Writer<Auxiliary>,
    /// Settings before and after a telegram has changed them.
    pub written:      &'static Written,
}

impl Ports {
    /// Collect the measurements at `now`.
    fn observe(&self, now: Millis) -> Observation {
        let Measured { boiler, voltage } = self.measured.get().get(now);
        Observation {
            boiler,
            encoder: self.encoder.get(),
            flow: self.flow.get(),
            inputs: self.inputs.get().get(now),
            mains: Mains { half_wave: self.half_wave.get(), voltage },
        }
    }
}

/// Hand the changes of the program and of the mechanics over to the EEPROM.
/// What finds no place waits for the next step.
fn keep(session: &mut Session, machinery: &mut Machinery, records: &Records) {
    while !records.is_full()
        && let Some(record) = session.record()
    {
        machinery.apply(record);
        // A build without loads moves nothing that could be counted.
        if HAS_MECHANICS {
            let _is_sent: bool = records.try_send(record).is_ok();
        }
    }
    while !records.is_full()
        && let Some(record) = machinery.record()
    {
        let _is_sent: bool = records.try_send(record).is_ok();
    }
}

/// Run the machine.
#[embassy_executor::task]
pub async fn run(settings: Settings, ports: Ports) -> ! {
    let mut session = Session::new(&settings);
    let mut machinery = Machinery::new(&settings);
    let mut report = Report::default();
    let mut queued = false;
    let mut last = settings;
    let mut before = Access::Free;
    let mut ticks = Ticker::every(STEP);
    loop {
        // A build without loads stays in standby. Its control board may only
        // send it to sleep.
        let command = match select3(ticks.next(), ports.arrival.wait(), ports.commands.receive()).await {
            Either3::Third(command) if HAS_MECHANICS || command.code == STANDBY => Some(command),
            Either3::First(()) | Either3::Second(()) | Either3::Third(_) => None,
        };
        let changed = ports.settings.try_take();
        let pending = !ports.records.is_empty();
        if changed.is_some() || pending != queued {
            queued = pending;
            last = changed.unwrap_or(last);
            // A change on its way to the EEPROM is not in it.
            let storage = if pending { Storage::Pending } else { last.storage };
            session.configure(&Settings { storage, ..last });
        }
        if let Some(Change { known, new }) = ports.written.try_take() {
            session.correct(&known, &new);
            machinery.correct(&known, &new);
        }
        let now = now();
        let observation = ports.observe(now);
        let mut seen = observation;
        seen.inputs.key &= HAS_MECHANICS;
        seen.inputs.is_clicked &= HAS_MECHANICS;
        let Heard { at: heard, is_user_active } = ports.heard.get();
        let events = Events { command, heard, is_user_active };
        let (wanted, view) = if HAS_MECHANICS {
            session.step(now, &seen, &report, events)
        } else {
            session.watch(now, &seen, &report, events)
        };
        ports.acknowledged.set(session.acknowledged());
        ports.supplied.set(if session.supply() { Auxiliary::On } else { Auxiliary::Off });
        // A build without the heater runs its programs with cold water.
        let demand = if HAS_HEATER { wanted } else { Demand { heat: Heat::Off, ..wanted } };
        let (outputs, next) = machinery.step(now, &observation, &demand, ports.fault.get());
        report = Report { is_ready: next.is_ready || !HAS_HEATER, ..next };
        keep(&mut session, &mut machinery, ports.records);
        ports.asked.set(Fresh::new(now, Asked { heat: demand.heat, outputs }));
        ports.snapshot.set(Snapshot { demand, observation, report, view });
        if !HAS_HEATER && !matches!(view.function, 0 | STANDBY) {
            // No program waits for warm water.
            report.heater.reading = Some(BREWING);
        }
        let access = Access::new(&report, &view);
        if access == Access::Free && before == Access::Later {
            ports.settled.signal(());
        }
        before = access;
        ports.sign.count();
    }
}
