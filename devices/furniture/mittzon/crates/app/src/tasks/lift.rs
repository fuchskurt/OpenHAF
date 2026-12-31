//! Lift control task, for an executor of high priority. It alone drives the
//! motors. The converter wakes it for each frame.

use super::now;
use crate::{
    board::{Lapse, Lift, System},
    channels::{
        Commands,
        Report,
        liveness::Sign,
        port::{Reader, Writer},
    },
};
use deskshift_control::{
    desk::{Desk, Experience, Facts, Note},
    guard::{Evidence, permit::Permit},
    profile::Profile,
    sensors::Frame,
    stage::Output,
};
use deskshift_model::{
    command::Command,
    fault::Fault,
    observation::{Activity, Incident, Status},
    settings::Settings,
    time::{Moment, Span},
};
use embassy_time::{Duration, with_timeout};

/// Longest time for a frame.
const FRAME: Duration = Duration::from_millis(5);

/// Frames in a row that may be missing at rest, 0.25 s.
const MISSING: u8 = 50;

/// Interval of the state while the desk sleeps and waits for a restart.
const DOZE: Duration = Duration::from_millis(100);

/// Interval of the state while the desk sleeps.
const NAP: Duration = Duration::from_secs(30);

/// Interval of the state for the other tasks.
const STATE: Span = Span::from_millis(3);

/// Interval of the reports.
const REPORT: Span = Span::from_millis(20);

/// Channels of the lift task.
#[derive(Debug)]
pub struct Ports {
    /// Number of acknowledged faults.
    pub acknowledged: Writer<u32>,
    /// Commands of the remote control.
    pub commands:     &'static Commands,
    /// Outputs and measurement of a frame.
    pub evidence:     Writer<Option<Evidence>>,
    /// What the desk has learned.
    pub experience:   Writer<Experience>,
    /// Latched fault.
    pub fault:        Reader<Option<Fault>>,
    /// Note for the flash.
    pub note:         Writer<Note>,
    /// Permission of the guard.
    pub permit:       Reader<Permit>,
    /// Measurements and counts.
    pub report:       Writer<Report>,
    /// Liveness counter.
    pub sign:         Sign<'static>,
    /// State of the desk.
    pub status:       Writer<Status>,
    /// Number of the note that the flash holds.
    pub stored:       Reader<u32>,
}

/// Desk with its hardware and its channels.
struct Driver<L> {
    /// Number of acknowledged faults.
    acknowledged:  u32,
    /// Desk.
    desk:          Desk,
    /// Last fault with the measurements that show it.
    incident:      Option<Incident>,
    /// Whether the user has asked for a restart.
    is_restarting: bool,
    /// Hardware.
    lift:          L,
    /// Frames in a row that are missing.
    missing:       u8,
    /// Present fault that is noted.
    noted:         Option<Fault>,
    /// Channels.
    ports:         Ports,
    /// Time of the last report.
    reported:      Moment,
    /// Time of the last state.
    told:          Moment,
    /// Number of the last note.
    written:       u32,
}

impl<L> Driver<L>
where
    L: Lift,
{
    /// Take a `command`.
    #[optimize(size)]
    fn command(&mut self, command: Command) {
        if command == Command::Acknowledge {
            self.acknowledged = self.acknowledged.wrapping_add(1);
            self.ports.acknowledged.set(self.acknowledged);
        }
        match command {
            Command::Restart => self.is_restarting = true,
            Command::Start(..) => self.is_restarting = false,
            Command::Acknowledge
            | Command::Configure(_)
            | Command::ForgetLessons
            | Command::ForgetTime
            | Command::Renew(_)
            | Command::Stop
            | Command::Wipe => {},
        }
        // An acknowledged fault may still be in its channel for a moment.
        self.desk.command(now(), command, self.ports.fault.latest());
        // The flash has it before the next note, after which the chip may
        // reset.
        self.ports.experience.set(self.desk.experience());
    }

    /// Set the outputs, and stop the desk if the hardware has stopped it.
    fn drive(&mut self, output: Output) {
        if let Err(lapse) = self.lift.drive(output) {
            let fault = match lapse {
                Lapse::Current => Fault::CombinedCurrent,
                Lapse::Time => Fault::Lapse,
            };
            self.witness(now(), Some(fault));
            self.desk.complain(now(), fault);
        }
    }

    /// Handle a frame, `None` if it is missing.
    fn handle(&mut self, frame: Option<Frame>) {
        let at = now();
        // The last measurements are those that the guard has judged. The next
        // ones show motors that are off.
        self.witness(at, None);
        let output = if let Some(readings) = frame {
            self.missing = 0;
            let facts = Facts {
                fault:  self.ports.fault.latest(),
                permit: self.ports.permit.get(),
                stored: self.ports.stored.latest(),
            };
            self.desk.step(at, &readings, &facts)
        } else {
            self.missing = self.missing.saturating_add(1);
            // Steps get lost while the desk moves without frames.
            if !self.desk.is_quiet() || self.missing >= MISSING {
                self.witness(at, Some(Fault::Converter));
                self.desk.complain(at, Fault::Converter);
            }
            Output::Clear
        };
        self.witness(at, None);
        self.drive(output);
        self.publish(at, output);
        self.ports.sign.count();
    }

    /// Tell the other tasks about a frame.
    fn publish(&mut self, at: Moment, output: Output) {
        self.ports.evidence.set(Some(Evidence {
            at,
            complaint: self.desk.complaint(),
            output,
            purpose: self.desk.purpose(),
            reading: *self.desk.reading(),
        }));
        // The others need no more than one state in some frames.
        if at.since(self.told) >= STATE {
            self.told = at;
            let note = self.desk.note();
            if note.number != self.written {
                // A way changes both, and the flash writes them together.
                self.written = note.number;
                self.ports.experience.set(self.desk.experience());
            }
            self.ports.note.set(note);
            self.ports.status.set(self.desk.status(self.ports.fault.latest()));
        }
        if at.since(self.reported) >= REPORT {
            self.reported = at;
            self.report(at);
        }
    }

    /// Wait for a frame.
    async fn receive(&mut self) -> Option<Frame> { with_timeout(FRAME, self.lift.frame()).await.ok().flatten() }

    /// Publish the measurements.
    #[optimize(size)]
    fn report(&self, at: Moment) {
        self.ports.report.set(Report {
            diagnosis: self.desk.diagnosis(at),
            extremes:  self.desk.extremes(),
            incident:  self.incident,
            lifetime:  self.desk.lifetime(),
        });
    }

    /// Start the firmware again when the desk rests and its position is stored.
    fn restart<S>(&self)
    where
        S: System,
    {
        let note = self.desk.note();
        if self.is_restarting && self.desk.is_resting() && note.is_resting && note.number == self.ports.stored.latest()
        {
            S::reset();
        }
    }

    /// Turn the sensors off until there is something to do.
    async fn sleep<S>(&mut self)
    where
        S: System,
    {
        self.desk.pause();
        self.lift.sleep();
        self.ports.evidence.set(None);
        self.ports.sign.rest();
        let command = loop {
            self.desk.refresh(now());
            // The last frame may have been one that did not tell it, and the
            // motors cool down.
            self.ports.note.set(self.desk.note());
            let status = self.desk.status(self.ports.fault.latest());
            self.ports.status.set(Status { activity: Activity::Sleeping, ..status });
            self.report(now());
            self.restart::<S>();
            // A restart waits for the flash.
            let nap = if self.is_restarting { DOZE } else { NAP };
            match with_timeout(nap, self.ports.commands.receive()).await {
                Ok(command @ (Command::Acknowledge | Command::Start(..))) => break command,
                Ok(
                    command @ (Command::Configure(_)
                    | Command::ForgetLessons
                    | Command::ForgetTime
                    | Command::Restart
                    | Command::Renew(_)
                    | Command::Stop
                    | Command::Wipe),
                ) => {
                    self.command(command);
                },
                // The motors cool down also without a command.
                Err(_) => {},
            }
        };
        self.lift.wake().await;
        let frame = self.receive().await;
        if command == Command::Acknowledge {
            // The guard must not see the old fault again.
            self.command(command);
            self.handle(frame);
        } else {
            // The start is judged with new measurements.
            self.handle(frame);
            self.command(command);
        }
    }

    /// Note a new fault, the latched one before that `found` now, with the last
    /// measurements and the height, which it may spoil.
    #[optimize(size)]
    fn witness(&mut self, at: Moment, found: Option<Fault>) {
        let present = self.ports.fault.latest().or_else(|| self.desk.complaint()).or(found);
        if present == self.noted {
            return;
        }
        self.noted = present;
        let Some(fault) = present else { return };
        self.incident = Some(Incident {
            at: at.get().div_euclid(1_000_000).saturating_cast(),
            fault,
            height: self.desk.height(),
            readings: self.desk.diagnosis(at).readings.unwrap_or_default(),
        });
        // The remote control asks for it as soon as it sees the fault.
        self.report(at);
    }
}

/// Move the desk as far as the guard permits it.
#[inline]
pub async fn run<S, L>(
    lift: L,
    profile: &'static Profile,
    settings: Settings,
    stored: (Note, Experience),
    ports: Ports,
) -> !
where
    S: System,
    L: Lift,
{
    let at = now();
    let (note, experience) = stored;
    let desk = Desk::new(profile, at, settings, &note, experience);
    let mut driver = Driver {
        acknowledged: 0,
        desk,
        incident: None,
        is_restarting: false,
        lift,
        missing: 0,
        noted: None,
        ports,
        reported: at,
        told: at,
        written: 0,
    };
    // The sensors take longer than a frame.
    driver.ports.sign.rest();
    driver.lift.wake().await;
    loop {
        let frame = driver.receive().await;
        while let Ok(command) = driver.ports.commands.try_receive() {
            driver.command(command);
        }
        driver.handle(frame);
        driver.restart::<S>();
        if driver.desk.is_unused(now()) {
            driver.sleep::<S>().await;
        }
    }
}
