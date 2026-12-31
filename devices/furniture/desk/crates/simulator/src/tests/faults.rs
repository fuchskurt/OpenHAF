use super::{level, mm};
use crate::{
    bench::Bench,
    leg::{Defect, Leg as SimulatedLeg},
};
use controller::PROFILE;
use deskshift_model::{
    command::{Command, Direction, Movement},
    fault::Fault,
    legs::{Leg, Legs},
    observation::{Outcome, Refusal},
    units::Level,
};

/// Give leg 1 a `defect` after a second of movement, and get the fault and the
/// time in ms.
fn break_down(defect: Defect, direction: Direction) -> (Bench, Option<Fault>, u32) {
    let mut bench = level(5_000);
    bench.start(Movement::Toward(direction));
    bench.run(1_500);
    assert!(bench.is_driven(), "it moves");
    bench.legs.one.break_down(defect);
    let time = bench.finish(5_000);
    // A leg whose sensor is frozen looks held, until the way back shows it.
    if matches!(defect, Defect::Hall(255)) {
        assert_eq!(bench.outcome(), Some(Outcome::Obstacle), "it stands");
        bench.run(1_000);
    }
    let fault = bench.fault();
    (bench, fault, time)
}

#[test]
fn each_defect_stops_the_desk() {
    for direction in [Direction::Up, Direction::Down] {
        for (defect, fault, limit) in [
            (Defect::Short(Level::new(3_500)), Fault::Overcurrent(Leg::One), 5),
            (Defect::Hall(0), Fault::Sensor(Leg::One), 25),
            (Defect::Hall(230), Fault::Sensor(Leg::One), 25),
            (Defect::Hall(255), Fault::Stall(Leg::One), 125),
            (Defect::Jammed, Fault::Stall(Leg::One), 125),
            (Defect::Runaway, Fault::Speed(Leg::One), 200),
        ] {
            let (mut bench, found, time) = break_down(defect, direction);
            if defect == Defect::Jammed && bench.outcome() == Some(Outcome::Obstacle) {
                // Its current rises like that of a leg against an obstacle.
                assert!(time <= limit, "{direction:?} {defect:?}: {time} ms");
                continue;
            }
            let outcome = if defect == Defect::Hall(255) { Outcome::Obstacle } else { Outcome::Failed };
            assert_eq!(bench.outcome(), Some(outcome), "{direction:?} {defect:?}");
            // A jammed motor may draw too much current before the window is
            // over.
            let is_same = found == Some(fault)
                || defect == Defect::Jammed
                    && matches!(found, Some(Fault::Overcurrent(Leg::One) | Fault::CombinedCurrent));
            assert!(is_same, "{direction:?} {defect:?}: {found:?}");
            assert!(time <= limit, "{direction:?} {defect:?}: {time} ms");
            bench.run(20);
            assert!(!bench.is_driven(), "{defect:?}: off");
            bench.start(Movement::Toward(direction));
            assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::Fault)), "{defect:?}: it stays off");
        }
    }
}

#[test]
fn a_motor_that_turns_the_other_way_is_stopped() {
    let mut bench = level(5_000);
    bench.legs.two.break_down(Defect::Crossed);
    bench.start(Movement::Toward(Direction::Up));
    bench.finish(5_000);
    assert_eq!(bench.fault(), Some(Fault::WrongWay(Leg::Two)), "the wrong way");
    assert!(bench.legs.two.steps() > 4_950, "after a few millimetres: {:?}", bench.legs.two);
    bench.run(300);
    assert_eq!(bench.stored(), None, "the position is not trusted");
}

#[test]
fn a_leg_that_never_starts_is_noticed() {
    for defect in [Defect::Jammed, Defect::Hall(206)] {
        let mut bench = level(5_000);
        bench.legs.two.break_down(defect);
        bench.start(Movement::Toward(Direction::Up));
        let time = bench.finish(5_000);
        assert_eq!(bench.outcome(), Some(Outcome::Failed), "{defect:?}: {:?}", bench.fault());
        assert!(time < 1_100, "{defect:?}: {time} ms");
    }
}

#[test]
fn an_acknowledged_fault_is_gone() {
    let (mut bench, ..) = break_down(Defect::Short(Level::new(3_500)), Direction::Up);
    bench.legs.one.break_down(Defect::None);
    bench.run(300);
    bench.acknowledge();
    bench.run(300);
    assert_eq!(bench.fault(), None, "gone");
    bench.start(Movement::Go(mm(800)));
    bench.finish(30_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "it knows its position");
    assert_eq!(bench.desk.lifetime().faults, 1, "counted");
}

#[test]
fn a_fault_that_spoils_the_position_needs_a_reference() {
    let (mut bench, ..) = break_down(Defect::Hall(0), Direction::Up);
    bench.legs.one.break_down(Defect::None);
    bench.run(300);
    bench.acknowledge();
    bench.run(300);
    bench.start(Movement::Go(mm(800)));
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::NoReference)), "it lost steps");
    bench.start(Movement::Home);
    bench.finish(60_000);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "it finds it again");
}

#[test]
fn without_a_guard_nothing_moves() {
    let mut bench = level(5_000);
    bench.is_guarded = false;
    bench.run(20);
    bench.start(Movement::Toward(Direction::Up));
    bench.finish(5_000);
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::NotReady)), "no permit");
    assert_eq!(bench.legs.one.steps(), 5_000, "no step");
    let mut moving = level(5_000);
    moving.start(Movement::Toward(Direction::Up));
    moving.run(1_500);
    moving.is_guarded = false;
    moving.run(8);
    assert!(!moving.is_driven(), "off within 8 ms");
}

#[test]
fn a_flash_that_fails_keeps_the_desk_at_rest() {
    let mut bench = level(5_000);
    bench.has_flash = false;
    bench.start(Movement::Toward(Direction::Up));
    bench.finish(5_000);
    assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Failed), Some(Fault::Storage)), "it says why");
    assert_eq!(bench.legs.one.steps(), 5_000, "no step");
}

#[test]
fn impossible_positions_are_not_taken_over() {
    for (one, two) in [
        (5_000_i32, 5_400_i32),
        (-200_i32, -200_i32),
        (12_000_i32, 12_000_i32),
        (5_000_i32, i32::MAX),
        (i32::MIN, i32::MAX),
    ] {
        let bench = Bench::new(&PROFILE, Legs::both(5_000), Some(Legs { one, two }));
        assert_eq!(bench.desk.height(), None, "{one}, {two}");
    }
}

#[test]
fn a_motor_without_a_duty_is_watched() {
    for (speed, most) in [(850, 700), (950, 700), (1_200, 400)] {
        for is_double in [false, true] {
            for direction in [Direction::Up, Direction::Down] {
                let mut bench = level(5_000);
                bench.legs.one.break_down(Defect::Stuck(speed));
                if is_double {
                    bench.legs.two.break_down(Defect::Stuck(speed));
                }
                bench.start(Movement::Toward(direction));
                bench.finish(20_000);
                // One leg alone may tilt the desk too far first.
                let is_noticed = matches!(bench.fault(), Some(Fault::Speed(_)))
                    || !is_double && bench.fault() == Some(Fault::Crooked);
                assert!(is_noticed, "{speed} {is_double} {direction:?}: {:?}", bench.fault());
                let way = bench.legs.one.steps().abs_diff(5_000);
                assert!(way < most, "{speed} {is_double} {direction:?}: {way} steps, {:?}", bench.fault());
            }
        }
    }
}

#[test]
fn a_frozen_sensor_costs_the_reference() {
    for direction in [Direction::Up, Direction::Down] {
        let (mut bench, fault, _) = break_down(Defect::Hall(255), direction);
        assert_eq!(fault, Some(Fault::Stall(Leg::One)), "it stands");
        bench.legs.one.break_down(Defect::None);
        bench.run(300);
        bench.acknowledge();
        bench.run(300);
        assert_eq!((bench.desk.height(), bench.stored()), (None, None), "steps are missing");
        bench.start(Movement::Home);
        bench.finish(60_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Arrived), None), "it finds it again");
    }
}

#[test]
fn a_dead_sensor_is_noticed_in_short_movements() {
    for time in [150, 200, 300, 400] {
        for direction in [Direction::Up, Direction::Down] {
            let mut bench = level(5_000);
            bench.legs.two.break_down(Defect::Hall(206));
            for _ in 0_u8..30 {
                bench.start(Movement::Toward(direction));
                bench.run(time);
                bench.command(Command::Stop);
                bench.run(700);
            }
            // Up to 20 steps of the good leg show nothing.
            let way = bench.legs.one.steps().abs_diff(5_000);
            assert!(bench.fault().is_some() || way <= 20, "{time} ms {direction:?}: {way} steps");
            let apart = bench.legs.one.steps().abs_diff(bench.legs.two.steps());
            assert!(apart < 520, "{time} ms {direction:?}: {apart} steps apart");
        }
    }
}

#[test]
fn short_movements_are_no_fault() {
    for time in [100, 200, 300] {
        let mut bench = level(5_000);
        for _ in 0_u8..40 {
            bench.start(Movement::Toward(Direction::Up));
            bench.run(time);
            bench.command(Command::Stop);
            bench.run(700);
        }
        assert_eq!(bench.fault(), None, "{time} ms");
    }
}

#[test]
fn taps_that_move_no_leg_are_no_fault() {
    for loads in [(120, 120), (120, 130), (120, 200), (200, 250)] {
        for time in [60, 100] {
            let mut bench = level(5_000);
            bench.legs.one.load(loads.0);
            bench.legs.two.load(loads.1);
            for _ in 0_u8..30 {
                bench.start(Movement::Toward(Direction::Up));
                bench.run(time);
                bench.command(Command::Stop);
                bench.run(500);
            }
            bench.start(Movement::Toward(Direction::Up));
            bench.run(1_500);
            assert_eq!(bench.fault(), None, "{loads:?} {time} ms");
        }
    }
}

#[test]
fn a_flash_that_works_again_is_used() {
    let mut bench = level(5_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_000);
    bench.has_flash = false;
    bench.command(Command::Stop);
    bench.run(1_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(2_000);
    assert_eq!((bench.fault(), bench.is_driven()), (Some(Fault::Storage), false), "the last note is missing");
    bench.has_flash = true;
    bench.acknowledge();
    bench.run(200);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_000);
    assert_eq!((bench.fault(), bench.is_driven()), (None, true), "it moves again");
}

#[test]
fn a_fault_ends_the_movement_that_waits() {
    let mut bench = level(5_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_500);
    bench.start(Movement::Toward(Direction::Down));
    bench.run(50);
    bench.legs.one.break_down(Defect::Short(Level::new(3_500)));
    bench.run(100);
    assert_eq!(bench.fault(), Some(Fault::Overcurrent(Leg::One)), "while the desk turns round");
    assert_eq!(bench.outcome(), Some(Outcome::Failed), "the new movement has an outcome");
}

#[test]
fn a_frozen_sensor_tilts_the_desk_only_a_little() {
    for direction in [Direction::Up, Direction::Down] {
        for load in [120, 450] {
            for byte in [206, 250, 175, 116] {
                let mut bench = level(5_000);
                bench.legs.one.load(load);
                bench.legs.two.load(load);
                bench.start(Movement::Toward(direction));
                bench.run(1_800);
                bench.legs.one.break_down(Defect::Hall(byte));
                bench.run(4_000);
                assert_eq!(bench.fault(), Some(Fault::Stall(Leg::One)), "{direction:?} {load} {byte}");
                let apart = bench.legs.one.steps().abs_diff(bench.legs.two.steps());
                assert!(apart < 260, "{direction:?} {load} {byte}: {apart} steps apart");
            }
        }
    }
}

#[test]
fn a_leg_that_moves_at_rest_is_a_fault() {
    // Time of a step in ms.
    for (time, fault) in [(3, Fault::Speed(Leg::One)), (10, Fault::Crooked)] {
        let mut bench = level(5_000);
        bench.run(1_000);
        for count in 1..400 {
            bench.legs.one = SimulatedLeg::new(5_000_i64.strict_sub(count));
            bench.run(time);
        }
        assert_eq!(bench.fault(), Some(fault), "a step in {time} ms");
    }
    let mut slow = level(5_000);
    for count in 1_i64..300 {
        slow.legs.one = SimulatedLeg::new(5_000_i64.strict_sub(count));
        slow.run(30);
    }
    assert_eq!(slow.fault(), None, "a desk that settles");
}

#[test]
fn a_stop_does_not_hide_a_frozen_sensor() {
    for time in [0, 50, 150, 300, 600] {
        let mut bench = level(4_000);
        bench.start(Movement::Toward(Direction::Up));
        bench.run(2_500);
        bench.legs.one.break_down(Defect::Hall(255));
        bench.finish(2_000);
        bench.run(time);
        bench.command(Command::Stop);
        bench.run(1_500);
        bench.legs.one.break_down(Defect::None);
        bench.run(300);
        let counted: i64 = bench.desk.reading().positions.one.get().into();
        let is_right = counted.abs_diff(bench.legs.one.steps()) <= 2;
        assert!(is_right || bench.desk.height().is_none(), "{time} ms: a wrong height");
        assert!(bench.stored().is_none() || is_right, "{time} ms: a wrong position in the flash");
    }
}
