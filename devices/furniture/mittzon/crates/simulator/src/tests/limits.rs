use controller::PROFILE;
use deskshift_control::{
    guard::{Evidence, Guard, Purpose},
    obstacle::{
        Detector,
        course::Course,
        start::{End, Kind, Lessons},
    },
    sensors::Reading,
    stage::Output,
};
use deskshift_model::{
    command::Direction,
    fault::Fault,
    legs::{Leg, Legs},
    settings::Sensitivity,
    time::{Moment, Span},
    units::{Duty, Level, Steps},
};

/// Voltage of the obstacle sensors without an obstacle.
const FREE: u16 = 2_000;

/// Moving desk at 5000 steps.
fn moving(at: Moment, reading: Reading) -> Evidence {
    let output = Output::Drive(Direction::Up, Legs::both(Duty::new(500)));
    Evidence { at, complaint: None, output, purpose: Purpose::Travel, reading }
}

/// Reading of a desk at these positions.
fn at_steps(one: i32, two: i32) -> Reading {
    let positions = Legs { one: Steps::new(one), two: Steps::new(two) };
    Reading { is_ready: true, positions, travelled: positions, ..Reading::default() }
}

/// Get the fault of a moving desk with this `reading`.
fn judge(reading: Reading) -> Option<Fault> {
    let mut guard = Guard::default();
    let _permit = guard.check(&PROFILE, &moving(Moment::new(1_000), reading));
    guard.fault()
}

/// Get the time in ms at which readings show an obstacle, at most 9 s.
fn detect<P, C>(direction: Direction, is_steady: bool, pressure: P, current: C) -> Option<u32>
where
    P: Fn(u32) -> u16,
    C: Fn(u32) -> u16,
{
    let mut detector = Detector::new(Moment::START, direction);
    (1_u32..9_000).find(|&millis| {
        let reading = Reading {
            currents: Legs { one: Level::new(current(millis)), two: Level::new(500) },
            pressures: Legs { one: Level::new(pressure(millis)), two: Level::new(FREE) },
            ..Reading::default()
        };
        let now = Moment::START.after(Span::from_millis(millis));
        detector.take(now, &reading, is_steady, &Course::default(), &PROFILE.obstacle, Sensitivity::High)
    })
}

/// Get a value that rises from 6.5 s on by `step` in each value of a current.
fn ramp(millis: u32, from: u16, step: u16) -> u16 {
    let count: u16 = millis.saturating_sub(6_500).strict_div(132).strict_cast();
    from.strict_add(count.strict_mul(step)).min(4_095)
}

#[test]
fn the_guard_knows_its_limits() {
    let level = |one, two| Legs { one: Level::new(one), two: Level::new(two) };
    let base = at_steps(5_000, 5_000);
    for (currents, fault) in [
        (level(3_440, 0), None),
        (level(3_441, 0), Some(Fault::Overcurrent(Leg::One))),
        (level(3_096, 3_096), None),
        (level(3_096, 3_097), Some(Fault::CombinedCurrent)),
    ] {
        assert_eq!(judge(Reading { currents, ..base }), fault, "{currents:?}");
    }
    for (apart, fault) in [(312_i32, None), (313_i32, Some(Fault::Crooked))] {
        assert_eq!(judge(at_steps(5_000, 5_000_i32.strict_add(apart))), fault, "{apart} steps apart");
    }
    for (count, fault) in [(2, None), (3, Some(Fault::Position(Leg::Two)))] {
        assert_eq!(judge(Reading { skips: Legs { one: 0, two: count }, ..base }), fault, "{count} jumps");
    }
    for (frames, fault) in [(54, None), (55, Some(Fault::Sensor(Leg::One)))] {
        assert_eq!(judge(Reading { blind: Legs { one: frames, two: 0 }, ..base }), fault, "{frames} frames");
    }
}

#[test]
fn a_motor_that_is_off_has_no_current() {
    let currents = Legs { one: Level::new(4_000), two: Level::new(0) };
    let output = Output::Drive(Direction::Up, Legs { one: Duty::OFF, two: Duty::new(500) });
    let mut guard = Guard::default();
    let reading = Reading { currents, ..at_steps(5_000, 5_000) };
    let _permit = guard.check(&PROFILE, &Evidence { output, ..moving(Moment::new(1_000), reading) });
    assert_eq!(guard.fault(), None, "the filter still shows it");
}

#[test]
fn a_permit_ends_behind_the_travel() {
    let at = Moment::new(1_000);
    let mut guard = Guard::default();
    let mut permits = |place| {
        let permit = guard.check(&PROFILE, &Evidence { at, reading: at_steps(place, place), ..Evidence::default() });
        [Direction::Down, Direction::Up].map(|direction| permit.allows(at, direction))
    };
    assert_eq!(permits(10_152_i32), [true, true], "just within the upper end");
    assert_eq!(permits(10_153_i32), [true, false], "behind it");
    assert_eq!(permits(50_i32), [true, true], "just within the lower end");
    assert_eq!(permits(49_i32), [false, true], "behind it");
}

#[test]
fn a_leg_that_stops_is_noticed_early() {
    let mut guard = Guard::default();
    let stop = 400_i32;
    let time = (1_i32..700_i32).find(|&millis| {
        let way = |time: i32| 5_000_i32.strict_add(time.strict_div(2));
        let now = Moment::START.after(Span::from_millis(millis.strict_cast()));
        let _permit = guard.check(&PROFILE, &moving(now, at_steps(way(millis.min(stop)), way(millis))));
        guard.fault().is_some()
    });
    assert_eq!(guard.fault(), Some(Fault::Stall(Leg::One)), "it stands");
    assert!(time.is_some_and(|millis| (490_i32..530_i32).contains(&millis)), "0.1 s later: {time:?}");
}

#[test]
fn each_rule_of_the_obstacle_sensors_counts() {
    let calm = |_: u32| 500;
    for (direction, is_up) in [(Direction::Down, false), (Direction::Up, true)] {
        let push = |by: u16| if is_up { FREE.strict_add(by) } else { FREE.strict_sub(by) };
        let step = |by: u16| detect(direction, true, |millis| if millis < 3_000 { FREE } else { push(by) }, calm);
        assert!(step(265).is_some_and(|millis| millis < 3_015), "{direction:?}: far from the mean");
        let near = if is_up { 185 } else { 145 };
        assert!(step(near).is_some_and(|millis| (3_025..3_050).contains(&millis)), "{direction:?}: four values");
        assert_eq!(step(near.strict_sub(10)), None, "{direction:?}: too little");
        // A range that is wide on the other side leaves only its end.
        let far = if is_up { 325 } else { 285 };
        let peak = |millis: u32| millis.strict_rem(600) < 10;
        let noisy = |millis: u32| match millis {
            3_000.. => push(far),
            _ if peak(millis) => {
                if is_up {
                    1_600
                } else {
                    2_400
                }
            },
            _ => FREE,
        };
        assert!(detect(direction, true, noisy, calm).is_some_and(|millis| millis < 3_015), "{direction:?}: far off");
    }
}

#[test]
fn a_change_of_the_speed_widens_the_limits() {
    let step = |millis: u32| if millis < 3_000 { FREE } else { 1_700 };
    assert!(detect(Direction::Down, true, step, |_| 500).is_some(), "at a steady speed");
    assert_eq!(detect(Direction::Down, false, step, |_| 500), None, "not while it changes");
}

#[test]
fn nothing_counts_at_the_start() {
    let pressure = |millis: u32| if millis < 400 { FREE } else { 1_000 };
    assert_eq!(detect(Direction::Down, true, pressure, |_| 500), None, "sensors");
    let current = |millis: u32| if millis < 900 { 500 } else { 1_500 };
    assert_eq!(detect(Direction::Down, true, |_| FREE, current), None, "currents");
}

#[test]
fn each_rule_of_the_currents_counts() {
    let calm = |_: u32| FREE;
    let rise = |direction, from, step| detect(direction, true, calm, |millis| ramp(millis, from, step));
    let jump = |start: u32, by: u16| {
        detect(Direction::Down, true, calm, |millis| if millis < start { 500 } else { 500_u16.strict_add(by) })
    };
    assert!(jump(6_500, 200).is_some_and(|millis| millis < 6_800), "a jump");
    assert_eq!(jump(3_000, 150), None, "the limits are wider in the first 5 s");
    assert!(jump(3_000, 500).is_some_and(|millis| millis < 3_300), "but there are some");
    assert!(rise(Direction::Up, 500, 80).is_some_and(|millis| millis < 7_100), "two rises");
    assert_eq!(rise(Direction::Up, 1_000, 80), None, "a high current rises more");
    assert!(rise(Direction::Down, 500, 30).is_some_and(|millis| millis < 7_500), "slowly downwards");
    assert_eq!(rise(Direction::Up, 500, 30), None, "not upwards");
}

#[test]
fn another_load_at_rest_needs_new_lessons() {
    let limits = &PROFILE.obstacle;
    let kind = Kind { cruise: PROFILE.pacing.cruise, is_pushed: false };
    // The sensors change by `push` 0.2 s after the start.
    let run = |lessons: &mut Lessons, rest: u16, push: u16| {
        let mut detector = Detector::new(Moment::START, Direction::Down);
        detector.compare(limits, lessons, Legs::both(Level::new(rest)), kind);
        let hit = (1_u32..1_300).find(|&millis| {
            let level = if millis < 200 { rest } else { rest.strict_sub(push) };
            let reading = Reading { pressures: Legs::both(Level::new(level)), ..Reading::default() };
            detector.take(
                Moment::START.after(Span::from_millis(millis)),
                &reading,
                true,
                &Course::default(),
                limits,
                Sensitivity::High,
            )
        });
        detector.teach(limits, lessons, if hit.is_some() { End::Blocked } else { End::Free });
        hit
    };
    let mut lessons = Lessons::default();
    for _ in 0_u8..3 {
        assert_eq!(run(&mut lessons, 2_600, 100), None, "it learns");
    }
    assert_eq!(run(&mut lessons, 2_650, 300), None, "a little more load");
    for _ in 0_u8..3 {
        assert_eq!(run(&mut lessons, 2_000, 100), None, "it learns another load");
    }
    assert!(run(&mut lessons.clone(), 2_600, 1_000).is_some(), "it still knows the first one");
    assert_eq!(run(&mut lessons.clone(), 3_300, 900), None, "a new load is not judged");
    assert!(run(&mut lessons, 2_600, 1_000).is_some_and(|millis| millis < 215), "an obstacle");
    assert_eq!(run(&mut lessons, 2_600, 1_000), None, "which clears the lessons of this load");
    assert!(run(&mut lessons, 2_000, 1_000).is_some(), "but not of the other one");
}
