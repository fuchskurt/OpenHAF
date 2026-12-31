use super::Tank;
use crate::rhythm::Rhythm;
use ecam_model::{
    demand::Pattern,
    observation::{Accessory, Inputs},
    report,
    settings::Contents,
    time::Millis,
    units::Millilitres,
};

/// Tank between both levels.
const HALF: Inputs = Inputs { is_full_sure: true, is_low_sure: true, pb12: true, tank: true, ..NOTHING };
/// Full tank.
const FULL: Inputs = Inputs { pb12: false, ..HALF };
/// Tank with a low level.
const LOW: Inputs = Inputs { is_water_low: true, ..HALF };
/// Machine without a tank.
const NOTHING: Inputs = Inputs {
    accessory:    Accessory::None,
    codes:        [true; 4],
    container:    true,
    home:         false,
    is_clicked:   false,
    is_full_sure: false,
    is_low_sure:  false,
    is_water_low: false,
    key:          false,
    pb12:         true,
    pressed:      false,
    tank:         false,
};

/// Tank with a pump.
struct Bench {
    /// Pulses of the flow meter.
    count: u32,
    /// Time.
    now:   Millis,
    /// Tested tank.
    tank:  Tank,
}

impl Bench {
    /// Get what is left in millilitres.
    fn left(&self) -> u16 { self.tank.report().left.get() }

    /// Create an estimate that has seen a full tank.
    fn new() -> Self {
        let mut bench = Self { count: 0, now: Millis::new(10_000), tank: Tank::new(Contents::default()) };
        assert_eq!(bench.left(), 0, "unknown after the start");
        bench.rest(100, &FULL);
        assert_eq!(bench.left(), 710, "the default content");
        bench
    }

    /// Pump `pulses` with `inputs`, and get whether the reserve of 160 ml is
    /// used up.
    fn pump(&mut self, pulses: u32, inputs: &Inputs) -> bool {
        let rhythm = Rhythm::new(Pattern::Full, None);
        self.tank.start(self.now, inputs, self.count);
        let mut is_empty = false;
        for _ in 0..pulses {
            self.now = self.now.after(100);
            self.count = self.count.wrapping_add(1);
            is_empty = self.tank.pump(self.now, inputs, self.count, rhythm, Millilitres::new(160));
        }
        self.tank.end(self.now, rhythm);
        is_empty
    }

    /// Rest for `millis` with `inputs`.
    fn rest(&mut self, millis: u32, inputs: &Inputs) {
        for _ in 0..millis.strict_div(10) {
            self.now = self.now.after(10);
            self.tank.rest(self.now, inputs, self.count);
        }
    }
}

#[test]
fn the_water_is_counted_from_the_full_level() {
    let mut bench = Bench::new();
    bench.pump(170, &FULL);
    assert_eq!(bench.left(), 710, "still full");
    bench.pump(170, &HALF);
    assert_eq!(bench.left(), 631, "80 ml without the first pulse");
    bench.count = bench.count.strict_add(17);
    bench.rest(3_100, &HALF);
    assert_eq!(bench.left(), 623, "the pulses after the pump count for 3 s");
    bench.pump(170, &HALF);
    assert_eq!(bench.left(), 543, "80 ml more");
    bench.rest(100, &FULL);
    assert_eq!(bench.left(), 710, "refilled");
}

#[test]
fn the_low_level_teaches_the_content() {
    let mut bench = Bench::new();
    // 640 ml, and then the reserve of 160 ml.
    bench.pump(1_360, &HALF);
    assert!(!bench.pump(17, &LOW), "the reserve is left");
    let expected = report::Tank { capacity: Millilitres::new(754), left: Millilitres::ZERO };
    assert_eq!(bench.tank.report(), expected, "the mean of 710 and 799 ml");
    assert_eq!(bench.tank.contents(), Contents { count: 2, sum: 1_509 }, "for the EEPROM");
    assert!(!bench.pump(321, &LOW), "158 ml");
    assert!(bench.pump(8, &LOW), "160 ml over all jobs");
    assert_eq!(bench.tank.contents(), Contents { count: 2, sum: 1_509 }, "learned once");
    assert!(!bench.pump(1, &HALF), "a refilled tank");
    assert!(!bench.pump(330, &LOW), "with a new reserve");
}

#[test]
fn a_missing_tank_is_empty_after_5_s() {
    let mut bench = Bench::new();
    bench.rest(4_900, &NOTHING);
    assert_eq!(bench.left(), 710, "it may come back");
    bench.rest(200, &NOTHING);
    assert_eq!(bench.left(), 0, "unknown");
    bench.rest(100, &HALF);
    assert_eq!(bench.left(), 0, "a level between both tells nothing");
}

#[test]
fn only_sure_levels_count() {
    let mut bench = Bench::new();
    bench.rest(100, &Inputs { is_low_sure: false, ..LOW });
    assert_eq!(bench.left(), 710, "waves");
    bench.rest(100, &LOW);
    assert_eq!(bench.left(), 0, "low");
}
