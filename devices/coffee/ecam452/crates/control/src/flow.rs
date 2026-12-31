//! Whether water flows, from the pulses of the flow meter.

use crate::rhythm::Rhythm;
use ecam_model::time::Millis;

/// Time in milliseconds without a pulse after which nothing flows, beyond the
/// pause of the pattern. With a step of 10 ms and a half wave of 12 ms the
/// heater is off within 0.5 s.
const STILL: u32 = 478;
/// Time in milliseconds without a pulse after which the rate of the flow meter
/// is no longer valid.
const STALE: u32 = 5_000;

/// Flow of the running pump.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Flow {
    /// Count of the last step.
    count: Option<u32>,
    /// Pulses of the last step.
    fresh: u32,
    /// Last pulse.
    pulse: Option<Millis>,
    /// End of the time for which the last pulse counts.
    until: Option<Millis>,
}

impl Flow {
    /// Get the pulses of the last step.
    pub const fn fresh(&self) -> u32 { self.fresh }

    /// Get the `rate` of the flow meter, 0 if it is from an earlier flow.
    pub fn rate(&self, now: Millis, rate: u16) -> u16 {
        if self.pulse.is_some_and(|last| now.since(last) < STALE) { rate } else { 0 }
    }

    /// Take the `count` of the flow meter while the pump follows `rhythm`, and
    /// get whether water flows. `half_wave` is in µs.
    pub fn step(&mut self, now: Millis, count: u32, rhythm: Option<Rhythm>, half_wave: u16) -> bool {
        self.fresh = count.wrapping_sub(self.count.replace(count).unwrap_or(count));
        let has_pulse = self.fresh > 0;
        if has_pulse {
            self.pulse = Some(now);
        }
        let Some(Rhythm { check: _, on, period, pulses: _ }) = rhythm else {
            self.until = None;
            return false;
        };
        if has_pulse {
            let pause = u32::from(period.saturating_sub(on)).saturating_mul(half_wave.into()).wrapping_div(1_000);
            self.until = Some(now.after(STILL.saturating_add(pause)));
        }
        self.until.is_some_and(|end| now < end)
    }
}

#[cfg(test)]
mod tests {
    use super::Flow;
    use crate::rhythm::Rhythm;
    use ecam_model::{demand::Pattern, time::Millis};

    /// Get for how long a pulse counts with `pattern`.
    fn lasting(pattern: Pattern) -> u32 {
        let (mut flow, rhythm) = (Flow::default(), Some(Rhythm::new(pattern, None)));
        assert!(!flow.step(Millis::START, 7, rhythm, 10_000), "the first count is the base");
        assert!(flow.step(Millis::START, 8, rhythm, 10_000), "a pulse");
        (1..10_000).find(|&time| !flow.step(Millis::new(time.into()), 8, rhythm, 10_000)).unwrap_or(u32::MAX)
    }

    #[test]
    fn the_flow_ends_after_the_pause_of_the_pattern() {
        assert_eq!(lasting(Pattern::Full), 478, "without a pause");
        assert_eq!(lasting(Pattern::Trickle), 1_298, "a pause of 82 half waves");
        assert_eq!(lasting(Pattern::Pot), 3_478, "a pause of 300 half waves");
    }

    #[test]
    fn nothing_flows_without_the_pump() {
        let mut flow = Flow::default();
        let rhythm = Some(Rhythm::new(Pattern::Full, None));
        assert!(!flow.step(Millis::START, 0, rhythm, 10_000), "no pulse yet");
        assert!(flow.step(Millis::new(10), 1, rhythm, 10_000), "a pulse");
        assert!(!flow.step(Millis::new(20), 2, None, 10_000), "the pump is off");
        assert!(!flow.step(Millis::new(30), 2, rhythm, 10_000), "a new start needs a new pulse");
        assert_eq!(flow.rate(Millis::new(5_019), 90), 90, "the rate of the last pulse");
        assert_eq!(flow.rate(Millis::new(5_020), 90), 0, "too old");
    }
}
