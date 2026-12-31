use super::{level, mm};
use crate::bench::Bench;
use controller::PROFILE;
use deskshift_model::{
    command::{Command, Direction, Movement},
    legs::Legs,
    observation::{Activity, Outcome, Refusal},
};

#[test]
fn a_low_supply_stops_the_desk() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(3_000);
    bench.supply = 2_300;
    let time = bench.finish(1_000);
    assert_eq!(bench.outcome(), Some(Outcome::Withdrawn(Refusal::Supply)), "after {time} ms");
    assert!(time < 40, "{time} ms");
    bench.supply = 3_200;
    bench.run(1_000);
    bench.start(Movement::Toward(Direction::Up));
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::Supply)), "not up at once");
    bench.start(Movement::Go(mm(700)));
    bench.finish(20_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "but down");
    bench.run(121_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_000);
    assert_eq!(bench.outcome(), Some(Outcome::Running), "after 120 s");
}

#[test]
fn a_dip_at_the_start_is_tolerated() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(300);
    bench.supply = 2_350;
    bench.run(150);
    bench.supply = 3_200;
    bench.run(1_000);
    assert_eq!(bench.outcome(), Some(Outcome::Running), "it goes on");
}

#[test]
fn a_hot_desk_does_not_lift() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_000);
    bench.temperature = 3_000;
    bench.finish(3_000);
    assert_eq!(bench.outcome(), Some(Outcome::Withdrawn(Refusal::Hot)), "stopped");
    bench.run(1_000);
    bench.start(Movement::Toward(Direction::Up));
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::Hot)), "not up");
    bench.start(Movement::Go(mm(700)));
    bench.finish(20_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "but down");
    bench.temperature = 1_000;
    bench.run(4_000);
    bench.start(Movement::Toward(Direction::Up));
    assert_eq!(bench.outcome(), Some(Outcome::Running), "when it is cool again");
}

#[test]
fn motors_that_work_too_long_need_a_rest() {
    let mut bench = level(200);
    let mut time = 0_u32;
    let mut is_refused = false;
    for round in 0_u32..60 {
        bench.start(Movement::Toward(if round.is_multiple_of(2) { Direction::Up } else { Direction::Down }));
        time = time.strict_add(bench.finish(30_000));
        bench.run(300);
        is_refused = matches!(bench.outcome(), Some(Outcome::Withdrawn(Refusal::Hot) | Outcome::Refused(Refusal::Hot)));
        if is_refused {
            break;
        }
    }
    assert!(is_refused, "after {time} ms");
    assert!((110_000..142_000).contains(&time), "after 120 s of work: {time} ms");
}

#[test]
fn a_tolerated_dip_does_not_cancel_a_retreat() {
    for (place, direction) in [(5_500, Direction::Up), (4_400, Direction::Down)] {
        let mut bench = level(5_000);
        bench.legs.one.block(place, direction);
        bench.start(Movement::Toward(direction));
        bench.run(600);
        bench.supply = 2_350;
        let time = bench.finish(1_400);
        assert_eq!(bench.outcome(), Some(Outcome::Obstacle), "{direction:?}: after {time} ms");
        bench.run(200);
        assert_eq!(bench.desk.status(None).activity, Activity::BackingOff(direction.opposite()), "the other way");
    }
}

#[test]
fn a_tolerated_dip_does_not_end_the_search() {
    let mut bench = level(3_000);
    bench.start(Movement::Home);
    bench.run(500);
    bench.supply = 2_350;
    bench.run(1_300);
    bench.supply = 3_200;
    bench.finish(60_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "it finds the reference");
}

#[test]
fn a_stop_during_a_tolerated_dip_does_not_block_the_desk() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(600);
    bench.supply = 2_350;
    bench.run(150);
    bench.command(Command::Stop);
    bench.finish(1_000);
    bench.supply = 3_200;
    bench.run(1_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_000);
    assert_eq!(bench.outcome(), Some(Outcome::Running), "it lifts again");
}

#[test]
fn a_hot_desk_goes_down_while_it_still_stops() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(2_000);
    bench.temperature = 3_500;
    while !bench.desk.status(None).is_hot {
        bench.step();
    }
    bench.run(40);
    assert!(bench.is_driven(), "it slows down");
    bench.start(Movement::Toward(Direction::Down));
    bench.run(1_500);
    assert_eq!(bench.outcome(), Some(Outcome::Running), "down is possible");
    assert_eq!(bench.desk.status(None).activity, Activity::Moving(Direction::Down), "and it moves");
}

#[test]
fn another_dip_starts_the_rest_again() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(3_000);
    bench.supply = 2_300;
    bench.finish(1_000);
    bench.supply = 3_200;
    bench.run(80_000);
    bench.supply = 2_600;
    bench.run(100);
    bench.supply = 3_200;
    bench.run(100_000);
    bench.start(Movement::Toward(Direction::Up));
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::Supply)), "100 s after the second one");
    bench.run(21_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(1_000);
    assert_eq!(bench.outcome(), Some(Outcome::Running), "after 120 s");
}

#[test]
fn a_warm_desk_stays_awake_and_does_not_lift() {
    let mut bench = level(3_000);
    bench.temperature = 3_000;
    bench.run(4_000);
    bench.temperature = 2_000;
    bench.run(12_000);
    assert!(!bench.desk.is_unused(bench.now()), "it has to notice that it is cool");
    bench.start(Movement::Toward(Direction::Up));
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::Hot)), "between both limits");
    bench.temperature = 1_000;
    bench.run(15_000);
    assert!(bench.desk.is_unused(bench.now()), "cool again");
}

#[test]
fn motors_that_have_worked_long_lift_slowly() {
    let mut bench = level(200);
    let mut speeds = Vec::new();
    for round in 0_u32..6 {
        for direction in [Direction::Up, Direction::Down] {
            bench.start(Movement::Toward(direction));
            bench.run(8_000);
            if direction == Direction::Up {
                speeds.push(bench.desk.diagnosis(bench.now()).speeds.one.get());
            }
            bench.finish(30_000);
            assert_eq!(bench.outcome(), Some(Outcome::Arrived), "round {round}");
            bench.run(300);
        }
        if bench.desk.diagnosis(bench.now()).worked >= 75 {
            break;
        }
    }
    bench.start(Movement::Toward(Direction::Up));
    bench.run(8_000);
    let slow = bench.desk.diagnosis(bench.now()).speeds.one.get();
    assert!(speeds.first().is_some_and(|&fast| fast > 550_i32), "at first: {speeds:?}");
    assert!((430_i32..530_i32).contains(&slow), "after 75 s: {slow}");
}

#[test]
fn a_start_waits_for_the_supply() {
    let mut bench = level(3_000);
    bench.supply = 1_000;
    bench.run(50);
    bench.start(Movement::Toward(Direction::Down));
    bench.run(100);
    assert_eq!(bench.legs.one.steps(), 3_000, "not yet");
    bench.supply = 3_200;
    bench.run(1_000);
    assert_eq!(bench.outcome(), Some(Outcome::Running), "with the supply");
    assert!(bench.legs.one.steps() < 3_000, "down");
}

#[test]
fn a_start_without_a_supply_is_refused() {
    let mut bench = level(3_000);
    bench.supply = 1_000;
    bench.run(50);
    bench.start(Movement::Toward(Direction::Down));
    bench.finish(10_000);
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::Supply)), "no supply");
    assert_eq!((bench.legs.one.steps(), bench.fault()), (3_000, None), "it stays");
}

#[test]
fn the_time_of_the_motors_outlasts_a_restart() {
    let mut bench = level(200);
    for round in 0_u32..60 {
        bench.start(Movement::Toward(if round.is_multiple_of(2) { Direction::Up } else { Direction::Down }));
        bench.finish(30_000);
        bench.run(300);
        if matches!(bench.outcome(), Some(Outcome::Withdrawn(Refusal::Hot) | Outcome::Refused(Refusal::Hot))) {
            break;
        }
    }
    bench.run(1_000);
    bench.restart();
    bench.run(200);
    bench.start(Movement::Go(mm(1_250)));
    bench.run(500);
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::Hot)), "still hot");
    bench.run(1_201_000);
    bench.restart();
    bench.run(200);
    bench.start(Movement::Go(mm(1_250)));
    bench.finish(30_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "the flash knows that it is cool");
}

#[test]
fn a_start_waits_until_the_supply_has_risen() {
    // 30 V, as in the sleep.
    for (rise, moved) in [(Some(200), 200..500), (None, 500..900)] {
        let mut bench = level(3_000);
        bench.supply = 2_600;
        bench.run(50);
        bench.start(Movement::Toward(Direction::Up));
        let mut time = 0_u32;
        while bench.legs.one.steps() == 3_000 && time < 3_000 {
            if rise == Some(time) {
                bench.supply = 3_200;
            }
            bench.run(1);
            time = time.strict_add(1);
        }
        assert!(moved.contains(&time), "{rise:?}: it moves after {time} ms");
        assert_eq!(bench.fault(), None, "{rise:?}");
    }
}

#[test]
fn restarts_do_not_keep_the_time_of_the_motors() {
    let mut bench = level(200);
    for direction in [Direction::Up, Direction::Down] {
        bench.start(Movement::Toward(direction));
        bench.finish(30_000);
        bench.run(500);
    }
    let used = bench.desk.diagnosis(bench.now()).worked;
    assert!(used > 25, "{used} s");
    // Without a movement, but with a restart every 6 minutes.
    for _ in 0_u8..4 {
        bench.run(360_000);
        bench.restart();
        bench.run(200);
    }
    assert_eq!(bench.desk.diagnosis(bench.now()).worked, 0, "it is over");
}

#[test]
fn the_user_can_clear_the_time_of_the_motors() {
    let mut bench = level(200);
    for round in 0_u32..60 {
        bench.start(Movement::Toward(if round.is_multiple_of(2) { Direction::Up } else { Direction::Down }));
        bench.finish(30_000);
        bench.run(300);
        if bench.desk.status(None).is_hot {
            break;
        }
    }
    bench.start(Movement::Go(mm(700)));
    bench.finish(30_000);
    bench.run(500);
    assert!(bench.desk.status(None).is_hot, "it needs a rest");
    bench.command(Command::ForgetTime);
    assert!(!bench.desk.status(None).is_hot, "not any more");
    bench.run(500);
    bench.restart();
    bench.run(200);
    bench.start(Movement::Go(mm(900)));
    bench.finish(30_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "also after a restart");
}

#[test]
fn a_weak_supply_does_not_delay_the_retreat() {
    let mut bench = level(5_000);
    bench.start(Movement::Toward(Direction::Down));
    bench.run(2_500);
    let place = bench.legs.one.steps().strict_sub(100);
    bench.legs.one.block(place, Direction::Down);
    // Between the limits of a good and of a weak supply.
    bench.supply = 2_600;
    bench.finish(3_000);
    assert_eq!(bench.outcome(), Some(Outcome::Obstacle), "it is noticed");
    bench.run(300);
    assert!(bench.is_driven(), "it goes back at once");
}

#[test]
fn heat_does_not_end_a_retreat_or_the_search() {
    let mut bench = level(5_000);
    bench.legs.one.block(4_000, Direction::Down);
    bench.start(Movement::Toward(Direction::Down));
    bench.finish(30_000);
    bench.run(600);
    bench.temperature = 3_500;
    bench.run(5_000);
    assert!(bench.desk.status(None).is_hot, "it is hot");
    let way = bench.legs.one.steps().abs_diff(4_000);
    assert!((850..1_000).contains(&way), "the whole way back: {way}");
    let mut search = level(1_000);
    search.start(Movement::Home);
    search.run(1_500);
    search.temperature = 3_500;
    search.finish(60_000);
    assert_eq!((search.outcome(), search.fault()), (Some(Outcome::Arrived), None), "with a reference");
}

#[test]
fn a_desk_that_may_not_lift_gives_back_its_way_once() {
    for (temperature, reason) in [(3_500, Refusal::Hot), (0, Refusal::NotReady)] {
        for is_cooling in [false, true] {
            let mut bench = level(6_000);
            bench.legs.one.block(4_000, Direction::Down);
            bench.temperature = temperature;
            bench.run(3_000);
            bench.start(Movement::Toward(Direction::Down));
            while bench.legs.one.steps() > 4_003 {
                bench.step();
            }
            bench.command(Command::Stop);
            bench.run(2_000);
            let low = bench.legs.one.steps();
            assert!(low <= 4_003, "{reason:?}: it is at the obstacle: {low}");
            bench.start(Movement::Toward(Direction::Up));
            if is_cooling {
                bench.temperature = 480;
            }
            bench.finish(10_000);
            bench.run(300);
            assert_eq!((bench.outcome(), bench.fault()), (Some(Outcome::Withdrawn(reason)), None), "not to the end");
            let way = bench.legs.one.steps().strict_sub(low);
            assert!((850..=960).contains(&way), "{reason:?}: 60 mm: {way}");
            if !is_cooling {
                bench.start(Movement::Toward(Direction::Up));
                assert_eq!(bench.outcome(), Some(Outcome::Refused(reason)), "only once");
            }
        }
    }
}

#[test]
fn a_way_down_follows_the_loss_of_the_temperature() {
    let mut bench = level(3_000);
    bench.start(Movement::Toward(Direction::Up));
    bench.run(2_000);
    bench.temperature = 0;
    while bench.desk.diagnosis(bench.now()).wait.is_some() {
        bench.step();
    }
    bench.run(100);
    bench.start(Movement::Toward(Direction::Down));
    bench.finish(30_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "down is possible");
    bench.desk.pause();
    assert_eq!(bench.desk.diagnosis(bench.now()).wait, None, "also in the sleep");
    let mut lost = Bench::new(&PROFILE, Legs::both(5_000), None);
    lost.temperature = 0;
    lost.run(200);
    lost.start(Movement::Toward(Direction::Up));
    assert_eq!(lost.outcome(), Some(Outcome::Refused(Refusal::NotReady)), "no lift without a reference");
}

#[test]
fn an_open_line_of_the_thermistor_ends_lifting() {
    let mut bench = Bench::new(&PROFILE, Legs::both(5_000), Some(Legs::both(5_000_i32)));
    bench.temperature = 0;
    bench.run(200);
    bench.start(Movement::Toward(Direction::Up));
    bench.finish(5_000);
    assert_eq!(bench.outcome(), Some(Outcome::Refused(Refusal::NotReady)), "not up");
    bench.start(Movement::Toward(Direction::Down));
    bench.finish(30_000);
    assert_eq!(bench.outcome(), Some(Outcome::Arrived), "but down");
    let mut lifting = level(3_000);
    lifting.start(Movement::Toward(Direction::Up));
    lifting.run(1_000);
    lifting.temperature = 0;
    lifting.finish(5_000);
    assert_eq!(lifting.outcome(), Some(Outcome::Withdrawn(Refusal::NotReady)), "stopped");
}

#[test]
fn the_desk_tells_when_it_may_lift() {
    let mut bench = level(3_000);
    let wait = |known: &Bench| known.desk.diagnosis(known.now()).wait;
    assert_eq!(wait(&bench), Some(0), "now");
    bench.start(Movement::Toward(Direction::Up));
    bench.run(3_000);
    bench.supply = 2_300;
    bench.finish(1_000);
    bench.supply = 3_200;
    bench.run(20_000);
    let known = wait(&bench);
    assert!(known.is_some_and(|time| (95..=105).contains(&time)), "after the supply was weak: {known:?}");
    bench.temperature = 3_500;
    bench.run(4_000);
    assert_eq!(wait(&bench), None, "nobody knows when it is cool");
}
