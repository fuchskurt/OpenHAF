//! Counters for flow meter and encoder.

use ecam_model::{observation::FlowMeter, time::Millis};

/// Shortest time between two edges of the encoder in milliseconds.
const GAP: u32 = 5;

/// Time in milliseconds without an edge after which the flow meter stands.
const STILL: u32 = 5_000;
/// Edges with which the filter of the flow meter begins.
const FIRST: u16 = 4;
/// Milliseconds in which the pulses of the rate are counted.
const SPAN: u16 = 10_000;

/// Counter of the encoder.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Encoder {
    /// Counted edges, wrapping.
    edges: u32,
    /// Level and time of the last change.
    last:  Option<(bool, Millis)>,
}

impl Encoder {
    /// Get the counted edges, wrapping.
    #[inline]
    #[must_use = "the count is only read"]
    pub const fn count(&self) -> u32 { self.edges }

    /// Handle an edge at `now` to `level`. It counts if the last change is long
    /// enough ago.
    #[inline]
    pub fn edge(&mut self, now: Millis, level: bool) {
        if self.last.is_some_and(|(before, _)| before == level) {
            return;
        }
        if self.last.is_none_or(|(_, since)| now.since(since) >= GAP) {
            self.edges = self.edges.wrapping_add(1);
        }
        self.last = Some((level, now));
    }
}

/// Counter of the flow meter with the filter of the original firmware for its
/// rate.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Meter {
    /// Edges since the last standstill, at most [`FIRST`].
    edges:  u16,
    /// Filtered time in milliseconds, in the end four times that between two
    /// edges.
    filter: u16,
    /// Level and time of the last change.
    last:   Option<(bool, Millis)>,
    /// Pulses and rate.
    state:  FlowMeter,
}

impl Meter {
    /// Handle an edge at `now` to `level`. A spike that is over before its
    /// level is read does not count.
    #[inline]
    pub fn edge(&mut self, now: Millis, level: bool) {
        if self.last.is_some_and(|(before, _)| before == level) {
            return;
        }
        if level {
            self.state.pulses = self.state.pulses.wrapping_add(1);
        }
        let time = self.last.replace((level, now)).map_or(u32::MAX, |(_, before)| now.since(before));
        if time >= STILL {
            self.edges = 0;
            self.filter = 0;
            self.state.rate = 0;
            return;
        }
        let sum = self.filter.saturating_add(time.saturating_cast());
        self.filter = if self.edges < FIRST {
            self.edges = self.edges.saturating_add(1);
            sum.checked_div(self.edges).unwrap_or(0)
        } else {
            sum.saturating_sub(self.filter.wrapping_shr(2))
        };
        self.state.rate = SPAN.checked_div(self.filter.wrapping_shr(1)).unwrap_or(0);
    }

    /// Get pulses and rate.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn state(&self) -> FlowMeter { self.state }
}

#[cfg(test)]
mod tests {
    use super::{Encoder, Meter};
    use ecam_model::{observation::FlowMeter, time::Millis};

    /// Count `edges` of the encoder with their times.
    fn count(edges: &[(u32, bool)]) -> u32 {
        let mut counter = Encoder::default();
        for &(at, level) in edges {
            counter.edge(Millis::new(at.into()), level);
        }
        counter.count()
    }

    #[test]
    fn the_encoder_counts_both_edges() {
        assert_eq!(count(&[(0, true), (8, false), (16, true), (24, false)]), 4, "each edge");
        assert_eq!(count(&[(0, true), (8, true), (16, true)]), 1, "the level did not change");
    }

    #[test]
    fn each_change_restarts_the_gap_of_the_encoder() {
        let edges = [(0, true), (1, false), (2, true), (3, false), (4, true), (12, false)];
        assert_eq!(count(&edges), 2, "two edges, one of them bounces");
        assert_eq!(count(&[(0, true), (4, false), (8, true), (12, false), (17, true)]), 2, "too fast for 5 ms");
    }

    #[test]
    fn spikes_at_the_flow_meter_are_no_pulses() {
        let mut meter = Meter::default();
        for (at, level) in [(0, true), (10, true), (50, false), (60, false), (100, true), (101, true)] {
            meter.edge(Millis::new(at), level);
        }
        assert_eq!(meter.state(), FlowMeter { pulses: 2, rate: 400 }, "only real changes");
    }

    #[test]
    fn the_flow_meter_counts_every_pulse_and_filters_its_rate() {
        let mut meter = Meter::default();
        let mut rates = [0_u16; 24];
        for (at, rate) in (0_u32..).step_by(50).zip(&mut rates) {
            meter.edge(Millis::new(at.into()), at.is_multiple_of(100));
            *rate = meter.state().rate;
        }
        // From a run of the original.
        assert_eq!(rates.first_chunk(), Some(&[0, 400, 400, 625, 1_000, 312, 204]), "the filter begins");
        assert_eq!(meter.state(), FlowMeter { pulses: 12, rate: 100 }, "ten pulses per second");
        meter.edge(Millis::new(9_000), true);
        assert_eq!(meter.state(), FlowMeter { pulses: 13, rate: 0 }, "it counts after a pause, too");
        meter.edge(Millis::new(9_050), false);
        assert_eq!(meter.state().rate, 400, "a new start of the filter");
    }
}
