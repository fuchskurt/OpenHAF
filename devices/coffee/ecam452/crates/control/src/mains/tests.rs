use super::{Edge, HalfWaves, Supply, boiler_power, volts};
use ecam_model::{
    time::Millis,
    units::{Volts, Watts},
};

/// Mains whose edges a test sends one by one.
#[derive(Default)]
struct Line {
    /// Judge.
    half_waves: HalfWaves,
    /// Level.
    is_high:    bool,
    /// Time in µs.
    micros:     u32,
}

impl Line {
    /// Send an edge to the other level after `interval` µs.
    fn edge(&mut self, interval: u32) -> Option<u16> {
        self.is_high = !self.is_high;
        self.same(interval)
    }

    /// Get the time.
    const fn now(&self) -> Millis { Millis::new(self.micros.strict_div(1_000).saturating_cast()) }

    /// Send an edge with the last level after `interval` µs.
    fn same(&mut self, interval: u32) -> Option<u16> {
        self.micros = self.micros.strict_add(interval);
        self.half_waves.judge(self.now(), Edge { interval, is_high: self.is_high })
    }

    /// Create a trusted mains of 50 Hz.
    fn trusted() -> Self {
        let mut line = Self::default();
        for _ in 0_i32..17_i32 {
            line.edge(10_000);
        }
        assert_eq!(line.half_waves.supply(line.now()), Supply::Good, "16 good half waves");
        line
    }
}

#[test]
fn sixteen_good_half_waves_are_needed() {
    let mut line = Line::default();
    assert_eq!(line.edge(10_000), None, "the first edge is only the reference");
    for number in 1_i32..16_i32 {
        assert_eq!(line.edge(10_000), None, "half wave {number}");
        assert_eq!(line.half_waves.half_wave(line.now()), None, "not trusted yet");
    }
    assert_eq!(line.edge(10_000), Some(10_000), "the sixteenth");
    assert_eq!(line.half_waves.half_wave(line.now()), Some(10_000), "trusted");
}

#[test]
fn only_plausible_lengths_count() {
    for (interval, is_valid) in
        [(7_600, false), (7_601, true), (8_333, true), (10_000, true), (11_099, true), (11_100, false), (20_000, false)]
    {
        let mut line = Line::trusted();
        assert_eq!(line.edge(interval).is_some(), is_valid, "{interval} µs");
    }
}

#[test]
fn a_gap_needs_sixteen_new_half_waves() {
    let mut line = Line::trusted();
    assert_eq!(line.edge(20_000), None, "a missing edge");
    assert_eq!(line.half_waves.supply(line.now()), Supply::Interrupted, "not trusted");
    let first = (1_i32..100_i32).find(|_| line.edge(10_000).is_some());
    assert_eq!(first, Some(16_i32), "sixteen again");
}

#[test]
fn a_spike_within_a_half_wave_is_ignored() {
    let mut line = Line::trusted();
    assert_eq!(line.edge(3_000), None, "a spike");
    assert_eq!(line.edge(20), None, "its end");
    assert_eq!(line.edge(6_980), Some(10_000), "the real edge");
}

#[test]
fn the_level_has_to_alternate() {
    let mut line = Line::trusted();
    assert_eq!(line.same(10_000), None, "the same level twice");
    assert_eq!(line.edge(50), Some(10_050), "the level after it");
}

#[test]
fn noise_does_not_keep_the_supply_alive() {
    let mut line = Line::trusted();
    let start = line.now();
    let mut interrupted = None;
    let mut lost = None;
    while line.now().since(start) < 200 {
        assert_eq!(line.edge(500), None, "noise is no half wave");
        let since = line.now().since(start);
        match line.half_waves.supply(line.now()) {
            Supply::Good => {},
            Supply::Interrupted => _ = interrupted.get_or_insert(since),
            Supply::Lost => _ = lost.get_or_insert(since),
        }
    }
    assert!(interrupted.is_some_and(|since| since <= 31), "triacs off after {interrupted:?} ms");
    assert!(lost.is_some_and(|since| (100..=101).contains(&since)), "all off after {lost:?} ms");
}

#[test]
fn a_silent_line_is_lost_by_the_clock() {
    let line = Line::trusted();
    for (later, supply) in [
        (0, Supply::Good),
        (30, Supply::Good),
        (31, Supply::Interrupted),
        (100, Supply::Interrupted),
        (101, Supply::Lost),
    ] {
        assert_eq!(line.half_waves.supply(line.now().after(later)), supply, "{later} ms later");
    }
    assert_eq!(HalfWaves::default().supply(Millis::START), Supply::Lost, "before the first edge");
}

#[test]
fn an_overflown_timer_does_not_make_a_half_wave() {
    let mut line = Line::trusted();
    line.micros = line.micros.strict_add(0x0001_0000);
    assert_eq!(line.edge(10_000), None, "75.5 ms that a 16-bit timer shows as 10");
}

#[test]
fn voltage_and_power_follow_the_reading() {
    for (reading, voltage) in [(784, 220), (818, 230), (900, 252), (1_023, 287)] {
        assert_eq!(volts(reading), Volts::new(voltage), "{reading}");
    }
    assert_eq!(boiler_power(Volts::new(230)), Watts::new(1_399), "the rated power");
    assert_eq!(boiler_power(Volts::new(0)), Watts::new(0), "no mains");
    assert_eq!(boiler_power(Volts::new(u16::MAX)), Watts::new(u16::MAX), "saturated");
}
