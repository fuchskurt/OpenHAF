use super::{Filters, Levels, accessory};
use ecam_model::{
    observation::{Accessory, Inputs},
    time::Millis,
};

/// Levels of a machine at rest: closed, away from home, nothing at the outlet.
const REST: Levels = Levels {
    codes: Some([true; 4]),
    pb1:   false,
    pb12:  true,
    pb13:  false,
    pb2:   true,
    pc6:   false,
    pc7:   false,
    pf1:   true,
};

/// Levels of the hot water spout.
const SPOUT: [bool; 4] = [false, false, true, true];

/// Filters with their clock.
struct Bench {
    /// Tested filters.
    filters: Filters,
    /// Time.
    now:     Millis,
}

impl Bench {
    /// Get the time in milliseconds until `is_seen` holds with `levels`.
    fn delay(&mut self, levels: &Levels, is_seen: impl Fn(&Inputs) -> bool) -> Option<u32> {
        (1..=4_000).find(|_| is_seen(&self.step(levels)))
    }

    /// Take samples for `millis` ms and get the last inputs.
    fn hold(&mut self, millis: u32, levels: &Levels) -> Inputs {
        (0..millis).fold(Inputs::default(), |_, _| self.step(levels))
    }

    /// Create filters after the start.
    fn new() -> Self { Self { filters: Filters::default(), now: Millis::START } }

    /// Create filters that know the machine at rest.
    fn settled() -> Self {
        let mut bench = Self::new();
        let inputs = bench.hold(4_000, &REST);
        let expected = Inputs {
            container: true,
            is_full_sure: true,
            is_low_sure: true,
            pb12: true,
            tank: true,
            ..Inputs::default()
        };
        assert_eq!(inputs, expected, "at rest");
        bench
    }

    /// Advance by 1 ms.
    fn step(&mut self, levels: &Levels) -> Inputs {
        self.now = self.now.after(1);
        self.filters.sample(self.now, levels)
    }
}

/// Whether `delay` is between `least` and `most` ms.
fn is_within(delay: Option<u32>, least: u32, most: u32) -> bool {
    delay.is_some_and(|millis| (least..=most).contains(&millis))
}

#[test]
fn the_machine_is_open_until_the_opposite_is_certain() {
    let mut bench = Bench::new();
    let closed = bench.delay(&REST, Inputs::is_closed);
    assert!(is_within(closed, 50, 53), "26 samples: {closed:?}");
}

#[test]
fn a_missing_part_is_seen_within_12_ms() {
    for open in [Levels { pc6: true, ..REST }, Levels { pc7: true, ..REST }] {
        let mut bench = Bench::settled();
        let missing = bench.delay(&open, |inputs| !inputs.is_closed());
        assert!(is_within(missing, 11, 12), "{open:?}: {missing:?}");
    }
}

#[test]
fn half_waves_mean_that_the_part_is_missing() {
    let mut bench = Bench::settled();
    let mut missing = 0_i32;
    for time in 0_i32..1_000_i32 {
        let pc6 = time.strict_rem(20_i32) < 10_i32;
        missing = missing.strict_add((!bench.step(&Levels { pc6, ..REST }).tank).into());
    }
    assert!(missing > 970_i32, "missing in {missing} of 1000 ms");
}

#[test]
fn a_spike_does_not_open_the_machine() {
    let mut bench = Bench::settled();
    for _ in 0_i32..100_i32 {
        assert!(bench.hold(4, &Levels { pc6: true, ..REST }).tank, "a spike of 4 ms");
        assert!(bench.hold(40, &REST).tank, "after it");
    }
}

#[test]
fn home_is_seen_at_once_and_away_after_4_ms() {
    let mut bench = Bench::settled();
    let home = Levels { pb2: false, ..REST };
    assert_eq!(bench.delay(&home, |inputs| inputs.home), Some(1), "one low sample is home");
    assert_eq!(bench.delay(&REST, |inputs| !inputs.home), Some(4), "four high ones are away");
}

#[test]
fn pressure_needs_four_samples_of_15_ms() {
    let mut bench = Bench::settled();
    let pressed = Levels { pb1: true, ..REST };
    let rise = bench.delay(&pressed, |inputs| inputs.pressed);
    assert!(is_within(rise, 46, 60), "high is pressed after {rise:?} ms");
    let fall = bench.delay(&REST, |inputs| !inputs.pressed);
    assert!(is_within(fall, 1, 15), "one low sample ends it after {fall:?} ms");
}

#[test]
fn a_key_acts_when_it_is_released() {
    let mut bench = Bench::settled();
    let held = Levels { pf1: false, ..REST };
    let down = bench.delay(&held, |inputs| inputs.key);
    assert!(is_within(down, 151, 200), "pressed after {down:?} ms");
    assert_eq!(bench.delay(&held, |inputs| inputs.is_clicked), None, "not while it is held");
    let click = bench.delay(&REST, |inputs| inputs.is_clicked);
    assert!(is_within(click, 151, 200), "released after {click:?} ms");
    assert_eq!(bench.delay(&REST, |inputs| !inputs.is_clicked), Some(50), "for one sample");
    bench.hold(140, &held);
    assert_eq!(bench.delay(&REST, |inputs| inputs.is_clicked), None, "three samples are too short");
}

#[test]
fn the_water_level_is_slow() {
    let mut bench = Bench::settled();
    let low = Levels { pb12: false, pb13: true, ..REST };
    let fallen = bench.delay(&low, |inputs| inputs.is_water_low);
    assert!(is_within(fallen, 751, 800), "low after {fallen:?} ms");
    assert!(!bench.hold(900, &low).pb12, "the tank is full after 32 samples");
    let risen = bench.delay(&REST, |inputs| !inputs.is_water_low);
    assert!(is_within(risen, 1_551, 1_600), "no longer low after {risen:?} ms");
    // A high sample also fills the 16 before it.
    for _ in 0_i32..4_i32 {
        bench.hold(50, &low);
        bench.hold(700, &REST);
    }
    assert!(bench.hold(50, &low).is_water_low, "waves on the water");
}

#[test]
fn a_level_is_sure_only_while_it_is_steady_with_the_tank() {
    let mut bench = Bench::settled();
    let low = Levels { pb13: true, ..REST };
    assert!(!bench.hold(60, &low).is_low_sure, "it changes");
    assert!(bench.hold(700, &low).is_full_sure, "the other one does not");
    let sure = bench.delay(&low, |inputs| inputs.is_low_sure);
    assert!(is_within(sure, 700, 800), "16 samples after the change: {sure:?}");
    let open = Levels { pc6: true, ..low };
    let missing = bench.hold(70, &open);
    assert!(!missing.is_low_sure && missing.is_water_low, "nothing is certain without the tank");
}

#[test]
fn an_accessory_needs_four_equal_samples() {
    let mut bench = Bench::settled();
    let spout = Levels { codes: Some(SPOUT), ..REST };
    let seen = bench.delay(&spout, |inputs| inputs.accessory == Accessory::Spout);
    assert!(is_within(seen, 31, 40), "seen after {seen:?} ms");
    let gone = bench.delay(&REST, |inputs| inputs.accessory == Accessory::None);
    assert!(is_within(gone, 1, 10), "gone after {gone:?} ms");
}

#[test]
fn a_loose_line_makes_the_accessory_unknown() {
    let mut bench = Bench::settled();
    let spout = Levels { codes: Some(SPOUT), ..REST };
    assert_eq!(bench.hold(100, &spout).accessory, Accessory::Spout, "plugged in");
    let loose = Levels { codes: Some([false, false, false, true]), ..REST };
    assert_eq!(bench.hold(10, &loose).accessory, Accessory::Unknown, "a glitch");
    assert_eq!(bench.hold(40, &spout).accessory, Accessory::Spout, "steady again");
}

#[test]
fn each_code_has_its_accessory() {
    for (code, expected) in [
        ([false, false, true, true], Accessory::Spout),
        ([false, true, false, false], Accessory::HotMilk),
        ([false, true, false, true], Accessory::ColdMilk),
        ([false, false, false, false], Accessory::HotMilkCleaning),
        ([false, false, false, true], Accessory::ColdMilkCleaning),
        ([false, true, true, false], Accessory::Unknown),
        ([false, true, true, true], Accessory::Unknown),
        ([false, false, true, false], Accessory::Unknown),
        ([true, false, true, true], Accessory::None),
        ([true, false, false, false], Accessory::None),
    ] {
        assert_eq!(accessory(code.map(Some)), expected, "{code:?}");
    }
    assert_eq!(accessory([None, Some(false), Some(true), Some(true)]), Accessory::None, "the first line decides");
}

#[test]
fn an_accessory_stays_without_the_auxiliary_supply() {
    let mut bench = Bench::settled();
    let spout = Levels { codes: Some(SPOUT), ..REST };
    assert_eq!(bench.hold(100, &spout).accessory, Accessory::Spout, "fitted");
    assert_eq!(bench.hold(60_000, &Levels { codes: None, ..REST }).accessory, Accessory::Spout, "nobody can see it");
    assert_eq!(bench.hold(100, &REST).accessory, Accessory::None, "taken away");
}
