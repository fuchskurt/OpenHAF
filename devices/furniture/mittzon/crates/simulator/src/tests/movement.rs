use super::{level, mm};
use crate::{bench::Bench, leg::Leg};
use controller::PROFILE;
use deskshift_model::{
    command::{Command, Direction, Movement, Ticket},
    legs::Legs,
    observation::{Activity, Outcome, Refusal},
    settings::{Lock, Settings, Share},
    units::{Height, Steps},
};

#[test]
fn it_goes_to_a_height() {
    for (start, height) in [(300_i32, 1_100), (9_000_i32, 700), (3_000_i32, 810), (5_000_i32, 1_260), (5_000_i32, 620)]
    {
        let mut bench = level(start);
        bench.start(Movement::Go(mm(height)));
        let time = bench.finish(30_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{height} mm after {time} ms");
        bench.run(300);
        let reached = bench.desk.height().map_or(0, Height::get);
        assert!(reached.abs_diff(mm(height).get()) <= 10, "{height} mm: {reached} tenths");
        assert!(!bench.is_driven(), "at rest");
        assert!(bench.stored().is_some(), "the flash has the position");
    }
}

#[test]
fn it_keeps_the_speed_of_the_original() {
    let mut bench = level(300);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(2_000);
    let from = bench.legs.one.steps();
    bench.run(1_000);
    let speed = bench.legs.one.steps().strict_sub(from);
    assert!((560..640).contains(&speed), "{speed} steps per second");
}

#[test]
fn legs_with_different_loads_stay_level() {
    for direction in [Direction::Up, Direction::Down] {
        let mut bench = level(5_000);
        bench.legs.one.load(30);
        bench.legs.two.load(260);
        bench.start(Movement::Toward(direction));
        for _ in 0_u8..70 {
            bench.run(100);
            let apart = bench.legs.one.steps().abs_diff(bench.legs.two.steps());
            assert!(apart < 60, "{direction:?}: {apart} steps apart");
        }
        assert_eq!(bench.fault(), None, "{direction:?}");
    }
}

#[test]
fn a_crooked_desk_gets_level() {
    let mut bench =
        Bench::new(&PROFILE, Legs { one: 5_000, two: 5_200 }, Some(Legs { one: 5_000_i32, two: 5_200_i32 }));
    bench.run(200);
    bench.start(Movement::Go(mm(1_100)));
    bench.finish(30_000);
    bench.run(300);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "it arrives");
    assert!(bench.legs.one.steps().abs_diff(bench.legs.two.steps()) <= 15, "{:?}", bench.legs);
}

#[test]
fn without_a_renewal_it_stops() {
    let mut bench = level(3_000);
    bench.is_renewed = false;
    bench.start(Movement::Go(mm(1_200)));
    let time = bench.finish(5_000);
    assert_eq!(bench.outcome(), Some(Outcome::Expired), "the remote control is gone");
    assert!(time < 1_100, "{time} ms");
    let place = bench.legs.one.steps();
    bench.is_renewed = true;
    bench.run(2_000);
    assert!(bench.legs.one.steps().abs_diff(place) < 20, "a late renewal starts nothing");
}

#[test]
fn a_renewal_needs_the_right_ticket() {
    let mut bench = level(3_000);
    bench.is_renewed = false;
    bench.start(Movement::Go(mm(1_200)));
    for _ in 0_u8..12 {
        bench.run(100);
        bench.command(Command::Renew(Ticket::new(99)));
    }
    assert_eq!(bench.outcome(), Some(Outcome::Expired), "another movement");
}

#[test]
fn a_stop_stops() {
    let mut bench = level(3_000);
    bench.start(Movement::Go(mm(1_200)));
    bench.run(1_500);
    bench.command(Command::Stop);
    let time = bench.finish(2_000);
    assert_eq!(bench.outcome(), Some(Outcome::Stopped), "as asked");
    assert!(time <= 640, "{time} ms");
    bench.run(300);
    assert_eq!(bench.desk.status(None).activity, Activity::Resting, "at rest");
}

#[test]
fn a_new_height_ahead_needs_no_stop() {
    let mut bench = level(1_000);
    bench.start(Movement::Go(mm(900)));
    bench.run(1_500);
    bench.start(Movement::Go(mm(1_000)));
    for _ in 0_u8..20 {
        bench.run(50);
        assert!(bench.is_driven(), "it goes on");
    }
    bench.finish(30_000);
    bench.run(200);
    let reached = bench.desk.height().map_or(0, Height::get);
    assert!(reached.abs_diff(10_000) <= 10, "the new one: {reached}");
}

#[test]
fn a_turn_has_a_rest() {
    let mut bench = level(4_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_500);
    bench.start(Movement::Go(mm(700)));
    let mut rest = 0_u32;
    while bench.is_driven() {
        bench.step();
    }
    while !bench.is_driven() {
        bench.step();
        rest = rest.strict_add(1);
    }
    assert!((490..900).contains(&rest), "181 ms and more: {rest} frames");
    bench.finish(30_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "the other way");
    assert_eq!(bench.fault(), None, "without a fault");
}

#[test]
fn impossible_movements_are_refused() {
    let refusal = |bench: &mut Bench, movement| {
        bench.start(movement);
        bench.outcome()
    };
    let refused = |reason| Some(Outcome::Refused(reason));
    let mut bench = level(3_000);
    let here = bench.desk.height().unwrap_or_default();
    assert_eq!(refusal(&mut bench, Movement::Go(here)), refused(Refusal::AtTarget), "it is there");
    bench.desk.set(Settings { lock: Lock::Locked, ..Settings::default() });
    assert_eq!(refusal(&mut bench, Movement::Home), refused(Refusal::Locked), "locked");
    let mut lost = Bench::new(&PROFILE, Legs::both(3_000), None);
    lost.run(100);
    assert_eq!(refusal(&mut lost, Movement::Go(mm(900))), refused(Refusal::NoReference), "somewhere");
    assert_eq!(lost.desk.height(), None, "it says so");
}

#[test]
fn a_lock_stops_the_desk() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_000);
    bench.desk.set(Settings { lock: Lock::Locked, ..Settings::default() });
    bench.finish(1_000);
    assert_eq!(bench.outcome(), Some(Outcome::Withdrawn(Refusal::Locked)), "at once");
}

#[test]
fn the_range_of_the_user_counts() {
    let mut bench = level(3_000);
    bench.desk.set(Settings { highest: Some(mm(900)), lowest: Some(mm(750)), ..Settings::default() });
    for (movement, height) in [
        (Movement::Toward(Direction::Up), 900),
        (Movement::Go(mm(620)), 750),
        (Movement::Go(mm(1_200)), 900),
        (Movement::Toward(Direction::Down), 750),
    ] {
        bench.start(movement);
        bench.finish(30_000);
        bench.run(300);
        let reached = bench.desk.height().map_or(0, Height::get);
        assert!(reached.abs_diff(mm(height).get()) <= 10, "{movement:?}: {reached}");
    }
}

#[test]
fn a_slower_desk_is_slower() {
    let mut bench = level(1_000);
    bench.desk.set(Settings { speed: Share::new(50).unwrap_or_default(), ..Settings::default() });
    bench.start(Movement::Toward(Direction::Up));
    bench.run(2_000);
    let from = bench.legs.one.steps();
    bench.run(1_000);
    let speed = bench.legs.one.steps().strict_sub(from);
    assert!((270..330).contains(&speed), "{speed} steps per second");
}

#[test]
fn an_unused_desk_sleeps_and_keeps_its_position() {
    let mut bench = level(3_000);
    assert!(!bench.desk.is_unused(bench.now()), "just started");
    bench.run(10_100);
    assert!(bench.desk.is_unused(bench.now()), "after 10 s");
    bench.desk.pause();
    bench.run(100);
    assert_eq!(bench.desk.reading().positions, Legs::both(Steps::new(3_000)), "the positions stay");
    bench.start(Movement::Go(mm(900)));
    bench.finish(20_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "and it moves");
}

#[test]
fn the_life_of_the_desk_is_counted() {
    let mut bench = level(1_000);
    let start = bench.legs.one.steps();
    for height in [900, 800, 1_000] {
        bench.start(Movement::Go(mm(height)));
        bench.finish(30_000);
        bench.run(300);
    }
    let lifetime = bench.desk.lifetime();
    assert_eq!((lifetime.movements, lifetime.faults), (3, 0), "{lifetime:?}");
    let first = u32::try_from(bench.legs.one.steps().strict_sub(start)).unwrap_or(0).strict_mul(10).strict_div(156);
    assert!(lifetime.distance.abs_diff(first.strict_add(200)) < 8, "{lifetime:?}, {first} mm at the end");
    assert!((9..20).contains(&lifetime.worked), "{lifetime:?}");
}

#[test]
fn a_height_just_ahead_is_reached() {
    for ahead in [40_i32, 60_i32, 90_i32, 120_i32, 150_i32] {
        let mut bench = level(5_000);
        bench.start(Movement::Toward(Direction::Up));
        bench.run(2_000);
        let wish = bench.desk.reading().positions.one.get().strict_add(ahead);
        bench.start(Movement::Go(PROFILE.scale.height(Legs::both(Steps::new(wish)))));
        bench.finish(10_000);
        bench.run(300);
        let missed = bench.desk.reading().positions.one.get().abs_diff(wish);
        assert_eq!(bench.outcome(), Some(Outcome::Arrived), "{ahead} steps ahead");
        assert!(missed <= 32, "{ahead} steps ahead: missed by {missed}");
    }
}

#[test]
fn a_start_after_a_lost_renewal_counts() {
    let mut bench = level(5_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(2_000);
    bench.is_renewed = false;
    bench.run(650);
    bench.is_renewed = true;
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_500);
    assert!(bench.is_driven() && bench.outcome() == Some(Outcome::Running), "{:?}", bench.outcome());
}

#[test]
fn a_new_range_reaches_a_waiting_movement() {
    let narrow = Settings { highest: Some(mm(900)), ..Settings::default() };
    for (pause, is_turning) in [(0, false), (1, false), (50, false), (300, true)] {
        let mut bench = level(4_000);
        if is_turning {
            bench.start(Movement::Toward(Direction::Down));
            bench.run(1_500);
        }
        bench.start(Movement::Go(mm(1_100)));
        bench.run(pause);
        bench.command(Command::Configure(narrow));
        bench.run(12_000);
        let reached = bench.desk.height().map_or(0, Height::get);
        assert!(reached <= mm(901).get(), "after {pause} ms: {reached}");
    }
}

#[test]
fn a_shift_counts_from_the_present_height() {
    for (way, expected) in [(200_i16, 3_312_i64), (-200_i16, 2_688_i64), (i16::MIN, 109_i64), (i16::MAX, 10_093_i64)] {
        let mut bench = level(3_000);
        bench.start(Movement::Shift(way));
        bench.finish(30_000);
        assert_eq!(bench.outcome(), Some(Outcome::Arrived), "{way}");
        let place = bench.legs.one.steps();
        assert!(place.abs_diff(expected) <= 30, "{way}: {place}");
    }
}

#[test]
fn a_shift_never_goes_the_other_way() {
    let (low, high) = (Some(mm(900)), Some(mm(1_100)));
    for (start, way, settings) in [
        (6_000_i32, 100, Settings { highest: low, ..Settings::default() }),
        (6_000_i32, -100, Settings { lowest: high, ..Settings::default() }),
    ] {
        let mut bench = level(start);
        bench.desk.set(settings);
        bench.start(Movement::Shift(way));
        bench.run(1_000);
        assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::AtTarget)), "{way}");
        assert_eq!(bench.legs.one.steps(), i64::from(start), "{way}: no step");
    }
}

#[test]
fn a_refused_start_stops_the_desk() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_500);
    assert!(bench.is_driven(), "it moves");
    bench.start(Movement::Shift(0));
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::AtTarget)), "no way");
    bench.run(600);
    assert!(!bench.is_driven(), "the old movement is over");
}

#[test]
fn a_leg_that_sinks_is_noted() {
    let mut bench = level(5_000);
    for depth in 1..=10 {
        bench.legs.one = Leg::new(5_000_i64.strict_sub(depth));
        bench.run(5);
    }
    bench.run(300);
    let place = Legs { one: Steps::new(4_990), two: Steps::new(5_000) };
    assert_eq!(bench.stored(), Some(place), "the flash knows it");
}

#[test]
fn it_arrives_softly_with_any_load() {
    for load in [0, 120, 200, 300, 400] {
        for (start, height) in [(3_000_i32, 1_000), (6_000_i32, 750), (2_000_i32, 751)] {
            let mut bench = level(start);
            bench.legs.one.load(load);
            bench.legs.two.load(load);
            let goal = PROFILE.scale.position(mm(height)).get();
            bench.start(Movement::Go(mm(height)));
            let mut speed = 0;
            while bench.outcome() == Some(Outcome::Running) {
                let before = bench.legs.one.steps();
                bench.run(40);
                speed = bench.legs.one.steps().abs_diff(before).strict_mul(25);
            }
            let name = format!("{load}: {start} to {goal}");
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{name}");
            assert!(speed <= 200, "{name}: {speed} steps/s at the end");
            bench.run(500);
            let off = bench.legs.one.steps().abs_diff(goal.into());
            assert!(off <= 6, "{name}: {off} steps beside it");
        }
    }
}

#[test]
fn the_speed_changes_while_it_moves() {
    let mut bench = level(1_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(2_000);
    let speed = |desk: &mut Bench, percent: u8| {
        desk.desk.set(Settings { speed: Share::new(percent).unwrap_or_default(), ..Settings::default() });
        desk.run(2_500);
        desk.desk.diagnosis(desk.now()).speeds.one.get()
    };
    for (percent, expected) in [(17, 102_i32), (60, 360_i32), (33, 198_i32), (100, 600_i32)] {
        let seen = speed(&mut bench, percent);
        assert!(seen.abs_diff(expected) <= 25, "{percent} %: {seen}");
    }
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Running), None), "it goes on");
}

#[test]
fn a_slow_desk_finds_its_reference() {
    let mut bench = level(9_000);
    bench.desk.set(Settings { speed: Share::LEAST, ..Settings::default() });
    bench.start(Movement::Home);
    let time = bench.finish(90_000);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{time} ms");
}

#[test]
fn another_range_ends_a_way_in_one_soft_curve() {
    for (percent, load) in [(100, 120), (100, 300), (50, 120), (17, 120)] {
        let mut bench = level(3_000);
        bench.legs.one.load(load);
        bench.legs.two.load(load);
        bench.desk.set(Settings { speed: Share::new(percent).unwrap_or_default(), ..Settings::default() });
        bench.start(Movement::Toward(Direction::Up));
        bench.run(3_000);
        let from = bench.legs.one.steps();
        // The end of the travel is outside of the new range.
        bench.desk.set(Settings { highest: Some(mm(1_200)), ..bench.desk.settings() });
        let time = bench.finish(2_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Stopped), None), "{percent} % {load}");
        assert!(time <= 640, "{percent} % {load}: {time} ms");
        bench.run(300);
        let way = bench.legs.one.steps().strict_sub(from);
        assert!(way <= 220, "{percent} % {load}: {way} steps");
    }
}

#[test]
fn the_legs_start_sooner_and_closer_together_the_next_time() {
    let mut starts = [[0_u32; 2]; 2];
    let mut bench = level(3_000);
    bench.legs.one.load(100);
    bench.legs.two.load(300);
    for start in &mut starts {
        let &mut [ref mut one, ref mut two] = start;
        let from = [bench.legs.one.steps(), bench.legs.two.steps()];
        bench.start(Movement::Toward(Direction::Up));
        for _ in 0_u16..1_500 {
            bench.run(1);
            let now = [bench.legs.one.steps(), bench.legs.two.steps()];
            let [is_one, is_two] = [now.first() == from.first(), now.last() == from.last()];
            *one = one.strict_add(is_one.into());
            *two = two.strict_add(is_two.into());
        }
        bench.command(Command::Stop);
        bench.run(2_000);
        assert_eq!(bench.fault(), None, "no fault");
    }
    let [[light, heavy], [light_again, heavy_again]] = starts;
    assert!(heavy_again.strict_mul(2) <= heavy, "{heavy} ms and then {heavy_again} ms");
    let (gap, gap_again) = (heavy.abs_diff(light), heavy_again.abs_diff(light_again));
    assert!(gap_again.strict_mul(2) <= gap, "{gap} ms apart and then {gap_again} ms");
}

#[test]
fn a_lighter_desk_does_not_jump() {
    let mut bench = level(3_000);
    bench.legs.one.load(400);
    bench.legs.two.load(400);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(3_000);
    bench.command(Command::Stop);
    bench.run(2_000);
    bench.legs.one.load(0);
    bench.legs.two.load(0);
    let mut last = bench.legs.one.steps();
    bench.start(Movement::Toward(Direction::Up));
    for _ in 0_u8..12 {
        bench.run(50);
        let now = bench.legs.one.steps();
        assert!(now.strict_sub(last) <= 20, "at most 400 steps/s: {now} after {last}");
        last = now;
    }
    assert_eq!(bench.fault(), None, "no fault");
}

#[test]
fn down_may_be_slower_than_up() {
    let slow = Settings { descent: Share::new(40).unwrap_or_default(), ..Settings::default() };
    for (direction, expected) in [(Direction::Down, 240_i32), (Direction::Up, 600_i32)] {
        let mut bench = level(5_000);
        bench.desk.set(slow);
        bench.start(Movement::Toward(direction));
        bench.run(3_000);
        let speed = bench.desk.diagnosis(bench.now()).speeds.one.get();
        assert!(speed.abs_diff(expected) <= 25, "{direction:?}: {speed}");
    }
    let mut bench = level(6_000);
    bench.start(Movement::Toward(Direction::Down));
    bench.run(2_000);
    bench.desk.set(slow);
    bench.run(2_000);
    assert!(bench.desk.diagnosis(bench.now()).speeds.one.get().abs_diff(240) <= 25, "also while it moves");
}

#[test]
fn a_strained_desk_gets_faster_again() {
    let mut bench = level(500);
    bench.legs.one.load(450);
    bench.legs.two.load(450);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(3_000);
    let slow = bench.desk.diagnosis(bench.now()).speeds.one.get();
    assert!(bench.desk.status(None).is_slowed, "and tells it");
    bench.legs.one.load(120);
    bench.legs.two.load(120);
    bench.run(1_000);
    let soon = bench.desk.diagnosis(bench.now()).speeds.one.get();
    bench.run(4_000);
    let later = bench.desk.diagnosis(bench.now()).speeds.one.get();
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Running), None), "{slow}, {soon}, {later}");
    assert!(soon < 560_i32 && later > 570_i32, "{slow}, then {soon}, then {later} steps/s");
    bench.command(Command::Stop);
    bench.run(1_500);
    assert!(bench.desk.status(None).is_slowed, "until the next movement");
    bench.start(Movement::Toward(Direction::Down));
    bench.run(2_000);
    assert!(!bench.desk.status(None).is_slowed, "which is not slowed down");
}

#[test]
fn a_loaded_desk_gets_slower_when_the_user_wants_it() {
    for load in [120, 250, 300, 400] {
        let mut bench = level(1_000);
        bench.legs.one.load(load);
        bench.legs.two.load(load);
        bench.start(Movement::Toward(Direction::Up));
        bench.run(3_500);
        bench.desk.set(Settings { speed: Share::new(33).unwrap_or_default(), ..Settings::default() });
        bench.run(3_000);
        let speed = bench.desk.diagnosis(bench.now()).speeds.one.get();
        assert!(speed.abs_diff(198) <= 25, "load {load}: {speed} steps/s");
    }
}

#[test]
fn a_slow_desk_stays_level() {
    for (direction, start) in [(Direction::Up, 300_i32), (Direction::Down, 9_900_i32)] {
        for loads in [[0, 260], [260, 0], [-60, 200]] {
            let mut bench = level(start);
            let [one, two] = loads;
            bench.legs.one.load(one);
            bench.legs.two.load(two);
            bench.desk.set(Settings { speed: Share::LEAST, ..Settings::default() });
            bench.start(Movement::Toward(direction));
            let mut apart = 0_u64;
            for _ in 0_u8..90 {
                bench.run(1_000);
                apart = apart.max(bench.legs.one.steps().abs_diff(bench.legs.two.steps()));
            }
            assert_eq!(bench.fault(), None, "{direction:?} {loads:?}: {apart} steps apart");
            assert!(apart <= 40, "{direction:?} {loads:?}: {apart} steps apart");
        }
    }
}

#[test]
fn a_height_that_the_desk_passes_is_reached() {
    for direction in [Direction::Up, Direction::Down] {
        for ahead in [-40_i32, -20_i32, 0_i32, 20_i32, 40_i32] {
            let mut bench = level(5_000);
            bench.start(Movement::Toward(direction));
            bench.run(2_500);
            let goal = bench.desk.reading().positions.one.get().strict_add(ahead);
            bench.start(Movement::Go(PROFILE.scale.height(Legs::both(Steps::new(goal)))));
            bench.finish(10_000);
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{direction:?} {ahead}");
            bench.run(500);
            let off = bench.legs.one.steps().abs_diff(goal.into());
            assert!(off <= 32, "{direction:?} {ahead}: {off} steps beside it");
        }
    }
}

#[test]
fn a_desk_that_cannot_get_faster_tells_it() {
    let mut told = 0_u8;
    for load in [250, 300, 350, 400, 450] {
        let mut bench = level(500);
        bench.legs.one.load(load);
        bench.legs.two.load(load);
        bench.start(Movement::Toward(Direction::Up));
        bench.run(5_000);
        let speed = bench.desk.diagnosis(bench.now()).speeds.one.get();
        let is_slowed = bench.desk.status(None).is_slowed;
        assert!(is_slowed || speed > 550_i32, "load {load}: {speed} steps/s without a message");
        told = told.strict_add(is_slowed.into());
    }
    assert!(told > 0, "one of them is too heavy");
}

#[test]
fn a_crooked_loaded_desk_gets_level_without_a_stall() {
    for (tilt, load) in [(140, 218), (-140, 218), (200, 150), (250, 0)] {
        let places = Legs { one: 3_000_i64.strict_add(tilt), two: 3_000 };
        let mut bench = Bench::new(&PROFILE, places, Some(places.map(i64::strict_cast)));
        bench.legs.one.load(load);
        bench.run(200);
        for direction in [Direction::Up, Direction::Down, Direction::Up] {
            bench.start(Movement::Toward(direction));
            bench.run(3_000);
            bench.command(Command::Stop);
            bench.run(1_500);
            assert_eq!(bench.fault(), None, "{tilt} {load} {direction:?}");
        }
        let apart = bench.legs.one.steps().abs_diff(bench.legs.two.steps());
        assert!(apart <= 60, "{tilt} {load}: {apart} steps apart");
    }
}

#[test]
fn a_start_that_is_taken_back_gives_no_force() {
    let mut bench = level(3_000);
    // The duties of a start are known.
    bench.start(Movement::Go(mm(900)));
    bench.finish(10_000);
    bench.run(500);
    for time in 1_u32..40 {
        let place = bench.legs.one.steps();
        bench.start(Movement::Toward(Direction::Up));
        bench.run(time);
        let has_moved = bench.legs.one.steps() != place;
        bench.command(Command::Stop);
        bench.run(3);
        assert!(has_moved || !bench.is_driven(), "after {time} ms");
        bench.run(1_000);
    }
}

#[test]
fn quick_shifts_add_up() {
    for (way, pause, expected) in
        [(100, 100, 5_780), (100, 300, 5_780), (100, 800, 5_780), (-100, 300, 4_220), (-100, 1_500, 4_220)]
    {
        let mut bench = level(5_000);
        for _ in 0_u8..5 {
            bench.start(Movement::Shift(way));
            bench.run(pause);
        }
        bench.finish(20_000);
        bench.run(500);
        let place = bench.legs.one.steps();
        assert!(place.abs_diff(expected) <= 30, "{way} each {pause} ms: {place}");
    }
}

#[test]
fn a_shift_changes_the_height_that_the_desk_goes_to() {
    let mut bench = level(5_000);
    bench.start(Movement::Shift(100));
    bench.run(300);
    bench.start(Movement::Shift(-100));
    bench.finish(20_000);
    bench.run(500);
    assert!(bench.legs.one.steps().abs_diff(5_000) <= 30, "there and back: {}", bench.legs.one.steps());
    let mut going = level(3_000);
    going.start(Movement::Go(mm(1_000)));
    going.run(3_000);
    going.start(Movement::Shift(100));
    going.finish(20_000);
    going.run(500);
    let height = going.desk.height().map_or(0, Height::get);
    assert!(height.abs_diff(10_100) <= 10, "beyond the height: {height}");
    let mut ending = level(5_000);
    ending.start(Movement::Toward(Direction::Up));
    ending.run(1_500);
    ending.start(Movement::Shift(100));
    ending.finish(20_000);
    assert!(ending.legs.one.steps() < 6_500, "an end is no height: {}", ending.legs.one.steps());
}

#[test]
fn the_same_height_again_changes_nothing() {
    let goal = PROFILE.scale.height(Legs::both(Steps::new(6_000)));
    for ahead in [650, 300, 100, 40, 12] {
        let mut bench = level(3_000);
        bench.start(Movement::Go(goal));
        while bench.legs.one.steps() < 6_000_i64.strict_sub(ahead) {
            bench.step();
        }
        bench.start(Movement::Go(goal));
        while bench.outcome() == Some(Outcome::Running) && bench.legs.one.steps() < 5_990 {
            assert!(bench.is_driven(), "{ahead} steps before it");
            bench.step();
        }
        bench.finish(10_000);
        bench.run(300);
        assert_eq!(bench.outcome(), Some(Outcome::Arrived), "{ahead}");
        assert!(bench.legs.one.steps().abs_diff(6_000) <= 6, "{ahead}: {}", bench.legs.one.steps());
    }
    let mut end = level(9_000);
    end.start(Movement::Toward(Direction::Up));
    while end.legs.one.steps() < 10_075 {
        end.step();
    }
    end.start(Movement::Toward(Direction::Up));
    end.finish(10_000);
    assert_eq!(end.outcome(), Some(Outcome::Arrived), "also at the end of the travel");
}

#[test]
fn a_slow_desk_starts_with_a_load() {
    for share in [17, 25] {
        for load in [-100, 120, 325, 450] {
            let mut bench = level(3_000);
            bench.desk.set(Settings { speed: Share::new(share).unwrap_or_default(), ..Settings::default() });
            bench.legs.one.load(load);
            bench.legs.two.load(load);
            bench.start(Movement::Toward(Direction::Up));
            let mut fastest = 0_i64;
            let mut last = bench.legs.one.steps();
            for _ in 0_u8..30 {
                bench.run(50);
                let place = bench.legs.one.steps();
                fastest = fastest.max(place.strict_sub(last).strict_mul(20));
                last = place;
            }
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Running), None), "{share} % with {load}");
            assert!(last > 3_020, "{share} % with {load}: it moves");
            assert!(fastest <= 240, "{share} % with {load}: {fastest} steps/s are no jump");
        }
    }
}

#[test]
fn the_user_stops_the_desk_quickly() {
    for direction in [Direction::Up, Direction::Down] {
        for is_ending in [false, true] {
            let mut bench = level(5_000);
            bench.start(Movement::Toward(direction));
            bench.run(3_000);
            if is_ending {
                // The soft stop after a lost renewal has begun.
                bench.is_renewed = false;
                bench.run(560);
            }
            let from = bench.legs.one.steps();
            let mut time = 0_u32;
            while bench.is_driven() && time < 1_000 {
                bench.command(Command::Stop);
                bench.run(30);
                time = time.strict_add(30);
            }
            bench.run(300);
            let way = bench.legs.one.steps().abs_diff(from);
            assert_eq!(bench.outcome(), Some(Outcome::Stopped), "{direction:?} {is_ending}");
            assert!(time <= 150 && way <= 80, "{direction:?} {is_ending}: {time} ms and {way} steps");
        }
    }
}

#[test]
fn a_loaded_desk_does_not_crawl() {
    for load in [270, 300, 350] {
        let mut bench = level(1_700);
        bench.legs.one.load(load);
        bench.legs.two.load(load);
        for _ in 0_u8..3 {
            bench.start(Movement::Go(mm(1_100)));
            let time = bench.finish(60_000);
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{load}");
            assert!(time < 20_000, "{load}: {time} ms");
            bench.start(Movement::Go(mm(720)));
            bench.finish(60_000);
            bench.command(Command::ForgetTime);
        }
    }
}

#[test]
fn a_weak_leg_does_not_tilt_a_loaded_desk() {
    for (one, two) in [(250, 320), (320, 250), (200, 300)] {
        let mut bench = level(1_500);
        bench.legs.one.load(one);
        bench.legs.two.load(two);
        bench.start(Movement::Go(mm(1_100)));
        let mut apart = 0;
        while bench.outcome() == Some(Outcome::Running) {
            bench.run(20);
            apart = apart.max(bench.legs.one.steps().abs_diff(bench.legs.two.steps()));
        }
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{one} and {two}");
        assert!(apart <= 25, "{one} and {two}: {apart} steps apart");
    }
}

#[test]
fn it_starts_and_stops_softly_before_and_after_it_has_learned() {
    for load in [60, 120, 220] {
        for percent in [100, 40] {
            let mut bench = level(3_000);
            bench.legs.one.load(load);
            bench.legs.two.load(load);
            bench.desk.set(Settings { speed: Share::new(percent).unwrap_or_default(), ..Settings::default() });
            for way in 0_u8..8 {
                bench.start(Movement::Go(if way.is_multiple_of(2) { mm(1_000) } else { mm(800) }));
                let mut last = bench.legs.one.steps();
                let mut before = 0_i64;
                while bench.outcome() == Some(Outcome::Running) {
                    bench.run(50);
                    let place = bench.legs.one.steps();
                    let speed = place.abs_diff(last).strict_mul(20).strict_cast::<i64>();
                    last = place;
                    let change = speed.abs_diff(before);
                    before = speed;
                    assert!(change <= 160, "{load} {percent} % way {way}: {change} steps/s in 50 ms");
                }
                assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{load} {percent} {way}");
                bench.run(300);
            }
        }
    }
}
