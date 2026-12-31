use super::{Brew, Drive, Seen};
use crate::{
    job::Clearance,
    test_support::{Unit, stroke},
};
use alloc::vec::Vec;
use ecam_model::{
    demand::{Direction, Job, Order, Stroke},
    fault::Fault,
    observation::Inputs,
    report::Progress,
    settings::Coasts,
    time::Millis,
};

/// Brew unit with its mechanics, 100 edges per second.
struct Bench {
    /// Tested unit.
    brew:      Brew,
    /// Clearance.
    clearance: Clearance,
    /// Drives and the time of each change.
    history:   Vec<(u32, Drive)>,
    /// Inputs.
    inputs:    Inputs,
    /// Last job.
    job:       Job,
    /// Time.
    now:       Millis,
    /// Stroke of the current job.
    stroke:    Option<Stroke>,
    /// Mechanics.
    unit:      Unit,
}

impl Bench {
    /// Run until the present job ends.
    fn finish(&mut self) -> Progress {
        for _ in 0_i32..3_000_i32 {
            self.step();
            if self.brew.progress() != Progress::Running(self.job) {
                break;
            }
        }
        self.brew.progress()
    }

    /// Get the times between the changes of the drive in milliseconds.
    fn lengths(&self) -> Vec<u32> {
        self.history.array_windows().map(|&[(before, _), (after, _)]| after.strict_sub(before)).collect()
    }

    /// Create a unit at `position` with pressure from `resists`.
    fn new(position: u16, resists: u16, empty_stroke: Option<u16>) -> Self {
        Self {
            brew:      Brew::new(empty_stroke.and_then(stroke), Coasts::default()),
            clearance: Clearance::Free,
            history:   Vec::new(),
            inputs:    Inputs { container: true, home: position == 0, tank: true, ..Inputs::default() },
            job:       Job::default(),
            stroke:    None,
            now:       Millis::START,
            unit:      Unit::new(position, resists),
        }
    }

    /// Demand `stroke` as a new job and run until it ends.
    fn order(&mut self, stroke: Stroke) -> Progress {
        self.start(stroke);
        self.finish()
    }

    /// Get the times with the motor on in milliseconds.
    fn pushes(&self) -> Vec<u32> {
        let pairs = self.history.array_windows();
        pairs.filter(|&&[(_, drive), _]| drive.is_on()).map(|&[(on, _), (off, _)]| off.strict_sub(on)).collect()
    }

    /// Run for `steps` steps.
    fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.step();
        }
    }

    /// Demand `stroke` as a new job.
    const fn start(&mut self, stroke: Stroke) {
        self.job = self.job.next();
        self.stroke = Some(stroke);
    }

    /// Advance by 10 ms.
    fn step(&mut self) {
        self.now = self.now.after(10);
        let order = self.stroke.map(|task| Order { job: self.job, task });
        let seen = Seen { clearance: self.clearance, encoder: self.unit.encoder, inputs: &self.inputs };
        let drive = self.brew.step(self.now, order, seen);
        if self.history.last().map_or(Drive::Rest, |&(_, last)| last) != drive {
            self.history.push((self.now.since(Millis::START), drive));
        }
        self.unit.step(drive);
        self.inputs.home = self.unit.home();
        self.inputs.pressed = self.unit.pressed();
    }
}

/// Check the order and the times of relays and motor.
fn assert_sequence(history: &[(u32, Drive)]) {
    let mut last = (0_u32, Drive::Rest);
    for &(at, drive) in history {
        let (since, before) = last;
        let elapsed = at.strict_sub(since);
        let shortest = match (before, drive) {
            (Drive::Rest, Drive::Relay(_)) => Some(50),
            (Drive::Relay(relay), Drive::Motor(motor)) if relay == motor => Some(50),
            (Drive::Motor(motor), Drive::Relay(relay)) if relay == motor => Some(0),
            (Drive::Relay(_), Drive::Rest) => Some(500),
            _ => None,
        };
        assert!(shortest.is_some_and(|time| elapsed >= time), "{before:?} to {drive:?} after {elapsed} ms");
        last = (at, drive);
    }
}

#[test]
fn the_unit_goes_home_and_presses() {
    let mut bench = Bench::new(200, 440, Some(484));
    assert_eq!(bench.brew.position(), None, "unknown after the start");
    assert_eq!(bench.order(Stroke::Home), Progress::Done(bench.job), "home");
    assert_eq!(bench.brew.position(), Some(0), "known");
    assert_eq!(bench.order(Stroke::Press), Progress::Done(bench.job), "pressed");
    assert_eq!(bench.brew.position(), Some(bench.unit.position), "the encoder was followed");
    let thickness = bench.brew.thickness(&bench.inputs);
    assert!(thickness.is_some_and(|edges| (30..=44).contains(&edges)), "thickness {thickness:?}");
    assert_eq!(bench.order(Stroke::Home), Progress::Done(bench.job), "home again");
    assert_eq!(bench.brew.thickness(&bench.inputs), None, "nothing pressed");
    assert_sequence(&bench.history);
}

#[test]
fn relays_and_motor_keep_their_order() {
    let mut bench = Bench::new(100, 440, None);
    bench.order(Stroke::Home);
    let lengths = bench.lengths();
    assert_eq!(lengths.first_chunk(), Some(&[50, 1_000]), "relay, motor");
    assert!(lengths.get(2).is_some_and(|brake| (500..=520).contains(brake)), "relay: {lengths:?}");
}

#[test]
fn a_change_of_direction_takes_its_time() {
    let mut bench = Bench::new(0, 440, None);
    bench.start(Stroke::Press);
    bench.run(200);
    assert_eq!(bench.order(Stroke::Home), Progress::Done(bench.job), "turned around");
    assert_sequence(&bench.history);
    assert_eq!(bench.history.len(), 8, "two movements: {:?}", bench.history);
}

#[test]
fn an_unknown_position_is_homed_first() {
    let mut bench = Bench::new(300, 440, Some(440));
    assert_eq!(bench.order(Stroke::Press), Progress::Done(bench.job), "pressed");
    assert!(bench.history.contains(&(100, Drive::Motor(Direction::Down))), "home first: {:?}", bench.history);
    assert_sequence(&bench.history);
}

#[test]
fn the_unit_parks_from_both_sides() {
    for stroke in [Stroke::Home, Stroke::Press] {
        let mut bench = Bench::new(50, 440, None);
        bench.order(stroke);
        bench.history.clear();
        assert_eq!(bench.order(Stroke::Park), Progress::Done(bench.job), "parked after {stroke:?}");
        let has_risen = bench.history.iter().any(|&(_, drive)| drive == Drive::Motor(Direction::Up));
        assert_eq!(has_risen, stroke == Stroke::Home, "from below it turns at the top: {:?}", bench.history);
        assert!(bench.unit.position.abs_diff(143) <= 21, "parked at {}", bench.unit.position);
        assert_sequence(&bench.history);
    }
}

#[test]
fn a_blocked_motor_is_turned_off() {
    let mut bench = Bench::new(0, 440, None);
    bench.unit.is_blocked = true;
    assert_eq!(bench.order(Stroke::Press), Progress::Failed(bench.job, Fault::BrewStall), "blocked from the start");
    assert_eq!(bench.pushes(), [1_000; 4], "1 s with the motor on, and three more tries");
    assert_sequence(&bench.history);
    let mut moving = Bench::new(0, 440, None);
    moving.start(Stroke::Press);
    moving.run(200);
    moving.unit.is_blocked = true;
    moving.run(800);
    assert_eq!(moving.brew.progress(), Progress::Failed(moving.job, Fault::BrewStall), "blocked on the way");
    let pushes = moving.pushes();
    assert!(pushes.first().is_some_and(|first| (2_400..=2_500).contains(first)), "0.5 s after the edge: {pushes:?}");
    assert_eq!(pushes.get(1..), Some([1_000; 3].as_slice()), "three more tries");
    moving.run(200);
    assert_eq!(moving.history.last().map(|&(_, drive)| drive), Some(Drive::Rest), "off");
}

#[test]
fn a_unit_that_hangs_for_a_moment_goes_on() {
    for (stroke, start) in [(Stroke::Press, 0), (Stroke::Measure, 0), (Stroke::Move(300), 0), (Stroke::Home, 440)] {
        for time in [60, 100, 300] {
            let mut bench = Bench::new(start, 440, Some(470));
            bench.order(Stroke::Measure);
            bench.order(if start == 0 { Stroke::Home } else { Stroke::Press });
            let learned = bench.brew.coasts();
            bench.history.clear();
            bench.start(stroke);
            bench.run(200);
            bench.unit.is_blocked = true;
            bench.run(time);
            bench.unit.is_blocked = false;
            assert_eq!(bench.finish(), Progress::Done(bench.job), "{stroke:?} after {time} steps");
            assert_eq!(bench.brew.position(), Some(bench.unit.position), "the encoder was followed");
            assert_eq!(bench.brew.coasts(), learned, "a stalled movement teaches no coast");
            assert_sequence(&bench.history);
        }
    }
}

#[test]
fn a_stalled_measurement_teaches_no_stroke() {
    let mut bench = Bench::new(0, 440, None);
    bench.start(Stroke::Measure);
    bench.run(300);
    bench.unit.is_blocked = true;
    bench.run(60);
    // The pressure comes while the motor is already off.
    bench.unit.position = 440;
    assert_eq!(bench.finish(), Progress::Done(bench.job), "pressed");
    assert_eq!(bench.brew.strokes(), None, "nothing learned");
}

#[test]
fn both_switches_together_are_a_fault() {
    let mut bench = Bench::new(0, 440, None);
    bench.unit.resists = 0;
    bench.inputs.pressed = true;
    for stroke in [Stroke::Home, Stroke::Press, Stroke::Park] {
        assert_eq!(bench.order(stroke), Progress::Failed(bench.job, Fault::BrewSwitches), "{stroke:?}");
    }
    assert!(bench.history.is_empty(), "never moved");
    let mut moving = Bench::new(200, 440, None);
    moving.start(Stroke::Home);
    moving.run(50);
    moving.inputs.home = true;
    moving.inputs.pressed = true;
    moving.run(1);
    assert_eq!(moving.brew.progress(), Progress::Failed(moving.job, Fault::BrewSwitches), "on the way");
}

#[test]
fn pressure_far_too_early_is_a_fault() {
    let mut bench = Bench::new(0, 300, Some(470));
    assert_eq!(bench.order(Stroke::Press), Progress::Failed(bench.job, Fault::BrewBlocked), "not far enough");
    assert_eq!(bench.order(Stroke::Press), Progress::Failed(bench.job, Fault::BrewBlocked), "still not");
    assert_eq!(bench.order(Stroke::Home), Progress::Done(bench.job), "the way back is free");
}

#[test]
fn a_missing_unit_is_a_fault() {
    let mut bench = Bench::new(0, 2_000, Some(440));
    assert_eq!(bench.order(Stroke::Press), Progress::Failed(bench.job, Fault::BrewMissing), "no pressure");
    assert!((455..=470).contains(&bench.unit.position), "stopped at {}", bench.unit.position);
    let mut unknown = Bench::new(0, 2_000, None);
    assert_eq!(unknown.order(Stroke::Press), Progress::Failed(unknown.job, Fault::BrewMissing), "no pressure");
    assert!(unknown.unit.position > 850, "only the time ends it: {}", unknown.unit.position);
    // The coffee grinds the pistons past the learned stroke.
    let mut late = Bench::new(0, 470, Some(440));
    late.start(Stroke::Press);
    late.run(400);
    late.unit.position = 470;
    late.unit.encoder = late.unit.encoder.wrapping_add(70);
    late.run(1);
    late.inputs.pressed = true;
    late.run(1);
    assert!(matches!(late.brew.progress(), Progress::Failed(_, _)), "beyond the stroke");
}

#[test]
fn the_way_home_is_limited() {
    let mut bench = Bench::new(2_000, 3_000, None);
    assert_eq!(bench.order(Stroke::Home), Progress::Failed(bench.job, Fault::BrewTimeout), "never home");
    assert_eq!(bench.lengths().get(1), Some(&8_950), "9 s with the relay");
}

#[test]
fn an_open_machine_stops_the_unit_for_good() {
    let mut bench = Bench::new(0, 440, None);
    bench.start(Stroke::Press);
    bench.run(200);
    bench.clearance = Clearance::Refused;
    bench.step();
    assert_eq!(bench.history.last().map(|&(_, drive)| drive), Some(Drive::Relay(Direction::Up)), "motor off at once");
    bench.run(100);
    bench.clearance = Clearance::Free;
    let changes = bench.history.len();
    bench.run(500);
    assert_eq!(bench.history.len(), changes, "nothing moves by itself");
    assert_eq!(bench.brew.progress(), Progress::Idle, "stopped");
    assert_eq!(bench.order(Stroke::Home), Progress::Done(bench.job), "a new job runs");
    assert_sequence(&bench.history);
}

#[test]
fn without_a_demand_the_unit_stops() {
    let mut bench = Bench::new(0, 440, None);
    bench.start(Stroke::Press);
    bench.run(200);
    bench.stroke = None;
    bench.run(200);
    assert_eq!(bench.history.last().map(|&(_, drive)| drive), Some(Drive::Rest), "off");
    assert!(!bench.brew.is_busy(), "at rest");
}

#[test]
fn a_reached_switch_needs_no_movement() {
    let mut bench = Bench::new(0, 440, None);
    assert_eq!(bench.order(Stroke::Home), Progress::Done(bench.job), "already home");
    assert_eq!(bench.order(Stroke::Press), Progress::Done(bench.job), "pressed");
    let changes = bench.history.len();
    assert_eq!(bench.order(Stroke::Press), Progress::Done(bench.job), "still pressed");
    assert_eq!(bench.history.len(), changes, "no movement");
}

#[test]
fn only_a_measured_press_teaches_the_stroke() {
    let mut bench = Bench::new(0, 440, None);
    bench.order(Stroke::Press);
    assert_eq!(bench.brew.strokes(), None, "it may be coffee");
    assert_eq!(bench.order(Stroke::Measure), Progress::Done(bench.job), "already pressed");
    let first = bench.brew.strokes().map_or(0, |strokes| strokes.top);
    assert_eq!(first, bench.unit.position, "the position at rest");
    bench.order(Stroke::Home);
    bench.unit.resists = 430;
    bench.order(Stroke::Measure);
    assert_eq!(bench.brew.strokes().map(|strokes| strokes.top), Some(first), "it does not shrink");
    bench.order(Stroke::Home);
    bench.unit.resists = 444;
    bench.order(Stroke::Measure);
    assert!(bench.brew.strokes().is_some_and(|strokes| strokes.top > first), "it grows");
    bench.brew.set_strokes(None);
    assert_eq!(bench.brew.strokes(), None, "forgotten");
}

#[test]
fn the_coasts_follow_half_of_the_error() {
    let mut bench = Bench::new(0, 470, Some(484));
    // The unit coasts for 12 edges.
    for (from, to, least, most) in [(0, 300, 13, 15), (470, 200, 13, 15)] {
        bench.order(Stroke::Move(from));
        bench.order(Stroke::Move(to));
        let Coasts { down, missing: _, park: _, up } = bench.brew.coasts();
        let coast = if to > from { up } else { down };
        assert!((least..=most).contains(&coast), "{from} to {to}: {coast}");
    }
    bench.order(Stroke::Press);
    bench.order(Stroke::Park);
    let Coasts { down: _, missing, park, up: _ } = bench.brew.coasts();
    assert!((12..=14).contains(&park), "to the removal: {park}");
    assert_eq!(missing, 17, "another case");
    let coasts = Coasts { down: 30, missing: 31, park: 32, up: 33 };
    assert_eq!(Brew::new(stroke(480), coasts).coasts(), coasts, "from the EEPROM");
    assert_eq!(Brew::new(None, coasts).coasts(), Coasts::default(), "not without a stroke");
}

#[test]
fn the_unit_moves_to_any_position() {
    let mut bench = Bench::new(50, 470, Some(484));
    for position in [100, 400, 200, 0] {
        assert_eq!(bench.order(Stroke::Move(position)), Progress::Done(bench.job), "to {position}");
        assert!(bench.unit.position.abs_diff(position) <= 21, "{position}: {}", bench.unit.position);
    }
    assert_eq!(bench.order(Stroke::Move(u16::MAX)), Progress::Done(bench.job), "the upper switch ends it");
    assert!(bench.inputs.pressed, "at the top");
    assert_sequence(&bench.history);
}
