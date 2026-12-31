use super::level;
use crate::bench::Bench;
use controller::PROFILE;
use deskshift_model::{
    command::{Command, Direction, Movement},
    legs::Legs,
    observation::{Activity, Outcome},
    settings::{Lock, Sensitivity, Settings},
    units::Steps,
};

#[test]
fn it_backs_off_from_an_obstacle() {
    for sensitivity in [Sensitivity::High, Sensitivity::Medium, Sensitivity::Low] {
        for (direction, place) in [(Direction::Up, 6_500), (Direction::Down, 3_500)] {
            let mut bench = level(5_000);
            bench.desk.set(Settings { sensitivity, ..Settings::default() });
            bench.legs.one.block(place, direction);
            bench.start(Movement::Toward(direction));
            bench.finish(10_000);
            assert_eq!(
                (bench.outcome(), bench.fault()),
                (Some(Outcome::Obstacle), None),
                "{sensitivity:?} {direction:?}"
            );
            let depth = bench.legs.one.steps().abs_diff(place);
            assert!(depth < 40, "{sensitivity:?} {direction:?}: {depth} steps deep");
            bench.run(200);
            assert_eq!(bench.desk.status(None).activity, Activity::BackingOff(direction.opposite()), "the other way");
            bench.run(4_000);
            let way = bench.legs.one.steps().abs_diff(place);
            assert!((850..1_000).contains(&way), "{sensitivity:?} {direction:?}: {way} steps away");
            assert_eq!(bench.desk.status(None).activity, Activity::Resting, "and rests");
            assert_eq!(bench.desk.lifetime().obstacles, 1, "counted");
        }
    }
}

#[test]
fn a_stop_ends_the_retreat() {
    let mut bench = level(5_000);
    bench.legs.one.block(6_500, Direction::Up);
    bench.start(Movement::Toward(Direction::Up));
    bench.finish(10_000);
    bench.run(400);
    assert!(bench.is_driven(), "it backs off");
    bench.command(Command::Stop);
    bench.run(500);
    assert!(!bench.is_driven(), "stopped");
}

#[test]
fn a_free_desk_sees_no_obstacle() {
    for sensitivity in [Sensitivity::High, Sensitivity::Low] {
        for (start, direction) in [(200_i32, Direction::Up), (9_900_i32, Direction::Down)] {
            let mut bench = level(start);
            bench.desk.set(Settings { sensitivity, ..Settings::default() });
            bench.start(Movement::Toward(direction));
            bench.finish(30_000);
            assert_eq!(bench.outcome(), Some(Outcome::Arrived), "{sensitivity:?} {direction:?}");
        }
    }
}

#[test]
fn a_stop_is_not_followed_by_a_retreat() {
    let locked = Settings { lock: Lock::Locked, ..Settings::default() };
    for command in [Command::Stop, Command::Configure(locked)] {
        for place in (5_700..5_900).step_by(5) {
            let mut bench = level(5_000);
            bench.legs.one.block(place, Direction::Up);
            bench.start(Movement::Toward(Direction::Up));
            bench.run(1_800);
            if bench.outcome() != Some(Outcome::Running) {
                continue;
            }
            bench.command(command);
            for _ in 0_u8..150 {
                bench.run(20);
                let activity = bench.desk.status(None).activity;
                assert!(!matches!(activity, Activity::BackingOff(_)), "{command:?} at {place}");
            }
        }
    }
}

#[test]
fn a_retreat_stays_in_the_range_of_the_user() {
    let mut bench = level(5_000);
    let highest = PROFILE.scale.height(Legs::both(Steps::new(5_100)));
    bench.desk.set(Settings { highest: Some(highest), ..Settings::default() });
    bench.legs.one.block(4_300, Direction::Down);
    bench.start(Movement::Toward(Direction::Down));
    bench.finish(10_000);
    assert_eq!(bench.outcome(), Some(Outcome::Obstacle), "it is in the way");
    bench.run(5_000);
    let place = bench.legs.two.steps();
    assert!((5_050..=5_115).contains(&place), "{place}");
}

#[test]
fn a_stop_after_a_lost_renewal_counts() {
    let locked = Settings { lock: Lock::Locked, ..Settings::default() };
    for command in [Command::Stop, Command::Configure(locked)] {
        for place in (5_600..6_100).step_by(10) {
            let mut bench = level(5_000);
            bench.legs.one.block(place, Direction::Up);
            bench.start(Movement::Toward(Direction::Up));
            bench.run(1_500);
            bench.is_renewed = false;
            bench.run(560);
            if bench.outcome() != Some(Outcome::Running) {
                continue;
            }
            bench.command(command);
            for _ in 0_u8..100 {
                bench.run(20);
                let activity = bench.desk.status(None).activity;
                assert!(!matches!(activity, Activity::BackingOff(_)), "{command:?} at {place}");
            }
        }
    }
}

#[test]
fn an_obstacle_just_before_the_height_is_noticed() {
    for (direction, goal) in [(Direction::Up, 7_000_i32), (Direction::Down, 3_000_i32)] {
        for ahead in [150_u32, 300, 500] {
            let mut bench = level(5_000);
            let place = i64::from(Steps::new(goal).onward(direction.opposite(), ahead).get());
            bench.legs.one.block(place, direction);
            bench.start(Movement::Go(PROFILE.scale.height(Legs::both(Steps::new(goal)))));
            bench.finish(20_000);
            assert_eq!(bench.outcome(), Some(Outcome::Obstacle), "{direction:?} {ahead}: {:?}", bench.fault());
            let depth = bench.legs.one.steps().abs_diff(place);
            assert!(depth < 40, "{direction:?} {ahead}: {depth} steps deep");
        }
    }
}

/// Teach a desk at `steps` what its free starts look like.
fn learned(steps: i32, direction: Direction) -> Bench {
    let mut bench = level(steps);
    for _ in 0_u8..4 {
        bench.start(Movement::Toward(direction));
        bench.run(2_000);
        bench.command(Command::Stop);
        bench.run(1_500);
        let back = PROFILE.scale.height(Legs::both(Steps::new(steps)));
        bench.start(Movement::Go(back));
        bench.finish(20_000);
        bench.run(500);
        assert_eq!((bench.fault(), bench.desk.lifetime().obstacles), (None, 0), "free");
    }
    bench
}

#[test]
fn an_obstacle_right_at_the_start_is_noticed() {
    for (direction, sign) in [(Direction::Up, 1), (Direction::Down, -1)] {
        for ahead in [20_i64, 60, 120, 200, 300] {
            let mut bench = learned(5_000, direction);
            let start = bench.legs.one.steps();
            let place = start.strict_add(ahead.strict_mul(sign));
            bench.legs.one.block(place, direction);
            bench.start(Movement::Toward(direction));
            bench.finish(5_000);
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{direction:?} {ahead}");
            let depth = bench.legs.one.steps().abs_diff(place);
            assert!(depth < 40, "{direction:?} {ahead}: {depth} steps deep");
            bench.run(300);
            let activity = bench.desk.status(None).activity;
            assert_eq!(activity, Activity::BackingOff(direction.opposite()), "{direction:?} {ahead}");
        }
    }
}

#[test]
fn another_load_stops_the_desk_at_most_once() {
    let mut bench = learned(5_000, Direction::Up);
    bench.legs.one.load(350);
    bench.legs.two.load(350);
    let mut stops = 0_u8;
    for _ in 0_u8..5 {
        bench.start(Movement::Toward(Direction::Up));
        bench.run(2_500);
        stops = stops.strict_add(u8::from(bench.outcome() == Some(Outcome::Obstacle)));
        bench.command(Command::Stop);
        bench.run(5_000);
    }
    assert!(stops <= 1, "{stops} times");
    assert_eq!(bench.fault(), None, "no fault");
}

#[test]
fn the_free_starts_outlast_a_restart() {
    for (direction, sign) in [(Direction::Up, 1), (Direction::Down, -1)] {
        let mut bench = learned(5_000, direction);
        bench.restart();
        bench.run(200);
        let place = bench.legs.one.steps().strict_add(120_i64.strict_mul(sign));
        bench.legs.one.block(place, direction);
        bench.start(Movement::Toward(direction));
        bench.finish(5_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{direction:?}");
        assert!(bench.legs.one.steps().abs_diff(place) < 40, "{direction:?}: at once");
    }
}

#[test]
fn a_disproved_start_does_not_come_back_with_a_restart() {
    let mut bench = learned(5_000, Direction::Up);
    bench.legs.one.load(350);
    bench.legs.two.load(350);
    let mut stops = 0_u8;
    for round in 0_u8..9 {
        bench.start(Movement::Toward(Direction::Up));
        bench.run(2_500);
        stops = stops.strict_add(u8::from(bench.outcome() == Some(Outcome::Obstacle)));
        bench.command(Command::Stop);
        bench.run(5_000);
        bench.start(Movement::Go(PROFILE.scale.height(Legs::both(Steps::new(5_000)))));
        bench.finish(20_000);
        bench.run(500);
        if round.is_multiple_of(2) {
            bench.restart();
            bench.run(200);
        }
    }
    assert!(stops <= 1, "{stops} times");
}

#[test]
fn a_start_that_the_user_ends_teaches_nothing() {
    for time in (700_u32..1_200).step_by(20) {
        let mut bench = level(3_000);
        let mut go = |ahead: Option<i64>, wait: u32| {
            let start = bench.legs.one.steps();
            bench.legs.one.block(ahead.map_or(20_000, |way| start.strict_add(way)), Direction::Up);
            bench.start(Movement::Toward(Direction::Up));
            bench.run(wait);
            bench.command(Command::Stop);
            bench.run(1_500);
            let end = (bench.outcome(), bench.fault());
            bench.legs.one.block(20_000, Direction::Up);
            bench.acknowledge();
            bench.run(3_000);
            end
        };
        let _first = go(None, 2_000);
        let _second = go(None, 2_000);
        let _third = go(None, 2_000);
        let cut = go(Some(200), time);
        if cut != (Some(Outcome::Stopped), None) {
            // The desk has noticed it.
            continue;
        }
        for _ in 0_u8..2 {
            let _free = go(None, 2_000);
        }
        assert_eq!(go(Some(60), 3_000), (Some(Outcome::Obstacle), None), "after a stop after {time} ms");
    }
}

#[test]
fn an_obstacle_does_not_make_the_next_start_blind() {
    for (direction, sign) in [(Direction::Up, 1), (Direction::Down, -1)] {
        let mut bench = learned(5_000, direction);
        for ahead in [1_500_i64, 60] {
            let place = bench.legs.one.steps().strict_add(ahead.strict_mul(sign));
            bench.legs.one.block(place, direction);
            bench.start(Movement::Toward(direction));
            bench.finish(20_000);
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{direction:?} {ahead}");
            bench.run(6_000);
        }
    }
}

#[test]
fn short_ways_are_no_lessons_for_long_ones() {
    let mut bench = learned(5_000, Direction::Up);
    let forces = |desk: &Bench| desk.desk.experience().habits.map(|habit| habit.map(|known| known.seen));
    let expected = forces(&bench);
    for _ in 0_u8..4 {
        bench.start(Movement::Shift(150));
        bench.finish(10_000);
        bench.run(500);
        assert_eq!(bench.outcome(), Some(Outcome::Arrived), "a short way");
    }
    assert_eq!(forces(&bench), expected, "it still knows the long ones");
}

#[test]
fn a_heavy_desk_learns_its_starts_too() {
    for load in [250, 300, 350] {
        let mut bench = level(1_000);
        bench.legs.one.load(load);
        bench.legs.two.load(load);
        for _ in 0_u8..5 {
            bench.start(Movement::Toward(Direction::Up));
            bench.run(4_000);
            bench.command(Command::Stop);
            bench.run(1_500);
        }
        let [_, up] = bench.desk.experience().habits;
        assert!(up.is_some(), "load {load}: {:?}", bench.fault());
    }
}

#[test]
fn a_short_way_onto_an_obstacle_is_no_fault() {
    for (direction, sign) in [(Direction::Down, -1_i16), (Direction::Up, 1_i16)] {
        for depth in [20_i64, 50, 80, 100, 130] {
            for load in [60, 120] {
                let mut bench = level(5_000);
                bench.legs.one.load(load);
                let place = 5_000_i64.strict_add(depth.strict_mul(sign.into()));
                bench.legs.one.block(place, direction);
                bench.start(Movement::Shift(sign.strict_mul(100)));
                bench.finish(5_000);
                bench.run(4_000);
                let name = format!("{direction:?} {depth} {load}");
                assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{name}");
                let way = bench.legs.one.steps().abs_diff(place);
                assert!((850..1_000).contains(&way), "{name}: {way} steps away");
                assert!(bench.desk.height().is_some(), "{name}: it knows its height");
            }
        }
    }
}

#[test]
fn a_heavy_leg_gets_off_an_obstacle() {
    for loads in [(500, 0), (450, 0), (350, 120), (120, 350)] {
        let mut bench = level(5_000);
        bench.legs.one.load(loads.0);
        bench.legs.two.load(loads.1);
        bench.legs.one.block(4_400, Direction::Down);
        bench.start(Movement::Toward(Direction::Down));
        bench.finish(20_000);
        bench.run(8_000);
        assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{loads:?}");
        assert!(bench.legs.one.steps() > 5_000, "{loads:?}: {} steps", bench.legs.one.steps());
        assert!(bench.desk.height().is_some(), "{loads:?}: it knows its height");
    }
}

#[test]
fn a_known_desk_gets_off_an_obstacle_early_in_a_way() {
    for direction in [Direction::Up, Direction::Down] {
        for depth in [200, 300, 400] {
            let mut bench = level(5_000);
            for _ in 0_u8..4 {
                for place in [7_500_i32, 5_000_i32, 2_500_i32, 5_000_i32] {
                    bench.start(Movement::Go(PROFILE.scale.height(Legs::both(Steps::new(place)))));
                    bench.finish(20_000);
                    bench.run(300);
                    bench.command(Command::ForgetTime);
                }
            }
            let from = bench.legs.one.steps();
            let place = if direction == Direction::Up { from.strict_add(depth) } else { from.strict_sub(depth) };
            bench.legs.one.block(place, direction);
            bench.start(Movement::Toward(direction));
            bench.finish(20_000);
            bench.run(5_000);
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Obstacle), None), "{direction:?} {depth}");
            let way = bench.legs.one.steps().abs_diff(place);
            assert!((850..1_000).contains(&way), "{direction:?} {depth}: {way} steps away");
        }
    }
}
