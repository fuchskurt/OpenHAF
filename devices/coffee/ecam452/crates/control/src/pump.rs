//! Pump jobs by volume or time.

use crate::{
    job::{Call, Clearance, Slot},
    rhythm::{Check, Rhythm, reserve},
    tank::Tank,
};
use ecam_model::{
    demand::{Amount, Order, Pattern, Water},
    fault::Fault,
    observation::Inputs,
    report::{self, Progress},
    settings::Contents,
    time::Millis,
    units::Millilitres,
};

/// Longest time in milliseconds of [`Pattern::Retry`].
const RETRY: u32 = 10_000;

/// What the pump sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seen<'inputs> {
    /// Whether the pump may work.
    pub clearance: Clearance,
    /// Pulses of the flow meter, wrapping.
    pub count:     u32,
    /// Length of a half wave in µs.
    pub half_wave: Option<u16>,
    /// Filtered inputs.
    pub inputs:    &'inputs Inputs,
}

/// End of a running job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum End {
    /// Until the tank is empty.
    Empty,
    /// With this number of pulses, also those before a pause.
    Pulses(u32),
    /// After milliseconds, also those before a pause.
    Time(u32),
}

/// What a job did before a pause.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Past {
    /// Pulses.
    pulses: u32,
    /// Time in milliseconds.
    time:   u32,
}

/// Running or ended job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Run {
    /// End.
    end:     End,
    /// Before the last pause.
    past:    Past,
    /// Pattern.
    pattern: Pattern,
    /// Pulses since the last start.
    pulses:  u32,
    /// Properties of the pattern.
    rhythm:  Rhythm,
    /// Last start, and the count of the flow meter then.
    since:   (Millis, u32),
    /// Start of the window in which water has to flow, and the count then.
    window:  (Millis, u32),
}

impl Run {
    /// Get the reason to give the job up.
    fn fault(&mut self, now: Millis, count: u32) -> Option<Fault> {
        let (since, _) = self.since;
        if self.pattern == Pattern::Retry && now.since(since) >= RETRY {
            return Some(Fault::NoFlow);
        }
        let Check { pulses: least, window: length } = self.rhythm.check?;
        let (start, base) = self.window;
        if now.since(start) < length {
            return None;
        }
        self.window = (now, count);
        (count.wrapping_sub(base) < least).then_some(Fault::NoFlow)
    }

    /// Whether the job is done.
    const fn is_done(&self, now: Millis) -> bool {
        match self.end {
            End::Empty => false,
            End::Pulses(target) => self.total() >= target,
            End::Time(millis) => self.time(now) >= millis,
        }
    }

    /// Get the time without pauses in milliseconds.
    const fn time(&self, now: Millis) -> u32 {
        let (since, _) = self.since;
        now.since(since).saturating_add(self.past.time)
    }

    /// Get all pulses of the job.
    const fn total(&self) -> u32 { self.pulses.saturating_add(self.past.pulses) }

    /// Get the volume of the job.
    fn volume(&self) -> Millilitres { self.rhythm.volume(self.total()) }
}

/// Pump.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pump {
    /// Whether the last job runs.
    is_running: bool,
    /// Current or last job.
    last:       Option<Run>,
    /// Last job.
    slot:       Slot,
    /// Water in the tank.
    tank:       Tank,
}

impl Pump {
    /// Begin `task`, `None` if there is nothing to go on with.
    fn begin(&self, now: Millis, task: Water, seen: Seen<'_>) -> Option<Run> {
        let Water { amount, pattern } = task;
        let rhythm = Rhythm::new(pattern, seen.half_wave);
        let start = (now, seen.count);
        let fresh = |end| Run { end, past: Past::default(), pattern, pulses: 0, rhythm, since: start, window: start };
        Some(match amount {
            Amount::Rest => fresh(End::Empty),
            Amount::Resume => {
                let last = self.last?;
                // The time was counted when the job ended.
                let past = Past { pulses: last.total(), time: last.past.time };
                Run { past, pattern, pulses: 0, rhythm, since: start, window: start, ..last }
            },
            Amount::Time(millis) => fresh(End::Time(millis)),
            Amount::Volume(volume) => fresh(End::Pulses(rhythm.count(volume))),
        })
    }

    /// Get the learned content of the tank.
    pub const fn contents(&self) -> Contents { self.tank.contents() }

    /// Get the volume of the current or last job.
    pub fn dispensed(&self) -> Millilitres { self.last.map_or(Millilitres::ZERO, |run| run.volume()) }

    /// End the running job, which can go on later.
    const fn halt(&mut self, now: Millis) {
        if self.is_running
            && let Some(ref mut run) = self.last
        {
            run.past = Past { pulses: run.total(), time: run.time(now) };
            run.pulses = 0;
            self.tank.end(now, run.rhythm);
        }
        self.is_running = false;
    }

    /// Create a pump with the learned `contents` of the tank.
    pub const fn new(contents: Contents) -> Self {
        Self { is_running: false, last: None, slot: Slot::new(), tank: Tank::new(contents) }
    }

    /// Get the pattern of the running job.
    pub fn pattern(&self) -> Option<Pattern> { self.last.filter(|_| self.is_running).map(|run| run.pattern) }

    /// Get the progress.
    pub const fn progress(&self) -> Progress { self.slot.progress() }

    /// Get the pulses of the current or last job.
    pub fn pulses(&self) -> u32 { self.last.map_or(0, |run| run.total()) }

    /// Replace the learned content of the tank.
    pub const fn set_contents(&mut self, contents: Contents) { self.tank.set_contents(contents); }

    /// Advance the job and get the pattern of the pump with its properties.
    pub fn step(&mut self, now: Millis, order: Option<Order<Water>>, seen: Seen<'_>) -> Option<(Pattern, Rhythm)> {
        let Seen { clearance, count, half_wave: _, inputs } = seen;
        if self.is_running
            && let Some(ref mut run) = self.last
        {
            let (_, base) = run.since;
            run.pulses = count.wrapping_sub(base);
        }
        match self.slot.call(order, clearance) {
            Call::Continue => {},
            Call::Start(task) => {
                self.halt(now);
                let Some(run) = self.begin(now, task, seen) else {
                    self.slot.finish();
                    return None;
                };
                self.tank.start(now, inputs, count);
                self.last = Some(run);
                self.is_running = true;
            },
            Call::Stop => self.halt(now),
        }
        let Some(run) = self.last.as_mut().filter(|_| self.is_running) else {
            self.tank.rest(now, inputs, count);
            return None;
        };
        let is_last = run.end == End::Empty;
        let is_empty = self.tank.pump(now, inputs, count, run.rhythm, reserve(run.pattern, is_last));
        if run.is_done(now) || is_empty && is_last {
            self.slot.finish();
        } else if is_empty {
            self.slot.fail(Fault::TankEmpty);
        } else if let Some(fault) = run.fault(now, count) {
            self.slot.fail(fault);
        } else {
            return Some((run.pattern, run.rhythm));
        }
        self.halt(now);
        None
    }

    /// Get the water in the tank.
    pub fn tank(&self) -> report::Tank { self.tank.report() }
}

#[cfg(test)] mod tests;
