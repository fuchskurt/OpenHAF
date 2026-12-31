use super::{Pump, Seen};
use crate::{job::Clearance, rhythm::Rhythm};
use ecam_model::{
    demand::{Amount, Job, Order, Pattern, Water},
    fault::Fault,
    observation::{Accessory, Inputs},
    report::Progress,
    settings::Contents,
    time::Millis,
    units::Millilitres,
};

/// Tank between both levels.
const WET: Inputs = Inputs {
    accessory:    Accessory::None,
    codes:        [true; 4],
    container:    true,
    home:         false,
    is_clicked:   false,
    is_full_sure: true,
    is_low_sure:  true,
    is_water_low: false,
    key:          false,
    pb12:         true,
    pressed:      false,
    tank:         true,
};
/// Tank with a low level.
const LOW: Inputs = Inputs { is_water_low: true, ..WET };
/// Machine with water and nothing in the way.
const FREE: (Clearance, &Inputs) = (Clearance::Free, &WET);
/// The same with a low level.
const SCARCE: (Clearance, &Inputs) = (Clearance::Free, &LOW);
/// Open machine.
const OPEN: (Clearance, &Inputs) = (Clearance::Refused, &WET);
/// Spacing of pulses that never come.
const DRY: u32 = u32::MAX;

/// Pump with a tank and a flow meter.
struct Bench {
    /// Pulses of the flow meter.
    count: u32,
    /// Last job.
    job:   Job,
    /// Time.
    now:   Millis,
    /// Pump.
    pump:  Pump,
    /// Content of the current job.
    task:  Option<Water>,
    /// Steps.
    ticks: u32,
}

impl Bench {
    /// Create a pump at rest.
    fn new() -> Self {
        Self {
            count: u32::MAX,
            job:   Job::default(),
            now:   Millis::START,
            pump:  Pump::new(Contents::default()),
            task:  None,
            ticks: 0,
        }
    }

    /// Demand a new job.
    const fn order(&mut self, pattern: Pattern, amount: Amount) {
        self.job = self.job.next();
        self.task = Some(Water { amount, pattern });
    }

    /// Run for up to `steps` steps of 10 ms with a pulse every `spacing`
    /// steps and get the steps with the pump on.
    fn run(&mut self, steps: u32, spacing: u32, (clearance, inputs): (Clearance, &Inputs)) -> u32 {
        let mut on = 0_u32;
        for _ in 0..steps {
            self.now = self.now.after(10);
            self.ticks = self.ticks.strict_add(1);
            self.count = self.count.wrapping_add((self.ticks.strict_rem(spacing) == 0).into());
            let order = self.task.map(|task| Order { job: self.job, task });
            let seen = Seen { clearance, count: self.count, half_wave: Some(10_000), inputs };
            let pattern = self.pump.step(self.now, order, seen).map(|(running, _)| running);
            assert!(pattern.is_none() || pattern == self.task.map(|task| task.pattern), "its own pattern");
            on = on.strict_add(pattern.is_some().into());
        }
        on
    }
}

#[test]
fn a_volume_ends_with_its_last_pulse() {
    let mut bench = Bench::new();
    bench.order(Pattern::Full, Amount::Volume(Millilitres::new(40)));
    let on = bench.run(2_000, 5, FREE);
    assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
    assert_eq!(bench.pump.dispensed(), Millilitres::new(40), "40 ml");
    assert!((420..=430).contains(&on), "85 pulses of 50 ms: {on} steps");
}

#[test]
fn a_time_ends_by_the_clock() {
    let mut bench = Bench::new();
    bench.order(Pattern::SteamStart, Amount::Time(500));
    assert_eq!(bench.run(200, DRY, FREE), 50, "500 ms");
    assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
}

#[test]
fn a_job_without_water_is_done_at_once() {
    let mut bench = Bench::new();
    for amount in [Amount::Time(0), Amount::Volume(Millilitres::ZERO)] {
        bench.order(Pattern::Full, amount);
        assert_eq!(bench.run(100, 5, FREE), 0, "never on for {amount:?}");
        assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
    }
}

#[test]
fn a_dry_pump_stops_after_the_window_of_its_pattern() {
    for pattern in [
        Pattern::Chill,
        Pattern::Clean,
        Pattern::Cold,
        Pattern::ColdRinse,
        Pattern::Cool,
        Pattern::Descale,
        Pattern::Direct,
        Pattern::Fill,
        Pattern::Filter,
        Pattern::Full,
        Pattern::Pot,
        Pattern::Rinse,
        Pattern::Soak,
        Pattern::Steam,
        Pattern::SteamStart,
        Pattern::Tea,
        Pattern::Trickle,
        Pattern::Water,
        Pattern::WeakTea,
    ] {
        let mut bench = Bench::new();
        bench.order(pattern, Amount::Volume(Millilitres::new(40)));
        let steps = bench.run(1_000, DRY, FREE);
        let window = Rhythm::new(pattern, None).check.map_or(0, |check| check.window);
        assert_eq!(steps, window.strict_add(9).strict_div(10), "{pattern:?} without flow");
        assert_eq!(bench.pump.progress(), Progress::Failed(bench.job, Fault::NoFlow), "no flow");
        assert_eq!(bench.pump.pattern(), None, "off");
    }
}

#[test]
fn a_flow_that_ends_is_noticed() {
    let mut bench = Bench::new();
    bench.order(Pattern::Water, Amount::Volume(Millilitres::new(500)));
    assert_eq!(bench.run(1_000, 10, FREE), 1_000, "water flows");
    let steps = bench.run(1_000, DRY, FREE);
    assert!(steps <= 400, "two windows at most: {steps}");
    assert_eq!(bench.pump.progress(), Progress::Failed(bench.job, Fault::NoFlow), "no flow");
}

#[test]
fn a_stopped_job_goes_on_with_a_new_one() {
    for (amount, first, rest) in [(Amount::Volume(Millilitres::new(40)), 200, 225), (Amount::Time(5_000), 200, 300)] {
        let mut bench = Bench::new();
        bench.order(Pattern::Full, amount);
        assert_eq!(bench.run(first, 5, FREE), first, "{amount:?} begins");
        let pulses = bench.pump.pulses();
        bench.task = None;
        assert_eq!(bench.run(700, 5, FREE), 0, "a pause");
        assert_eq!(bench.pump.pulses(), pulses, "it counts nothing");
        bench.order(Pattern::Full, Amount::Resume);
        let steps = bench.run(1_000, 5, FREE);
        assert!(steps.abs_diff(rest) <= 5, "{amount:?}: the rest took {steps} steps");
        assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
    }
    let mut bench = Bench::new();
    bench.order(Pattern::Full, Amount::Resume);
    assert_eq!(bench.run(10, 5, FREE), 0, "nothing to go on with");
    assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
}

#[test]
fn a_dry_job_can_go_on_after_a_retry() {
    let mut bench = Bench::new();
    bench.order(Pattern::Full, Amount::Volume(Millilitres::new(40)));
    bench.run(100, 5, FREE);
    bench.run(1_000, DRY, FREE);
    assert_eq!(bench.pump.progress(), Progress::Failed(bench.job, Fault::NoFlow), "no flow");
    let before = bench.pump.pulses();
    assert!((19..=21).contains(&before), "it knows its pulses: {before}");
    bench.order(Pattern::Full, Amount::Resume);
    bench.run(1_000, 5, FREE);
    assert_eq!((bench.pump.progress(), bench.pump.pulses()), (Progress::Done(bench.job), 85), "all of it");
}

#[test]
fn an_open_machine_ends_the_job_for_good() {
    let mut bench = Bench::new();
    bench.order(Pattern::Full, Amount::Volume(Millilitres::new(40)));
    assert_eq!(bench.run(100, 5, FREE), 100, "pumps");
    assert_eq!(bench.run(1, 5, OPEN), 0, "off at once");
    assert_eq!(bench.run(500, 5, FREE), 0, "off after it is closed");
    assert_eq!(bench.pump.progress(), Progress::Idle, "stopped");
    bench.order(Pattern::Full, Amount::Volume(Millilitres::new(40)));
    assert!(bench.run(500, 5, FREE) > 0, "a new job runs");
}

#[test]
fn the_reserve_counts_over_all_jobs() {
    let mut bench = Bench::new();
    let low = SCARCE;
    for _ in 0_i32..3_i32 {
        bench.order(Pattern::Full, Amount::Volume(Millilitres::new(50)));
        assert!(bench.run(1_000, 5, low) > 0, "within the reserve");
        assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
    }
    bench.order(Pattern::Full, Amount::Volume(Millilitres::new(50)));
    bench.run(1_000, 5, low);
    assert_eq!(bench.pump.progress(), Progress::Failed(bench.job, Fault::TankEmpty), "the tank is empty");
    assert_eq!(bench.pump.dispensed(), Millilitres::new(13), "160 ml altogether");
    bench.order(Pattern::Full, Amount::Volume(Millilitres::new(50)));
    assert_eq!(bench.run(100, 5, low), 0, "nothing is left");
    bench.order(Pattern::Full, Amount::Volume(Millilitres::new(50)));
    bench.run(1_000, 5, FREE);
    assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "after refilling");
}

#[test]
fn a_new_job_replaces_the_last_one() {
    let mut bench = Bench::new();
    bench.order(Pattern::SteamStart, Amount::Time(500));
    bench.run(20, 5, FREE);
    bench.order(Pattern::Steam, Amount::Time(1_000));
    assert_eq!(bench.run(300, 5, FREE), 100, "the time of the new job");
    assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
}

#[test]
fn without_a_demand_the_pump_is_off() {
    let mut bench = Bench::new();
    bench.order(Pattern::Full, Amount::Time(5_000));
    bench.run(20, 5, FREE);
    let task = bench.task.take();
    assert_eq!(bench.run(10, 5, FREE), 0, "nothing demanded");
    bench.task = task;
    assert_eq!(bench.run(10, 5, FREE), 0, "the same job does not resume");
}

#[test]
fn a_litre_of_hot_water_is_possible() {
    let mut bench = Bench::new();
    bench.order(Pattern::Water, Amount::Volume(Millilitres::new(1_000)));
    // 8/21 ml every 0.17 s are 2.2 ml/s.
    let steps = bench.run(60_000, 17, FREE);
    assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished after {steps} steps");
    assert_eq!(bench.pump.dispensed(), Millilitres::new(1_000), "all of it");
}

#[test]
fn a_slow_job_goes_on_while_water_flows() {
    let mut bench = Bench::new();
    bench.order(Pattern::Trickle, Amount::Volume(Millilitres::new(500)));
    assert!(bench.run(200_000, 50, FREE) > 100_000, "without a pause");
    assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
}

#[test]
fn the_rest_of_the_tank_is_no_fault() {
    let low = SCARCE;
    for (pattern, reserve) in [(Pattern::Full, 160), (Pattern::Trickle, 360)] {
        let mut bench = Bench::new();
        bench.order(pattern, Amount::Rest);
        assert_eq!(bench.run(2_000, 20, FREE), 2_000, "the level is not low yet");
        let before = bench.pump.dispensed();
        bench.run(60_000, 20, low);
        assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "{pattern:?} finished");
        let rest = bench.pump.dispensed().saturating_sub(before).get();
        assert!(rest.abs_diff(reserve) <= 1, "{pattern:?}: {rest} ml");
        bench.order(pattern, Amount::Rest);
        assert_eq!(bench.run(100, 20, low), 0, "nothing is left");
        assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished at once");
    }
    let mut dry = Bench::new();
    dry.order(Pattern::Full, Amount::Rest);
    dry.run(1_000, DRY, low);
    assert_eq!(dry.pump.progress(), Progress::Failed(dry.job, Fault::NoFlow), "a pump without water is one");
}

#[test]
fn only_the_low_level_ends_the_rest() {
    let mut bench = Bench::new();
    bench.order(Pattern::Full, Amount::Rest);
    bench.run(60_000, 10, FREE);
    assert_eq!(bench.pump.progress(), Progress::Running(bench.job), "the guard limits the volume");
}

#[test]
fn an_empty_circuit_needs_no_flow() {
    let mut bench = Bench::new();
    for pattern in [Pattern::Prime, Pattern::Drain] {
        bench.order(pattern, Amount::Time(20_000));
        assert_eq!(bench.run(3_000, DRY, FREE), 2_000, "20 s");
        assert_eq!(bench.pump.progress(), Progress::Done(bench.job), "finished");
    }
    // What the original pumps to see whether water flows again.
    bench.order(Pattern::Retry, Amount::Volume(Millilitres::new(38)));
    assert_eq!(bench.run(3_000, DRY, FREE), 1_000, "10 s");
    assert_eq!(bench.pump.progress(), Progress::Failed(bench.job, Fault::NoFlow), "no water came");
    bench.order(Pattern::Retry, Amount::Volume(Millilitres::new(38)));
    bench.run(3_000, 5, FREE);
    assert_eq!((bench.pump.progress(), bench.pump.pulses()), (Progress::Done(bench.job), 80), "it flows again");
}
