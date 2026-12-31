use super::{level, mm};
use crate::{bench::Bench, leg::Defect};
use controller::PROFILE;
use deskshift_model::{
    command::{Command, Direction, Movement},
    fault::Fault,
    legs::{Leg, Legs},
    observation::{Activity, Outcome, Refusal},
    settings::{Lock, Settings},
    units::{Duty, Height, Level},
};

/// Create a desk that does not know its position.
fn lost(one: i64, two: i64) -> Bench {
    let mut bench = Bench::new(&PROFILE, Legs { one, two }, None);
    bench.run(200);
    bench
}

#[test]
fn it_finds_its_reference_from_anywhere() {
    for (one, two) in [(3_000, 3_000), (0, 0), (10_300, 10_300), (2_000, 2_250), (150, 0), (40, 200)] {
        let mut bench = lost(one, two);
        bench.start(Movement::Home);
        bench.run(100);
        assert_eq!(bench.desk.status(None).activity, Activity::Homing, "it looks for it");
        let time = bench.finish(60_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "from {one}, {two}: {time} ms");
        bench.run(300);
        assert_eq!(bench.desk.height().map(Height::get).map(|height| height.abs_diff(6_200) < 15), Some(true), "62 cm");
        for (leg, position) in [
            (&bench.legs.one, bench.desk.reading().positions.one),
            (&bench.legs.two, bench.desk.reading().positions.two),
        ] {
            assert!(leg.steps().abs_diff(position.get().into()) <= 2, "from {one}, {two}: {position:?} is {leg:?}");
        }
        assert!(bench.peak.one <= Duty::from_permille(399), "with little force: {:?}", bench.peak);
        assert!(bench.stored().is_some(), "the flash has it");
        assert_eq!(bench.desk.lifetime().homings, 1, "counted");
    }
}

#[test]
fn a_known_desk_may_look_again() {
    let mut bench = Bench::new(&PROFILE, Legs::both(2_000), Some(Legs::both(1_900_i32)));
    bench.run(200);
    bench.start(Movement::Home);
    bench.finish(60_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "it finds it");
    assert!(bench.legs.one.steps().abs_diff(bench.desk.reading().positions.one.get().into()) <= 2, "the right one");
}

#[test]
fn an_interrupted_search_leaves_no_position() {
    for time in [100, 700, 1_500, 6_000, 8_000] {
        let mut bench = level(400);
        bench.start(Movement::Home);
        bench.run(time);
        if bench.outcome() != Some(Outcome::Running) {
            continue;
        }
        bench.command(Command::Stop);
        bench.run(1_500);
        if bench.outcome() == Some(Outcome::Arrived) {
            // It was there before it had slowed down.
            continue;
        }
        assert_eq!((bench.outcome(), bench.stored()), (Some(Outcome::Stopped), None), "after {time} ms");
        bench.start(Movement::Go(mm(900)));
        assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::NoReference)), "it needs another one");
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert_eq!(bench.outcome(), Some(Outcome::Arrived), "after {time} ms");
    }
}

#[test]
fn dead_sensors_are_no_end() {
    for byte in [206, 255] {
        for (leg, defects) in [
            (Leg::One, Legs { one: Defect::Hall(byte), two: Defect::None }),
            (Leg::Two, Legs { one: Defect::None, two: Defect::Hall(byte) }),
        ] {
            let mut bench = lost(3_000, 3_000);
            bench.legs.one.break_down(defects.one);
            bench.legs.two.break_down(defects.two);
            bench.start(Movement::Home);
            bench.finish(60_000);
            assert_eq!(bench.outcome(), Some(Outcome::Failed), "{leg:?} with {byte}");
            assert!(
                matches!(bench.fault(), Some(Fault::Stall(found)) if found == leg)
                    || bench.fault() == Some(Fault::Crooked),
                "{leg:?} with {byte}: {:?}",
                bench.fault()
            );
            bench.run(300);
            assert_eq!((bench.desk.height(), bench.stored()), (None, None), "no false reference");
        }
    }
}

#[test]
fn a_jammed_leg_does_not_tilt_the_desk() {
    let mut bench = lost(4_000, 4_000);
    bench.legs.two.break_down(Defect::Jammed);
    bench.start(Movement::Home);
    bench.finish(60_000);
    assert_eq!(bench.outcome(), Some(Outcome::Failed), "{:?}", bench.fault());
    bench.run(300);
    let apart = bench.legs.one.steps().abs_diff(bench.legs.two.steps());
    assert!(apart < 520, "{apart} steps apart");
}

#[test]
fn a_short_circuit_stops_the_search() {
    let mut bench = lost(4_000, 4_000);
    bench.start(Movement::Home);
    bench.run(1_500);
    bench.legs.one.break_down(Defect::Short(Level::new(4_000)));
    bench.finish(60_000);
    bench.run(1_000);
    assert_ne!(bench.outcome(), Some(Outcome::Arrived), "no reference");
    assert_eq!(bench.desk.height(), None, "none at all");
}

#[test]
fn a_stop_or_a_lock_ends_each_part() {
    for time in (200_u32..2_000).step_by(7) {
        for command in [Command::Stop, Command::Configure(Settings { lock: Lock::Locked, ..Settings::default() })] {
            let mut bench = level(5_000);
            bench.start(Movement::Home);
            bench.run(time);
            bench.command(command);
            bench.run(700);
            let place = bench.legs.one.steps();
            bench.run(3_000);
            assert_eq!(bench.legs.one.steps(), place, "{command:?} after {time} ms");
            assert_ne!(bench.outcome(), Some(Outcome::Running), "{command:?} after {time} ms");
        }
    }
}

#[test]
fn an_obstacle_is_not_the_lower_end() {
    for (one, two) in [(Some(3_000), Some(3_000)), (Some(4_980), Some(4_980)), (Some(460), None)] {
        let mut bench = level(5_000);
        for (leg, place) in [(&mut bench.legs.one, one), (&mut bench.legs.two, two)] {
            if let Some(known) = place {
                leg.block(known, Direction::Down);
            }
        }
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{one:?} {two:?}");
        let depth = bench.legs.one.steps();
        bench.run(5_000);
        assert!(bench.legs.one.steps() > depth.strict_add(100), "{one:?} {two:?}: it backs off");
        assert_eq!((bench.desk.height(), bench.stored(), bench.fault()), (None, None, None), "no reference");
        bench.legs.one.block(-1_000, Direction::Down);
        bench.legs.two.block(-1_000, Direction::Down);
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert_eq!(bench.outcome(), Some(Outcome::Arrived), "{one:?} {two:?}: the way is free");
        assert!(bench.legs.one.steps().abs_diff(bench.desk.reading().positions.one.get().into()) <= 2, "the right one");
    }
}

#[test]
fn searches_do_not_add_up_to_a_tilt() {
    let mut bench = lost(6_000, 6_000);
    bench.legs.two.break_down(Defect::Jammed);
    for search in 1_u8..=6 {
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert_eq!(bench.outcome(), Some(Outcome::Failed), "search {search}");
        bench.run(300);
        let apart = bench.legs.one.steps().abs_diff(bench.legs.two.steps());
        assert!(apart < 520, "{apart} steps apart after search {search}");
        bench.acknowledge();
        bench.run(300);
    }
    bench.legs.two.break_down(Defect::None);
    bench.start(Movement::Home);
    bench.finish(60_000);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "the leg is free again");
}

#[test]
fn an_interrupted_search_of_a_crooked_desk_can_be_repeated() {
    for tilt in [0, 50, 120, 150, 200, 250, 300] {
        let mut bench = lost(500, 500_i64.strict_add(tilt));
        bench.start(Movement::Home);
        let mut frames = 0_u32;
        while bench.legs.one.steps() != 0 || bench.legs.two.steps() != 0 {
            bench.step();
            frames = frames.strict_add(1);
            assert!(frames < 100_000, "{tilt}: it goes down");
        }
        bench.command(Command::Stop);
        bench.run(1_000);
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{tilt} steps");
    }
}

#[test]
fn a_search_that_takes_too_long_is_a_fault() {
    let mut bench = level(10_000);
    // The load holds the legs up, so that they sink slowly.
    bench.legs.one.load(-200);
    bench.legs.two.load(-200);
    bench.start(Movement::Home);
    let time = bench.finish(90_000);
    assert_eq!(bench.fault(), Some(Fault::HomingTime), "after {time} ms");
    assert!((60_000..63_000).contains(&time), "{time} ms");
}

#[test]
fn a_jammed_leg_that_is_free_again_becomes_level() {
    let jam = || {
        let mut bench = lost(5_000, 5_000);
        bench.legs.two.break_down(Defect::Jammed);
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert!(bench.fault().is_some(), "a leg does not move");
        bench.legs.two.break_down(Defect::None);
        bench.run(300);
        bench
    };
    let search = |bench: &mut Bench| {
        bench.acknowledge();
        bench.run(300);
        bench.start(Movement::Home);
        bench.finish(90_000);
        bench.outcome()
    };
    assert_eq!(search(&mut jam()), Some(Outcome::Arrived), "without a restart");
    let old = jam();
    let mut first = lost(old.legs.one.steps(), old.legs.two.steps());
    let _outcome = search(&mut first);
    let mut second = lost(first.legs.one.steps(), first.legs.two.steps());
    assert_eq!(search(&mut second), Some(Outcome::Arrived), "after the second restart at the latest");
}

#[test]
fn a_known_desk_goes_down_fast() {
    let mut bench = level(10_000);
    bench.start(Movement::Home);
    bench.run(3_000);
    assert_eq!(bench.desk.status(None).activity, Activity::Homing, "it is the search");
    assert!(bench.desk.diagnosis(bench.now()).speeds.one.get() > 400_i32, "faster than the search");
    let time = bench.finish(60_000);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{time} ms");
    let mut unknown = lost(10_000, 10_000);
    unknown.start(Movement::Home);
    let slow = unknown.finish(60_000);
    assert!(time.strict_mul(5) < slow.strict_mul(4), "{time} ms instead of {slow} ms");
}

#[test]
fn a_stop_on_the_way_to_the_search_keeps_the_position() {
    let mut bench = level(6_000);
    bench.start(Movement::Home);
    bench.run(3_000);
    bench.command(Command::Stop);
    bench.run(1_500);
    assert_eq!((bench.outcome(), bench.stored().is_some()), (Some(Outcome::Stopped), true), "it is known");
    assert_eq!(bench.desk.status(None).activity, Activity::Resting, "and no search follows");
}

#[test]
fn an_obstacle_on_the_way_to_the_search_is_noticed() {
    let mut bench = level(6_000);
    bench.legs.one.block(4_000, Direction::Down);
    bench.start(Movement::Home);
    bench.finish(30_000);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "not the end");
    bench.run(4_000);
    assert!(bench.legs.one.steps() > 4_500, "it backs off");
}

#[test]
fn a_wrong_position_does_not_harm_the_search() {
    // The legs are lower than the desk believes.
    for wrong in [200_i32, 1_000_i32, 4_000_i32] {
        let mut bench = Bench::new(&PROFILE, Legs::both(1_000), Some(Legs::both(wrong.strict_add(1_000))));
        bench.run(200);
        for _ in 0_u8..4 {
            bench.start(Movement::Home);
            bench.finish(60_000);
            if bench.outcome() == Some(Outcome::Arrived) {
                break;
            }
            bench.run(4_000);
            bench.acknowledge();
            bench.run(300);
        }
        assert_eq!(bench.outcome(), Some(Outcome::Arrived), "{wrong}: {:?}", bench.fault());
        let place = bench.desk.reading().positions.one.get();
        assert!(bench.legs.one.steps().abs_diff(place.into()) <= 2, "{wrong}: the right one");
    }
}

#[test]
fn a_leg_that_is_there_first_is_no_obstacle() {
    for (one, two) in [(2_000, 2_100), (2_100, 2_000), (3_000, 2_800), (700, 760)] {
        for load in [-60, 120, 260] {
            let places = Legs { one, two };
            let mut bench = Bench::new(&PROFILE, places, Some(places.map(i64::strict_cast)));
            bench.legs.one.load(load);
            bench.run(200);
            bench.start(Movement::Home);
            let time = bench.finish(60_000);
            assert_eq!(
                (bench.outcome(), bench.fault()),
                (Some(Outcome::Arrived), None),
                "{places:?} {load}: {time} ms"
            );
            assert_eq!(bench.desk.lifetime().obstacles, 0, "{places:?} {load}");
        }
    }
}

#[test]
fn a_stop_of_the_fast_part_is_no_obstacle() {
    for time in (300_u32..5_000).step_by(170) {
        let mut bench = level(3_000);
        bench.legs.two.load(300);
        bench.start(Movement::Home);
        bench.run(time);
        bench.command(Command::Stop);
        bench.run(1_500);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Stopped), None), "after {time} ms");
    }
}

#[test]
fn an_object_below_one_leg_does_not_become_level() {
    for place in [100, 200, 300] {
        let mut bench = level(5_000);
        bench.legs.one.block(place, Direction::Down);
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{place}");
        assert_eq!(bench.desk.height(), None, "{place}: no false reference");
    }
}

#[test]
fn a_fault_does_not_make_an_obstacle_the_lower_end() {
    let mut bench = level(5_000);
    bench.start(Movement::Toward(Direction::Down));
    bench.run(1_500);
    bench.legs.two.break_down(Defect::Hall(0));
    bench.run(500);
    assert_eq!(bench.fault(), Some(Fault::Sensor(Leg::Two)), "the reference is lost");
    bench.legs.two.break_down(Defect::None);
    bench.legs.one.block(3_000, Direction::Down);
    bench.legs.two.block(3_000, Direction::Down);
    bench.run(300);
    bench.acknowledge();
    bench.run(300);
    bench.start(Movement::Home);
    bench.finish(60_000);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "not the end");
    assert_eq!(bench.desk.height(), None, "no false reference");
}

#[test]
fn a_desk_without_a_reference_can_be_lifted_a_little() {
    for (movement, least, most) in [
        (Movement::Toward(Direction::Up), 900, 960),
        (Movement::Shift(1_000), 900, 960),
        (Movement::Shift(100), 140, 170),
    ] {
        let mut bench = lost(5_000, 5_000);
        bench.start(movement);
        bench.finish(20_000);
        bench.run(300);
        assert_eq!(
            (bench.outcome(), bench.fault()),
            (Some(Outcome::Withdrawn(Refusal::NoReference)), None),
            "{movement:?}"
        );
        let way = bench.legs.one.steps().strict_sub(5_000);
        assert!((least..=most).contains(&way), "{movement:?}: {way} steps");
        assert!(bench.peak.one <= Duty::from_permille(399), "{movement:?}: with little force");
    }
    let mut bench = lost(5_000, 5_000);
    for movement in [Movement::Toward(Direction::Down), Movement::Shift(-100), Movement::Go(mm(1_000))] {
        bench.start(movement);
        assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::NoReference)), "{movement:?}");
    }
}

#[test]
fn lifts_without_a_reference_do_not_tilt_the_desk() {
    for loads in [(120, 120), (150, 290), (238, 292), (0, 280)] {
        let mut bench = lost(3_000, 3_000);
        bench.legs.one.load(loads.0);
        bench.legs.two.load(loads.1);
        for press in 0_u8..8 {
            bench.start(Movement::Toward(Direction::Up));
            bench.finish(20_000);
            bench.run(300);
            let apart = bench.legs.one.steps().abs_diff(bench.legs.two.steps());
            assert!(apart <= 340, "{loads:?} {press}: {apart} steps apart");
            bench.acknowledge();
            bench.run(300);
        }
        bench.start(Movement::Home);
        bench.finish(120_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "{loads:?}: a search follows");
    }
}
