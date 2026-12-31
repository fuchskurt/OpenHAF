//! Desk with its guard and its flash.

use crate::leg::Leg;
use deskshift_control::{
    desk::{Desk, Experience, Facts, Note},
    guard::{Evidence, Guard, permit::Permit},
    profile::Profile,
    sensors::{SCANS, Scan},
    stage::Output,
};
use deskshift_model::{
    command::{Command, Movement, Ticket},
    fault::Fault,
    legs::Legs,
    observation::Outcome,
    settings::Settings,
    time::{Moment, Span},
    units::{Duty, Level, Steps},
};

/// Interval of the frames in µs.
const FRAME: u32 = 368;

/// Interval of the renewals in frames, about 0.1 s.
const RENEWAL: u32 = 272;

/// Frames that the flash needs for a record.
const STORING: u32 = 3;

/// Simulated desk.
#[derive(Debug)]
#[expect(clippy::partial_pub_fields, reason = "the tests change what the desk stands on")]
pub struct Bench {
    /// Time of the last change of the outputs.
    changed:         Moment,
    /// Desk.
    pub desk:        Desk,
    /// Frames since the start.
    frames:          u32,
    /// Guard.
    pub guard:       Guard,
    /// Whether the flash works.
    pub has_flash:   bool,
    /// Whether the guard runs.
    pub is_guarded:  bool,
    /// Whether the remote control renews its movement.
    pub is_renewed:  bool,
    /// Legs.
    pub legs:        Legs<Leg>,
    /// Time.
    now:             Moment,
    /// Outputs.
    output:          Output,
    /// Lowest duty sum and highest current since the last look.
    pub peak:        Legs<Duty>,
    /// Permit.
    permit:          Option<Permit>,
    /// Profile.
    profile:         &'static Profile,
    /// What the flash holds.
    stored:          Note,
    /// Frames since the desk has other positions than the flash.
    storing:         u32,
    /// Supply without a load.
    pub supply:      u16,
    /// Temperature.
    pub temperature: u16,
    /// Last ticket.
    ticket:          Ticket,
}

impl Bench {
    /// Clear the fault.
    #[inline]
    pub fn acknowledge(&mut self) {
        self.guard.acknowledge();
        self.desk.command(self.now, Command::Acknowledge, None);
    }

    /// Give a `command`.
    #[inline]
    pub fn command(&mut self, command: Command) { self.desk.command(self.now, command, self.guard.fault()); }

    /// Get the latched fault.
    #[inline]
    #[must_use = "the fault is only read"]
    pub const fn fault(&self) -> Option<Fault> { self.guard.fault() }

    /// Run until the last movement has an outcome, at most for `millis`, and
    /// get the time in milliseconds.
    #[inline]
    pub fn finish(&mut self, millis: u32) -> u32 {
        let start = self.now;
        while self.outcome() == Some(Outcome::Running) && self.now.since(start) < Span::from_millis(millis) {
            self.step();
        }
        self.now.since(start).micros().saturating_div(1_000)
    }

    /// Whether a motor is on.
    #[inline]
    #[must_use = "the motors are only read"]
    pub fn is_driven(&self) -> bool { self.output.driven().is_some() }

    /// Create a desk whose legs are at these positions above their lower ends,
    /// and whose flash holds `stored`.
    #[inline]
    #[must_use = "the desk is only made"]
    pub fn new(profile: &'static Profile, places: Legs<i64>, stored: Option<Legs<i32>>) -> Self {
        let place = stored.map(|positions| positions.map(Steps::new));
        let note = Note { is_resting: true, place, ..Note::default() };
        Self {
            desk: Desk::new(profile, Moment::START, Settings::default(), &note, Experience::default()),
            guard: Guard::default(),
            is_guarded: true,
            is_renewed: true,
            legs: places.map(Leg::new),
            peak: Legs::default(),
            supply: 3_200,
            temperature: 480,
            has_flash: true,
            frames: 0,
            output: Output::Rest,
            changed: Moment::START,
            permit: None,
            profile,
            stored: note,
            storing: 0,
            ticket: Ticket::default(),
            now: Moment::START,
        }
    }

    /// Get the time.
    #[inline]
    #[must_use = "the time is only read"]
    pub const fn now(&self) -> Moment { self.now }

    /// Get the outcome of the last movement.
    #[inline]
    #[must_use = "the outcome is only read"]
    pub fn outcome(&self) -> Option<Outcome> {
        self.desk.status(self.fault()).last.filter(|&(ticket, _)| ticket == self.ticket).map(|(_, outcome)| outcome)
    }

    /// Restart the firmware of a resting desk, which then only knows what the
    /// flash holds.
    #[inline]
    pub fn restart(&mut self) {
        let settings = self.desk.settings();
        self.desk = Desk::new(self.profile, self.now, settings, &self.stored, self.desk.experience());
        self.stored.number = 0;
        self.guard = Guard::default();
        self.permit = None;
        self.output = Output::Rest;
    }

    /// Run for `millis`.
    #[inline]
    pub fn run(&mut self, millis: u32) {
        let end = self.now.after(Span::from_millis(millis));
        while self.now < end {
            self.step();
        }
    }

    /// Read all inputs.
    fn scan(&self) -> Scan {
        let currents = Legs { one: self.legs.one.current(), two: self.legs.two.current() };
        let sum = currents.one.get().saturating_add(currents.two.get());
        // Noise of a few counts.
        let noise = |factor: u32| u16::try_from(self.frames.wrapping_mul(factor).wrapping_shr(7) & 15).unwrap_or(0);
        let pressure = |force: i64, factor: u32| {
            Level::new(
                force.saturating_add(2_000).saturating_add(noise(factor).into()).clamp(0, 4_095).saturating_cast(),
            )
        };
        Scan {
            currents,
            halls: Legs { one: self.legs.one.hall(), two: self.legs.two.hall() },
            pressures: Legs {
                one: pressure(self.legs.one.pressure(), 7_919),
                two: pressure(self.legs.two.pressure(), 6_151),
            },
            supply: Level::new(self.supply.saturating_sub(sum.saturating_div(20))),
            temperature: Level::new(self.temperature),
        }
    }

    /// Start a `movement`.
    #[inline]
    pub fn start(&mut self, movement: Movement) {
        self.ticket = self.ticket.next();
        self.command(Command::Start(self.ticket, movement));
    }

    /// Run one frame.
    ///
    /// # Panics
    /// If the outputs break a rule of the power stage or of the flash.
    #[inline]
    pub fn step(&mut self) {
        self.now = self.now.after(Span::from_micros(FRAME));
        self.frames = self.frames.saturating_add(1);
        if self.is_renewed && self.frames.is_multiple_of(RENEWAL) {
            self.command(Command::Renew(self.ticket));
        }
        let (direction, duties) = match self.output {
            Output::Drive(way, duties) => (Some(way), duties),
            Output::Clear | Output::Rest => (None, Legs::both(Duty::OFF)),
        };
        self.legs.one.run(FRAME.into(), direction.map(|way| (way, duties.one)));
        self.legs.two.run(FRAME.into(), direction.map(|way| (way, duties.two)));
        let scan = self.scan();
        let facts = Facts { fault: self.guard.fault(), permit: self.permit, stored: self.stored.number };
        let output = self.desk.step(self.now, &[scan; SCANS], &facts);
        self.watch(output);
        self.store();
        if self.is_guarded {
            let evidence = Evidence {
                at: self.now,
                complaint: self.desk.complaint(),
                output,
                purpose: self.desk.purpose(),
                reading: *self.desk.reading(),
            };
            self.permit = Some(self.guard.check(self.profile, &evidence));
        }
    }

    /// Keep the positions of the desk in the flash.
    fn store(&mut self) {
        let note = self.desk.note();
        if !self.has_flash || self.stored == note {
            self.storing = 0;
            return;
        }
        self.storing = self.storing.saturating_add(1);
        if self.storing >= STORING {
            self.storing = 0;
            self.stored = note;
        }
    }

    /// Get what the flash holds.
    #[inline]
    #[must_use = "the positions are only read"]
    pub const fn stored(&self) -> Option<Legs<Steps>> { self.stored.place }

    /// Check the rules of the outputs.
    fn watch(&mut self, output: Output) {
        let before = self.output;
        let gap = self.now.since(self.changed);
        let is_order =
            !matches!((before, output), (Output::Rest, Output::Drive(..)) | (Output::Drive(..), Output::Rest));
        assert!(is_order, "the inputs are low while an enable line changes: {before:?}, {output:?}");
        let is_changed = match (before, output) {
            (Output::Drive(one, _), Output::Drive(other, _)) => {
                assert_eq!(one, other, "both enable lines change at once");
                false
            },
            (Output::Clear, Output::Drive(_, duties)) => {
                assert_eq!(duties, Legs::both(Duty::OFF), "a duty before the enable line");
                true
            },
            _ => before != output,
        };
        if is_changed {
            assert!(before == Output::Rest || output == Output::Clear || gap >= Span::from_millis(2), "too fast");
            self.changed = self.now;
        }
        if let Output::Drive(_, duties) = output {
            let is_on = duties != Legs::both(Duty::OFF);
            let is_noted = self.stored.place.is_none() && !self.stored.is_resting;
            assert!(!is_on || is_noted, "the flash is not ready while the desk moves");
            self.peak = Legs { one: self.peak.one.max(duties.one), two: self.peak.two.max(duties.two) };
        }
        self.output = output;
    }
}
