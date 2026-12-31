//! Answers the requests of the remote control.

use crate::channels::Report;
use deskshift_model::{
    command::{Command, Movement, Ticket},
    observation::{Activity, Incident, Outcome, Status, Traffic},
    settings::{Settings, Slot},
    units::Height,
};
use deskshift_protocol::{
    reply::{Identity, Metrics, Reply},
    request::{Interval, Request, Travel},
};

/// Number of faults that are kept.
const INCIDENTS: usize = 8;

/// What follows from a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Give a command to the desk.
    Command(Command),
    /// Nothing.
    None,
    /// Store the first settings, and let the desk forget everything and
    /// restart.
    Reset,
    /// Store the new settings, and give them to the desk.
    Settings,
    /// Send the measurements at this interval, `None` for never.
    Stream(Option<Interval>),
}

/// What the remote control may know, and the settings.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Office {
    /// Versions and travel.
    identity:  Identity,
    /// Last faults, the newest first.
    incidents: [Option<Incident>; INCIDENTS],
    /// Measurements and counts.
    report:    Report,
    /// Settings.
    settings:  Settings,
    /// State of the desk.
    status:    Status,
    /// Number of the last movement.
    ticket:    Ticket,
    /// Counts of the serial port.
    traffic:   Traffic,
    /// Time since the start in seconds.
    uptime:    u32,
}

impl Office {
    /// Get the settings after a request, `None` if its values are not possible.
    #[optimize(size)]
    fn changed(&self, request: Request) -> Option<Settings> {
        let mut settings = self.settings;
        let is_possible = |height: Height| self.identity.lowest <= height && height <= self.identity.highest;
        match request {
            Request::Forget(slot) => settings.store(slot, None),
            Request::Lock(lock) => settings.lock = lock,
            Request::SetRange(lowest, highest) => {
                let from = lowest.unwrap_or(self.identity.lowest);
                let to = highest.unwrap_or(self.identity.highest);
                if !is_possible(from) || !is_possible(to) || from >= to {
                    return None;
                }
                settings.lowest = lowest;
                settings.highest = highest;
            },
            Request::SetSensitivity(sensitivity) => settings.sensitivity = sensitivity,
            Request::SetSpeed(speed) => settings.speed = speed,
            Request::SetDescent(speed) => settings.descent = speed,
            Request::Store(slot, height) => {
                let place = height.or(self.status.height)?;
                // A resting desk may be a little behind the end of its travel.
                let stored = place.max(self.identity.lowest).min(self.identity.highest);
                if height.is_some_and(|wish| wish != stored) {
                    return None;
                }
                settings.store(slot, Some(stored));
            },
            Request::Acknowledge
            | Request::Diagnose
            | Request::ForgetLessons
            | Request::ForgetTime
            | Request::Identify
            | Request::Incident(_)
            | Request::Metrics
            | Request::Renew(_)
            | Request::Reset
            | Request::Restart
            | Request::Settings
            | Request::Start(_)
            | Request::Status
            | Request::Stop
            | Request::Stream(_) => return None,
        }
        Some(settings)
    }

    /// Count a damaged frame.
    pub const fn count_damaged(&mut self) { self.traffic.damaged = self.traffic.damaged.saturating_add(1); }

    /// Count a valid frame.
    pub const fn count_received(&mut self) { self.traffic.received = self.traffic.received.saturating_add(1); }

    /// Create an office.
    pub fn new(identity: Identity, settings: Settings) -> Self {
        Self {
            identity,
            incidents: [None; INCIDENTS],
            report: Report::default(),
            settings,
            status: Status::default(),
            ticket: Ticket::default(),
            traffic: Traffic::default(),
            uptime: 0,
        }
    }

    /// Take a new state of the desk.
    pub const fn observe(&mut self, status: Status) { self.status = status; }

    /// Handle a `request`, and get the answer and what follows.
    #[optimize(size)]
    pub fn request(&mut self, request: Request) -> (Reply, Action) {
        let reply = match request {
            Request::Acknowledge => return (Reply::Done, Action::Command(Command::Acknowledge)),
            Request::ForgetTime => return (Reply::Done, Action::Command(Command::ForgetTime)),
            Request::ForgetLessons => return (Reply::Done, Action::Command(Command::ForgetLessons)),
            Request::Renew(ticket) => return (Reply::Done, Action::Command(Command::Renew(ticket))),
            Request::Stop => return (Reply::Done, Action::Command(Command::Stop)),
            Request::Stream(interval) => return (Reply::Done, Action::Stream(interval)),
            Request::Start(travel) => return self.start(travel),
            Request::Restart => return self.restart(),
            Request::Reset => {
                return match self.restart() {
                    (reply, Action::Command(Command::Restart)) => {
                        self.settings = Settings::default();
                        (reply, Action::Reset)
                    },
                    refused => refused,
                };
            },
            Request::Diagnose => Reply::Diagnosis(self.report.diagnosis),
            Request::Identify => Reply::Identity(self.identity),
            Request::Incident(number) => {
                Reply::Incident(number, self.incidents.get(usize::from(number)).copied().flatten())
            },
            Request::Metrics => Reply::Metrics(Metrics {
                extremes: self.report.extremes,
                lifetime: self.report.lifetime,
                traffic:  self.traffic,
                uptime:   self.uptime,
            }),
            Request::Settings => Reply::Settings(self.settings),
            Request::Status => Reply::Status(self.status),
            Request::Forget(_)
            | Request::Lock(_)
            | Request::SetRange(..)
            | Request::SetSensitivity(_)
            | Request::SetSpeed(_)
            | Request::SetDescent(_)
            | Request::Store(..) => {
                return match self.changed(request) {
                    Some(settings) => {
                        self.settings = settings;
                        (Reply::Done, Action::Settings)
                    },
                    None => (Reply::Invalid, Action::None),
                };
            },
        };
        (reply, Action::None)
    }

    /// Start the firmware again, if no movement runs or is about to start.
    fn restart(&self) -> (Reply, Action) {
        let is_free = matches!(self.status.activity, Activity::Resting | Activity::Sleeping);
        let is_told = self.ticket == Ticket::default()
            || self.status.last.is_some_and(|(ticket, outcome)| ticket == self.ticket && outcome != Outcome::Running);
        if is_free && is_told {
            (Reply::Done, Action::Command(Command::Restart))
        } else {
            (Reply::Invalid, Action::None)
        }
    }

    /// Get the settings.
    pub const fn settings(&self) -> Settings { self.settings }

    /// Start a movement.
    #[optimize(size)]
    fn start(&mut self, travel: Travel) -> (Reply, Action) {
        let preset = |slot: Slot| self.settings.preset(slot);
        let movement = match travel {
            Travel::Go(height) => Some(Movement::Go(height)),
            Travel::Home => Some(Movement::Home),
            Travel::Recall(slot) => preset(slot).map(Movement::Go),
            Travel::Shift(way) => Some(Movement::Shift(way)),
            Travel::Toward(direction) => Some(Movement::Toward(direction)),
        };
        let Some(known) = movement else { return (Reply::Invalid, Action::None) };
        self.ticket = self.ticket.next();
        (Reply::Started(self.ticket), Action::Command(Command::Start(self.ticket, known)))
    }

    /// Get the last state of the desk.
    pub const fn status(&self) -> Status { self.status }

    /// Take new measurements, and note a new fault.
    pub fn update(&mut self, report: Report, uptime: u32) {
        if report.incident.is_some() && report.incident != self.report.incident {
            self.incidents.rotate_right(1);
            let [ref mut newest, ..] = self.incidents;
            *newest = report.incident;
        }
        self.report = report;
        self.uptime = uptime;
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Office};
    use crate::channels::Report;
    use deskshift_model::{
        command::{Command, Movement, Ticket},
        fault::Fault,
        observation::{Activity, Incident, Outcome, Readings, Status},
        settings::{Lock, Settings, Slot},
        units::Height,
    };
    use deskshift_protocol::{
        reply::{Identity, Reply},
        request::{Request, Travel},
    };

    /// Create an office for a desk at 80 cm.
    fn office() -> Office {
        let identity = Identity {
            firmware: [1, 2, 3],
            highest:  Height::from_millimetres(1_260),
            lowest:   Height::from_millimetres(620),
            protocol: 1,
            reset:    0,
        };
        let mut office = Office::new(identity, Settings::default());
        office.observe(Status { height: Some(Height::from_millimetres(800)), ..Status::default() });
        office
    }

    /// Get the preset `index`.
    fn slot(index: u8) -> Slot { Slot::ALL.into_iter().nth(index.into()).unwrap_or(Slot::FIRST) }

    #[test]
    fn each_movement_has_its_ticket() {
        let mut office = office();
        for (number, travel, movement) in [
            (1, Travel::Go(Height::from_tenths(9_000)), Movement::Go(Height::from_tenths(9_000))),
            (2, Travel::Shift(-150), Movement::Shift(-150)),
        ] {
            let ticket = Ticket::new(number);
            let command = Command::Start(ticket, movement);
            assert_eq!(
                office.request(Request::Start(travel)),
                (Reply::Started(ticket), Action::Command(command)),
                "{travel:?}"
            );
        }
        let home = Command::Start(Ticket::new(3), Movement::Home);
        assert_eq!(office.request(Request::Start(Travel::Home)).1, Action::Command(home), "the reference");
    }

    #[test]
    fn presets_are_stored_and_recalled() {
        let mut office = office();
        let recall = Request::Start(Travel::Recall(slot(2)));
        assert_eq!(office.request(recall), (Reply::Invalid, Action::None), "an empty one");
        assert_eq!(
            office.request(Request::Store(slot(2), None)),
            (Reply::Done, Action::Settings),
            "the present height"
        );
        let command = Command::Start(Ticket::new(1), Movement::Go(Height::from_millimetres(800)));
        assert_eq!(office.request(recall).1, Action::Command(command), "it is known");
        let high = Request::Store(slot(1), Some(Height::from_millimetres(1_300)));
        assert_eq!(office.request(high), (Reply::Invalid, Action::None), "too high");
        assert_eq!(office.request(Request::Forget(slot(2))).1, Action::Settings, "cleared");
        assert_eq!(office.request(recall), (Reply::Invalid, Action::None), "empty again");
    }

    #[test]
    fn a_range_has_to_be_one() {
        let mut office = office();
        let height = |number| Some(Height::from_millimetres(number));
        for (lowest, highest, is_possible) in [
            (None, None, true),
            (height(700), height(1_100), true),
            (height(1_100), height(700), false),
            (height(500), None, false),
            (None, height(1_300), false),
            (height(700), height(700), false),
        ] {
            let (reply, _) = office.request(Request::SetRange(lowest, highest));
            assert_eq!(reply == Reply::Done, is_possible, "{lowest:?} to {highest:?}");
        }
        assert_eq!(
            (office.settings.lowest, office.settings.highest),
            (height(700), height(1_100)),
            "the last possible one"
        );
        assert_eq!(office.request(Request::Lock(Lock::Locked)).1, Action::Settings, "a lock");
        assert_eq!(office.settings.lock, Lock::Locked, "it is kept");
    }

    #[test]
    fn a_moving_desk_does_not_restart() {
        let mut office = office();
        let restart = Action::Command(Command::Restart);
        assert_eq!(office.request(Request::Restart).1, restart, "at rest");
        office.request(Request::Start(Travel::Home));
        assert_eq!(office.request(Request::Restart), (Reply::Invalid, Action::None), "a movement is about to start");
        let last = Some((Ticket::new(1), Outcome::Arrived));
        office.observe(Status { last, ..Status::default() });
        assert_eq!(office.request(Request::Restart).1, restart, "it is over");
        office.observe(Status { activity: Activity::Homing, ..Status::default() });
        assert_eq!(office.request(Request::Restart), (Reply::Invalid, Action::None), "not now");
    }

    #[test]
    fn a_reset_needs_a_resting_desk() {
        let mut office = office();
        assert_eq!(office.request(Request::Lock(Lock::Locked)).1, Action::Settings, "a setting");
        office.observe(Status { activity: Activity::Homing, ..Status::default() });
        assert_eq!(office.request(Request::Reset), (Reply::Invalid, Action::None), "not now");
        assert_eq!(office.settings.lock, Lock::Locked, "it is kept");
        office.observe(Status::default());
        assert_eq!(office.request(Request::Reset), (Reply::Done, Action::Reset), "at rest");
        assert_eq!(office.settings, Settings::default(), "the first settings");
    }

    #[test]
    fn faults_are_noted_once() {
        let mut office = office();
        let broken = |at, fault| {
            let incident = Some(Incident { at, fault, height: None, readings: Readings::default() });
            Report { incident, ..Report::default() }
        };
        for (at, fault) in [(3, Fault::Crooked), (3, Fault::Crooked), (9, Fault::Crooked), (9, Fault::Lapse)] {
            office.update(broken(at, fault), at);
        }
        let mut fault = |number| {
            let (reply, _) = office.request(Request::Incident(number));
            if let Reply::Incident(_, incident) = reply { incident.map(|known| known.fault) } else { None }
        };
        assert_eq!(
            [fault(0), fault(1), fault(2), fault(3), fault(200)],
            [Some(Fault::Lapse), Some(Fault::Crooked), Some(Fault::Crooked), None, None],
            "three"
        );
    }
}
