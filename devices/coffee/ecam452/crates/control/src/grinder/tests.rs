use super::{Grinder, batch};
use crate::job::Clearance;
use alloc::vec::Vec;
use ecam_model::{
    demand::{Grind, Job, Order},
    report::Progress,
    settings::Grindings,
    time::Millis,
    units::Milligrams,
};

/// Get the time in tenths of a second for `dose` after `grindings`.
fn time(grindings: &Grindings, dose: u16) -> Option<u8> {
    batch(grindings, Milligrams::new(dose)).map(|planned| planned.time)
}

/// Run `grinder` for `steps` steps of 10 ms and get the steps it was on.
fn run(grinder: &mut Grinder, now: &mut Millis, steps: u32, order: Order<Grind>, clearance: Clearance) -> usize {
    (0..steps)
        .filter(|_| {
            *now = now.after(10);
            grinder.step(*now, Some(order), clearance)
        })
        .count()
}

/// Order `dose` as the job after `job`.
const fn order(job: Job, dose: u16) -> Order<Grind> {
    Order { job: job.next(), task: Grind::Dose(Milligrams::new(dose)) }
}

#[test]
fn the_time_follows_the_dose() {
    let grindings = Grindings::default();
    for (dose, tenths) in [(6_500, 38), (8_000, 47), (10_500, 61), (14_000, 82)] {
        assert_eq!(time(&grindings, dose), Some(tenths), "{dose} mg");
    }
    for (thickness, tenths) in [(30, 64), (60, 54)] {
        let learned = Grindings { thickness: [thickness; 2], ..grindings };
        assert_eq!(time(&learned, 10_500), Some(tenths), "after {thickness} edges");
    }
}

#[test]
fn each_grinding_has_the_target_of_its_own_dose() {
    let grindings = Grindings {
        doses:     [12_500, 6_500].map(Milligrams::new),
        rate:      242,
        thickness: [48, 30],
        times:     [54, 49],
    };
    assert_eq!(time(&grindings, 12_500), Some(53), "5.3 s");
}

#[test]
fn nothing_is_ground_without_a_dose() {
    assert_eq!(time(&Grindings::default(), 0), None, "no shortest time for no coffee");
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    let nothing = order(Job::default(), 0);
    assert_eq!(run(&mut grinder, &mut now, 100, nothing, Clearance::Free), 0, "never on");
    assert_eq!(grinder.progress(), Progress::Done(Job::default().next()), "finished");
}

#[test]
fn the_time_stays_within_its_limits() {
    for dose in [1, 100, 10_500, 11_401, 14_000, u16::MAX] {
        for thickness in [0, 1, 44, 255] {
            for tenths in [1, 62, 255] {
                for rate in [1, 180, u16::MAX] {
                    let grindings = Grindings {
                        doses: [Milligrams::new(dose); 2],
                        rate,
                        thickness: [thickness; 2],
                        times: [tenths; 2],
                    };
                    let found = time(&grindings, dose);
                    assert!(found.is_some_and(|value| value >= 10), "{dose} mg after {grindings:?}: {found:?}");
                }
            }
        }
    }
}

#[test]
fn broken_settings_are_replaced() {
    let good = Grindings::default();
    for broken in
        [Grindings { times: [0, 62], ..good }, Grindings { doses: [Milligrams::new(0); 2], ..good }, Grindings {
            rate: 0,
            ..good
        }]
    {
        assert_eq!(Grinder::new(broken).grindings(), good, "{broken:?}");
    }
}

#[test]
fn the_job_ends_after_the_run_out() {
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    let coffee = order(Job::default(), 10_500);
    assert_eq!(run(&mut grinder, &mut now, 640, coffee, Clearance::Free), 610, "6.1 s");
    assert!(grinder.is_busy(), "runs out");
    assert_eq!(grinder.progress(), Progress::Running(Job::default().next()), "not finished yet");
    run(&mut grinder, &mut now, 30, coffee, Clearance::Free);
    assert!(!grinder.is_busy(), "stands still");
    assert_eq!(grinder.progress(), Progress::Done(Job::default().next()), "finished");
}

#[test]
fn an_open_machine_stops_the_grinder_for_good() {
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    let coffee = order(Job::default(), 10_500);
    run(&mut grinder, &mut now, 100, coffee, Clearance::Free);
    assert_eq!(run(&mut grinder, &mut now, 1, coffee, Clearance::Refused), 0, "off at once");
    assert_eq!(run(&mut grinder, &mut now, 900, coffee, Clearance::Free), 0, "not resumed");
    assert_eq!(grinder.progress(), Progress::Idle, "stopped");
    grinder.learn(44);
    assert_eq!(grinder.grindings(), Grindings::default(), "nothing to learn from half a dose");
}

#[test]
fn an_interrupted_dose_can_be_finished() {
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    let coffee = order(Job::default(), 10_500);
    let rest = |job: Order<Grind>| Order { job: job.job.next(), task: Grind::Resume };
    run(&mut grinder, &mut now, 100, coffee, Clearance::Free);
    run(&mut grinder, &mut now, 100, coffee, Clearance::Refused);
    let second = rest(coffee);
    assert_eq!(run(&mut grinder, &mut now, 200, second, Clearance::Free), 200, "it goes on");
    run(&mut grinder, &mut now, 100, second, Clearance::Refused);
    let third = rest(second);
    assert_eq!(run(&mut grinder, &mut now, 900, third, Clearance::Free), 310, "6.1 s in total");
    assert_eq!(grinder.progress(), Progress::Done(third.job), "finished");
    grinder.learn(30);
    assert_eq!(grinder.grindings(), Grindings::default(), "three starts teach nothing");
    let fourth = rest(third);
    assert_eq!(run(&mut grinder, &mut now, 100, fourth, Clearance::Free), 0, "nothing is left");
    assert_eq!(grinder.progress(), Progress::Done(fourth.job), "finished at once");
}

#[test]
fn the_thickness_is_learned_once() {
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    run(&mut grinder, &mut now, 700, order(Job::default(), 10_500), Clearance::Free);
    grinder.learn(38);
    let learned = grinder.grindings();
    assert_eq!(learned.thickness, [38, 44], "the newest first");
    assert_eq!(learned.times, [61, 62], "with its time");
    grinder.learn(60);
    assert_eq!(grinder.grindings(), learned, "no new grinding");
}

#[test]
fn implausible_thicknesses_are_not_learned() {
    let start = Grindings { thickness: [40; 2], ..Grindings::default() };
    let mut grinder = Grinder::new(start);
    let mut now = Millis::START;
    run(&mut grinder, &mut now, 900, order(Job::default(), 10_500), Clearance::Free);
    grinder.learn(9);
    assert_eq!(grinder.grindings(), start, "no beans");
    run(&mut grinder, &mut now, 900, order(Job::default().next(), 10_500), Clearance::Free);
    grinder.learn(91);
    assert_eq!(grinder.grindings(), Grindings::default(), "too much coffee resets the values");
}

#[test]
fn learning_finds_the_target() {
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    let mut job = Job::default();
    // A grinder with 0.5 edges per 0.1 s instead of 0.7.
    let mut thickness = 0_u16;
    for _ in 0_i32..30_i32 {
        let on = run(&mut grinder, &mut now, 1_500, order(job, 10_500), Clearance::Free);
        job = job.next();
        thickness = on.strict_div(20).saturating_cast();
        grinder.learn(thickness);
    }
    assert!((38..=50).contains(&thickness), "44 edges are the target: {thickness}");
}

/// Grind `doses` with 0.7 edges per 0.1 s, but get `short` edges from the
/// second one, and get all thicknesses.
fn grind(doses: &[u16], short: Option<u16>) -> Vec<u16> {
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    let mut job = Job::default();
    let mut found = Vec::new();
    for (number, &dose) in doses.iter().enumerate() {
        let on = run(&mut grinder, &mut now, 1_500, order(job, dose), Clearance::Free);
        job = job.next();
        let usual = on.strict_mul(7).strict_div(100).saturating_cast();
        let thickness = short.filter(|_| number == 1).unwrap_or(usual);
        grinder.learn(thickness);
        found.push(thickness);
    }
    found
}

#[test]
fn doses_that_alternate_keep_their_size() {
    let found = grind(&[8_000, 10_500].repeat(20), None);
    for &[small, usual] in found.as_chunks().0 {
        assert!((30..=36).contains(&small), "33 edges are 8 g: {found:?}");
        assert!((41..=47).contains(&usual), "44 edges are 10.5 g: {found:?}");
    }
}

#[test]
fn beans_that_run_out_do_not_make_the_next_doses_larger() {
    for short in [12, 20, 34, 40, 42, 46] {
        let found = grind(&[12_500; 8], Some(short));
        let most = found.iter().max().copied().unwrap_or(0);
        assert!(most <= 62, "52 edges are 12.5 g, at most a fifth more after {short} edges: {found:?}");
    }
}

#[test]
fn beans_that_stay_thin_are_learned() {
    let mut grinder = Grinder::default();
    let mut now = Millis::START;
    for (number, is_learned) in [(1_u8, false), (2, true)] {
        let mut job = Job::default();
        (0..number).for_each(|_| job = job.next());
        run(&mut grinder, &mut now, 1_500, order(job, 10_500), Clearance::Free);
        grinder.learn(20);
        assert_eq!(grinder.grindings() != Grindings::default(), is_learned, "grinding {number}");
    }
}

#[test]
fn a_test_runs_for_its_time_and_teaches_nothing() {
    for (time, steps) in [(0, 100), (2_000, 200), (u16::MAX, 2_550)] {
        let mut grinder = Grinder::default();
        let mut now = Millis::START;
        let test = Order { job: Job::default().next(), task: Grind::Time(time) };
        assert_eq!(run(&mut grinder, &mut now, 7_000, test, Clearance::Free), steps, "{time} ms");
        assert_eq!(grinder.progress(), Progress::Done(test.job), "finished");
        grinder.learn(30);
        assert_eq!(grinder.grindings(), Grindings::default(), "no dose");
    }
}
