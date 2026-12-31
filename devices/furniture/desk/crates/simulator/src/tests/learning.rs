use super::level;
use crate::bench::Bench;
use controller::PROFILE;
use deskshift_control::desk::Experience;
use deskshift_model::{
    command::{Command, Direction, Movement},
    legs::Legs,
    observation::{Lifetime, Outcome},
    settings::{Settings, Share},
    units::{Height, Steps},
};

/// Get the height of a position.
fn height(steps: i32) -> Height { PROFILE.scale.height(Legs::both(Steps::new(steps))) }

/// Go to a position, and get the outcome.
fn go(bench: &mut Bench, steps: i32) -> Option<Outcome> {
    bench.start(Movement::Go(height(steps)));
    bench.finish(40_000);
    let outcome = bench.outcome();
    bench.run(1_500);
    outcome
}

/// Create a desk whose motors have a reserve.
fn slow() -> Bench {
    let mut bench = level(1_000);
    bench.desk.set(Settings { speed: Share::new(60).unwrap_or_default(), ..Settings::default() });
    bench
}

/// Create such a desk at a position.
fn slow_at(steps: i32) -> Bench {
    let mut bench = slow();
    let _outcome = go(&mut bench, steps);
    bench
}

/// Create a desk that has gone up and down `ways` times.
fn trained(ways: u8) -> Bench {
    let mut bench = slow();
    for way in 0..ways {
        assert_eq!(go(&mut bench, 7_000), Some(Outcome::Arrived), "up {way}");
        assert_eq!(go(&mut bench, 1_000), Some(Outcome::Arrived), "down {way}");
        // The motors need no rest here.
        bench.command(Command::ForgetTime);
    }
    assert_eq!((bench.desk.lifetime().obstacles, bench.fault()), (0, None), "all of them were free");
    bench
}

/// Press harder and harder on a leg of a moving desk, and get the change of
/// its load until the desk notices it, `None` if it does not.
fn press(bench: &mut Bench, direction: Direction) -> Option<i64> {
    let target = if direction == Direction::Up { 7_000_i32 } else { 1_000_i32 };
    bench.start(Movement::Go(height(target)));
    bench.run(3_000);
    let sign = if direction == Direction::Up { 1 } else { -1 };
    for force in 1_i64..=300 {
        bench.legs.one.load(120_i64.strict_add(force.strict_mul(sign)));
        bench.run(20);
        if bench.outcome() != Some(Outcome::Running) {
            return (bench.outcome() == Some(Outcome::Obstacle)).then_some(force);
        }
    }
    None
}

#[test]
fn a_force_that_grows_slowly_is_noticed_after_free_ways() {
    for (direction, start) in [(Direction::Up, 1_000_i32), (Direction::Down, 7_000_i32)] {
        let mut before = slow();
        let _outcome = go(&mut before, start);
        let first = press(&mut before, direction);
        let mut bench = trained(4);
        let _again = go(&mut bench, start);
        let after = press(&mut bench, direction);
        assert!(after.is_some_and(|force| force < 200), "{direction:?}: {after:?}, before {first:?}");
        let is_better = first.is_none_or(|force| after.is_some_and(|known| known <= force));
        // Downwards the load helps the motors, so both notice it late.
        assert!(is_better, "{direction:?}: {after:?}, before {first:?}");
    }
}

#[test]
fn another_load_is_no_obstacle() {
    let mut bench = trained(4);
    for loads in [[150, 150], [220, 180], [60, 90], [120, 260], [0, 0], [120, 120]] {
        let [one, two] = loads;
        bench.legs.one.load(one);
        bench.legs.two.load(two);
        for way in 0_u8..2 {
            // The starts of the other load have to be learned again.
            let _start = go(&mut bench, 7_000);
            let _end = go(&mut bench, 1_000);
            bench.command(Command::ForgetTime);
            assert_eq!(bench.fault(), None, "{loads:?} {way}");
        }
    }
    let stops = bench.desk.lifetime().obstacles;
    assert!(stops <= 6, "at most once for each load: {stops}");
}

#[test]
fn it_learns_where_the_legs_come_to_rest() {
    let mut bench = level(1_000);
    let mut first = 0_u64;
    let mut last = 0_u64;
    for way in 0_u8..8 {
        for target in [4_000_i32, 1_500_i32] {
            assert_eq!(go(&mut bench, target), Some(Outcome::Arrived), "{way}");
            let goal = PROFILE.scale.position(height(target)).get();
            let off = bench.legs.one.steps().abs_diff(goal.into());
            if way == 0 {
                first = first.max(off);
            }
            if way >= 6 {
                last = last.max(off);
            }
        }
        bench.command(Command::ForgetTime);
    }
    assert!(last <= 3 && last < first, "{last} steps beside it, first {first}");
}

#[test]
fn the_user_can_clear_what_it_has_learned() {
    let mut bench = trained(4);
    assert!(bench.desk.experience().habits.iter().any(Option::is_some), "it has learned");
    bench.command(Command::ForgetLessons);
    assert_eq!(bench.desk.experience(), Experience::default(), "nothing is left for the flash");
    assert_eq!(go(&mut bench, 7_000), Some(Outcome::Arrived), "it still moves");
    assert_eq!(press(&mut bench, Direction::Down), press(&mut slow_at(7_000), Direction::Down), "as a new one");
}

#[test]
fn a_short_way_keeps_what_it_has_learned() {
    let mut bench = trained(4);
    let expected = press(&mut trained(4), Direction::Up);
    for steps in [1_100_i32, 1_400_i32, 1_000_i32] {
        let _outcome = go(&mut bench, steps);
    }
    assert_eq!(press(&mut bench, Direction::Up).map(|force| force < 150), Some(true), "as before: {expected:?}");
}

#[test]
fn a_reset_leaves_nothing() {
    let mut bench = trained(4);
    bench.start(Movement::Go(height(4_000)));
    bench.run(1_000);
    bench.command(Command::Wipe);
    bench.finish(20_000);
    bench.run(500);
    assert!(bench.stored().is_some(), "not while it moves");
    bench.command(Command::Wipe);
    bench.run(300);
    bench.restart();
    bench.run(200);
    assert_eq!(
        (bench.stored(), bench.desk.height(), bench.desk.experience()),
        (None, None, Experience::default()),
        "a new desk"
    );
    assert_eq!(bench.desk.lifetime(), Lifetime::default(), "no counts");
    bench.start(Movement::Home);
    bench.finish(60_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "it finds its reference");
}

#[test]
fn a_setting_does_not_end_the_comparison() {
    let mut bench = trained(4);
    let expected = press(&mut trained(4), Direction::Up);
    bench.start(Movement::Go(height(7_000)));
    bench.run(2_000);
    let settings = bench.desk.settings();
    bench.command(Command::Configure(Settings { lowest: Some(height(500)), ..settings }));
    bench.run(1_000);
    let mut noticed = None;
    for force in 1_i64..=300 {
        bench.legs.one.load(120_i64.strict_add(force));
        bench.run(20);
        if bench.outcome() != Some(Outcome::Running) {
            noticed = Some(force);
            break;
        }
    }
    assert_eq!((noticed, bench.outcome()), (expected, Some(Outcome::Obstacle)), "as without it");
}

#[test]
fn what_it_has_learned_outlasts_a_restart() {
    let mut bench = level(5_000);
    for place in [7_000_i32, 5_000_i32].into_iter().cycle().take(8) {
        assert_eq!(go(&mut bench, place), Some(Outcome::Arrived), "a free way");
    }
    let known = bench.desk.experience();
    assert!(known.models.iter().all(|legs| legs.all(|model| model.ways == 4)), "it knows the legs: {known:?}");
    bench.run(500);
    bench.restart();
    bench.run(200);
    assert_eq!(bench.desk.experience(), known, "the same");
    assert_eq!(go(&mut bench, 7_000_i32), Some(Outcome::Arrived), "and it goes on");
}
