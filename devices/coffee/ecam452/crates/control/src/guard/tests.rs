use super::{Evidence, Guard, Sample, Switched};
use crate::{
    brew::Drive,
    guard::permit::{Permit, Scope},
    machinery::Outputs,
    rhythm::Rhythm,
    test_support::{Plant, at, mains},
};
use ecam_model::{
    demand::{Direction, Heat, Pattern, Valves},
    fault::Fault,
    observation::{Accessory, Inputs, Mains},
    thermistor::Reading,
    time::Millis,
    units::{Level, Temperature},
};

/// Time between two checks in milliseconds.
const PACE: u32 = 50;

/// Hold a boiler at 90 °C.
const HOLD: Heat = Heat::Hold(at(90));
/// Heat a boiler for steam.
const STEAM: Heat = Heat::Steam(at(145));

/// Guard with the evidence of a machine at rest.
struct Bench {
    /// Tested guard.
    guard:   Guard,
    /// Whether the converter works.
    is_live: bool,
    /// Time.
    now:     Millis,
    /// Last permit.
    permit:  Permit,
    /// Evidence for the next check.
    seen:    Evidence,
}

impl Bench {
    /// Run for up to `millis` with `power` percent of the half waves and get
    /// the time of the first fault.
    fn faults(&mut self, millis: u32, power: u32) -> Option<u32> {
        let start = self.now;
        // Percent of half waves that are still to come.
        let mut owed = 0_u32;
        while self.now.since(start) < millis {
            owed = owed.strict_add(power.strict_mul(5));
            let pulses = owed.strict_div(100);
            owed = owed.strict_sub(pulses.strict_mul(100));
            self.seen.switched.heater = self.seen.switched.heater.wrapping_add(pulses);
            self.step();
            if self.guard.fault().is_some() {
                return Some(self.now.since(start));
            }
        }
        None
    }

    /// Create a closed machine at rest with a boiler of `degrees`.
    fn new(degrees: u8) -> Self {
        let mut bench = Self {
            guard:   Guard::default(),
            is_live: true,
            now:     Millis::START,
            permit:  Permit::new(Millis::START, false, Scope::Nothing),
            seen:    Evidence {
                boiler: Some(Sample { at: Millis::START, reading: at(degrees) }),
                heat: HOLD,
                inputs: Inputs { container: true, tank: true, ..Inputs::default() },
                mains: mains(230),
                ..Evidence::default()
            },
        };
        bench.step();
        assert!(bench.permit.heater(bench.now), "a good machine at {degrees} °C may heat");
        bench
    }

    /// Set the boiler reading.
    fn read(&mut self, number: u16) { self.seen.boiler = Some(Sample { at: self.now, reading: Reading::new(number) }); }

    /// Make a check.
    fn step(&mut self) {
        self.now = self.now.after(PACE);
        if let Some(sample) = self.seen.boiler.as_mut().filter(|_| self.is_live) {
            sample.at = self.now;
        }
        self.permit = self.guard.check(self.now, &self.seen);
    }
}

#[test]
fn the_limits_have_their_temperatures() {
    for (limit, degrees) in [(30, 0), (741, 120), (817, 136), (895, 160)] {
        assert_eq!(Reading::new(limit).temperature(), Temperature::from_degrees(degrees), "{limit}");
    }
}

#[test]
fn a_permit_expires_after_300_ms() {
    let bench = Bench::new(20);
    for (later, is_valid) in [(0, true), (300, true), (301, false), (u32::MAX, false)] {
        let now = bench.now.after(later);
        assert_eq!((bench.permit.heater(now), bench.permit.loads(now)), (is_valid, is_valid), "{later} ms later");
    }
}

#[test]
fn three_bad_samples_are_a_sensor_fault() {
    for number in [0, 14, 1_005, 1_023, u16::MAX] {
        let mut bench = Bench::new(20);
        bench.read(number);
        bench.step();
        assert!(!bench.permit.heater(bench.now), "one sample turns the heater off");
        assert!(bench.permit.loads(bench.now), "but nothing else");
        bench.step();
        assert_eq!(bench.guard.fault(), None, "two samples of {number}");
        bench.step();
        assert_eq!(bench.guard.fault(), Some(Fault::BoilerSensor), "three samples of {number}");
        assert!(!bench.permit.loads(bench.now), "everything is off");
        bench.seen.boiler = Some(Sample { at: bench.now, reading: at(20) });
        bench.guard.acknowledge();
        bench.step();
        assert_eq!(bench.guard.fault(), Some(Fault::BoilerSensor), "only a restart clears it");
    }
}

#[test]
fn a_boiler_below_0_degrees_gets_no_heat() {
    for (number, is_allowed) in [(15, false), (29, false), (30, true)] {
        let mut bench = Bench::new(20);
        bench.read(number);
        assert_eq!(bench.faults(5_000, 0), None, "{number} is no fault");
        assert_eq!(bench.permit.heater(bench.now), is_allowed, "{number}");
    }
}

#[test]
fn single_bad_samples_are_no_fault() {
    let mut bench = Bench::new(20);
    for _ in 0_i32..100_i32 {
        bench.read(1_023);
        bench.step();
        bench.step();
        bench.read(76);
        bench.step();
    }
    assert_eq!(bench.guard.fault(), None, "never three in a row");
    assert!(bench.permit.heater(bench.now), "the last sample is good");
}

#[test]
fn an_old_sample_counts_once() {
    let mut bench = Bench::new(20);
    bench.is_live = false;
    bench.read(1_023);
    for _ in 0_i32..3_i32 {
        bench.step();
    }
    assert_eq!(bench.guard.fault(), None, "one bad sample in three checks");
}

#[test]
fn missing_conversions_are_a_sensor_fault() {
    let mut bench = Bench::new(20);
    bench.is_live = false;
    assert_eq!(bench.faults(1_000, 0), Some(250), "none for more than 200 ms");
    assert_eq!(bench.guard.fault(), Some(Fault::BoilerSensor), "the sensor");
    let mut blind = Bench::new(20);
    blind.guard = Guard::default();
    blind.seen.boiler = None;
    blind.step();
    assert!(!blind.permit.heater(blind.now), "no sample since the start");
    assert_eq!(blind.faults(1_000, 0), Some(250), "none after the start");
}

#[test]
fn steam_ends_at_160_degrees() {
    let mut bench = Bench::new(20);
    bench.seen.heat = STEAM;
    bench.read(894);
    assert_eq!(bench.faults(60_000, 0), None, "159 degrees");
    assert!(bench.permit.heater(bench.now), "still allowed");
    bench.read(895);
    bench.step();
    assert!(!bench.permit.heater(bench.now), "off with the first sample");
    assert_eq!(bench.faults(1_000, 0), Some(100), "three samples");
    assert_eq!(bench.guard.fault(), Some(Fault::OverTemperature), "too hot");
}

#[test]
fn water_ends_at_136_degrees() {
    for heat in [HOLD, Heat::Flow(at(95))] {
        let mut bench = Bench::new(135);
        bench.seen.heat = heat;
        bench.step();
        assert!(bench.permit.heater(bench.now), "135 degrees");
        bench.read(817);
        assert_eq!(bench.faults(60_000, 0), None, "a boiler that was used for steam is no fault");
        assert!(!bench.permit.heater(bench.now), "but it is not heated");
        bench.seen.level = Level::new(1);
        assert_eq!(bench.faults(60_000, 0), Some(5_050), "a controller that insists for 5 s");
        assert_eq!(bench.guard.fault(), Some(Fault::OverTemperature), "too hot");
    }
}

#[test]
fn a_boiler_that_does_not_warm_is_a_fault() {
    for degrees in [5, 20, 40, 90, 129, 150] {
        let mut bench = Bench::new(20);
        bench.seen.heat = STEAM;
        bench.seen.boiler = Some(Sample { at: bench.now, reading: at(degrees) });
        bench.step();
        let tripped = bench.faults(60_000, 100);
        assert!(tripped.is_some_and(|millis| (11_950..=12_100).contains(&millis)), "{degrees} °C: {tripped:?}");
        assert_eq!(bench.guard.fault(), Some(Fault::NoRise), "stuck at {degrees} degrees");
    }
    let mut slow = Bench::new(40);
    assert_eq!(slow.faults(65_000, 20).map(|_| slow.guard.fault()), Some(Some(Fault::NoRise)), "at 280 W");
}

#[test]
fn flow_explains_only_the_heat_that_it_takes() {
    let mut bench = Bench::new(90);
    bench.seen.switched.pump = Some(Pattern::Full);
    for _ in 0_i32..100_i32 {
        bench.seen.flow = bench.seen.flow.wrapping_add(1);
        // A pulse is 0.47 ml, which takes 130 J at 90 °C.
        assert_eq!(bench.faults(1_000, 10), None, "water flows");
    }
    let mut excess = None;
    for _ in 0_i32..20_i32 {
        bench.seen.flow = bench.seen.flow.wrapping_add(1);
        excess = excess.or_else(|| bench.faults(1_000, 100));
    }
    assert!(excess.is_some(), "so little water does not take 1400 W");
    bench = Bench::new(90);
    bench.seen.switched.pump = None;
    let mut noise = None;
    for _ in 0_i32..20_i32 {
        bench.seen.flow = bench.seen.flow.wrapping_add(1);
        noise = noise.or_else(|| bench.faults(1_000, 100));
    }
    assert!(noise.is_some(), "pulses without the pump are noise");
}

#[test]
fn heat_without_an_effect_is_a_fault_above_130_degrees_too() {
    for (power, longest) in [(100, 15_000), (60, 25_000), (40, 40_000), (20, 150_000)] {
        let mut bench = Bench::new(131);
        bench.seen.heat = STEAM;
        let tripped = bench.faults(longest, power);
        assert!(tripped.is_some(), "a sensor that is stuck at {power} %");
        assert_eq!(bench.guard.fault(), Some(Fault::NoRise), "no rise");
    }
    let mut losses = Bench::new(131);
    losses.seen.heat = STEAM;
    assert_eq!(losses.faults(3_600_000, 4), None, "56 W hold the temperature");
}

#[test]
fn a_heater_above_half_power_for_60_s_is_a_fault() {
    for (power, is_fault) in [(60, true), (40, false)] {
        let mut bench = Bench::new(131);
        bench.seen.heat = STEAM;
        let mut tripped = None;
        // The boiler warms and cools, so that the heat has an effect.
        for step in 0_u32..200 {
            let degrees = if step & 1 == 0 { 131 } else { 136 };
            bench.seen.boiler = Some(Sample { at: bench.now, reading: at(degrees) });
            tripped = tripped.or_else(|| bench.faults(1_000, power).map(|_| bench.now.get()));
        }
        assert_eq!(tripped.is_some(), is_fault, "{power} %: {tripped:?}");
        if is_fault {
            assert!(tripped.is_some_and(|at| (59_000..=62_000).contains(&at)), "after {tripped:?} ms");
            assert_eq!(bench.guard.fault(), Some(Fault::HeaterTime), "too long");
        }
    }
}

#[test]
fn a_heater_that_cannot_be_turned_off_is_a_fault() {
    // Microkelvins per check: 2.2, 5.4 and 2 K/s.
    for (rise, is_stuck) in [(110_000, true), (270_000, true), (100_000, false)] {
        let mut bench = Bench::new(20);
        let mut plant = Plant::new(20);
        let mut tripped = None;
        for _ in 0_i32..600_i32 {
            plant.shown = plant.shown.strict_add(rise);
            bench.seen.boiler = Some(Sample { at: bench.now, reading: plant.reading() });
            let fault = bench.faults(PACE, 0);
            tripped = tripped.or_else(|| fault.map(|_| bench.now.get()));
        }
        if is_stuck {
            assert!(tripped.is_some_and(|at| at <= 20_200), "{rise}: {tripped:?}");
            assert_eq!(bench.guard.fault(), Some(Fault::HeaterStuck), "pull the plug");
        } else {
            assert_eq!(bench.guard.fault(), None, "slower than one stuck half wave");
        }
    }
}

#[test]
fn loads_have_a_longest_time() {
    let rest = Switched::default();
    for (switched, limit) in [
        (Switched { grinder: true, ..rest }, 26_000_u32),
        (Switched { brew: true, ..rest }, 9_500),
        (Switched { pump: Some(Pattern::Full), ..rest }, 180_000),
        (Switched { valves: Valves { boiler: true, ..Valves::default() }, ..rest }, 300_000),
        (Switched { valves: Valves { outlet: true, ..Valves::default() }, ..rest }, 300_000),
        (Switched { valves: Valves { spare: true, ..Valves::default() }, ..rest }, 300_000),
    ] {
        let mut bench = Bench::new(20);
        bench.seen.switched = switched;
        assert_eq!(bench.faults(limit.strict_mul(2), 0), Some(limit.strict_add(100)), "{switched:?}");
        assert_eq!(bench.guard.fault(), Some(Fault::LoadTime), "too long");
        assert!(!bench.permit.loads(bench.now) && !bench.permit.heater(bench.now), "all off");
        bench.seen.switched = rest;
        bench.step();
        assert_eq!(bench.guard.fault(), Some(Fault::LoadTime), "latched");
        bench.guard.acknowledge();
        bench.step();
        assert_eq!(bench.guard.fault(), None, "the user may clear it");
        assert!(bench.permit.loads(bench.now), "allowed again");
    }
}

#[test]
fn a_pause_restarts_the_time_of_a_load() {
    let mut bench = Bench::new(20);
    for (pause, is_restarted) in [(400, false), (550, true)] {
        bench.guard = Guard::default();
        bench.seen.switched.grinder = true;
        assert_eq!(bench.faults(20_000, 0), None, "20 s");
        bench.seen.switched.grinder = false;
        assert_eq!(bench.faults(pause, 0), None, "a pause of {pause} ms");
        bench.seen.switched.grinder = true;
        assert_eq!(bench.faults(20_000, 0).is_none(), is_restarted, "20 s after a pause of {pause} ms");
    }
}

#[test]
fn an_open_machine_heats_only_still_water() {
    let open = [Inputs { tank: true, ..Inputs::default() }, Inputs { container: true, ..Inputs::default() }];
    for (heat, is_still) in [
        (HOLD, true),
        (Heat::HeatUp(at(90)), true),
        (Heat::Flow(at(90)), false),
        (Heat::Wet(at(90)), false),
        (Heat::SteamUp(at(145)), false),
        (STEAM, false),
    ] {
        for inputs in open {
            let mut bench = Bench::new(20);
            let closed = bench.seen.inputs;
            bench.seen.inputs = inputs;
            bench.seen.heat = heat;
            bench.step();
            assert_eq!(bench.permit.heater(bench.now), is_still, "{heat:?} at once");
            assert!(bench.permit.loads(bench.now), "the relay ends in order");
            assert_eq!(bench.faults(500, 0), None, "no fault");
            let permit = bench.permit;
            let allowed = (permit.heater(bench.now), permit.valves(bench.now), permit.loads(bench.now));
            assert_eq!(allowed, (is_still, true, false), "{heat:?}: no motor");
            bench.seen.inputs = closed;
            bench.step();
            assert!(bench.permit.heater(bench.now) && bench.permit.loads(bench.now), "closed again");
        }
    }
}

#[test]
fn an_open_machine_keeps_all_limits_of_the_heater() {
    let open = |degrees| {
        let mut bench = Bench::new(degrees);
        bench.seen.inputs = Inputs::default();
        bench
    };
    let mut hot = open(100);
    hot.read(817);
    hot.step();
    assert!(!hot.permit.heater(hot.now), "136 degrees");
    let mut stuck = open(100);
    assert!(stuck.faults(60_000, 100).is_some(), "heat without a rise");
    assert_eq!(stuck.guard.fault(), Some(Fault::NoRise), "no rise");
    assert!(!stuck.permit.heater(stuck.now) && !stuck.permit.valves(stuck.now), "all loads are off");
    let mut high = open(100);
    high.seen.mains = mains(266);
    high.step();
    assert!(!high.permit.heater(high.now), "266 V");
    let mut blind = open(100);
    blind.is_live = false;
    assert_eq!(blind.faults(1_000, 0), Some(250), "without samples");
}

#[test]
fn an_unknown_low_or_high_voltage_turns_only_the_heater_off() {
    for (volts, is_allowed) in
        [(0, false), (115, false), (199, false), (200, true), (265, true), (266, false), (287, false)]
    {
        let mut bench = Bench::new(20);
        bench.seen.mains = mains(volts);
        bench.step();
        assert_eq!(bench.permit.heater(bench.now), is_allowed, "{volts} V");
        assert!(bench.permit.loads(bench.now), "the other loads stay");
        assert_eq!(bench.guard.fault(), None, "no fault");
        bench.seen.mains = Mains::default();
        bench.step();
        assert!(!bench.permit.heater(bench.now), "unknown mains");
    }
}

#[test]
fn a_permanent_fault_replaces_one_of_the_user() {
    let mut bench = Bench::new(20);
    bench.seen.switched.brew = true;
    assert!(bench.faults(20_000, 0).is_some(), "the motor");
    bench.read(0);
    for _ in 0_i32..3_i32 {
        bench.step();
    }
    bench.guard.acknowledge();
    assert_eq!(bench.guard.fault(), Some(Fault::BoilerSensor), "it cannot be acknowledged away");
}

#[test]
fn a_permanent_fault_outlasts_a_reset() {
    for (fault, is_kept) in [(Fault::HeaterStuck, true), (Fault::LoadTime, false)] {
        let mut bench = Bench::new(20);
        bench.guard = Guard::resumed(Some(fault));
        bench.step();
        assert_eq!(bench.guard.fault().is_some(), is_kept, "{fault:?}");
        assert_eq!(bench.permit.heater(bench.now), !is_kept, "{fault:?}");
        assert_eq!(bench.permit.valves(bench.now), !is_kept, "{fault:?}: nothing works");
        bench.guard.acknowledge();
        assert_eq!(bench.guard.fault().is_some(), is_kept, "{fault:?}: the user cannot clear it");
    }
}

#[test]
fn nothing_demanded_means_no_heat() {
    let mut bench = Bench::new(20);
    bench.seen.heat = Heat::Off;
    bench.step();
    assert!(!bench.permit.heater(bench.now), "the program does not heat");
}

/// Pump with a valve and `pulses` of the flow meter in every `pace` checks, and
/// get the time of the fault within `limit` ms.
fn pump(bench: &mut Bench, limit: u32, pace: u32, pulses: u32) -> Option<u32> {
    bench.seen.switched.pump.get_or_insert(Pattern::Full);
    bench.seen.switched.valves.boiler = true;
    let start = bench.now;
    (0..limit.strict_div(PACE)).find_map(|check| {
        let new = if check.strict_rem(pace) == 0 { pulses } else { 0 };
        bench.seen.flow = bench.seen.flow.wrapping_add(new);
        bench.faults(PACE, 0).map(|_| bench.now.since(start))
    })
}

#[test]
fn flow_gives_pump_and_valves_more_time() {
    for (pace, heat, limit) in [(40, HOLD, 360_000_u32), (4, STEAM, 180_000)] {
        let mut bench = Bench::new(130);
        bench.seen.heat = heat;
        let tripped = pump(&mut bench, 650_000, pace, 1);
        assert!(tripped.is_some_and(|at| at.abs_diff(limit) <= 2_000), "{pace}: {tripped:?}");
        assert_eq!(bench.guard.fault(), Some(Fault::LoadTime), "too long");
    }
    let mut slow = Bench::new(90);
    slow.seen.switched.pump = Some(Pattern::Trickle);
    assert_eq!(pump(&mut slow, 3_600_000, 10, 1), None, "an hour of drops, 1.7 l");
}

#[test]
fn water_before_gives_no_time_without_flow() {
    let mut bench = Bench::new(90);
    assert_eq!(pump(&mut bench, 120_000, 4, 1), None, "water");
    let dry = pump(&mut bench, 400_000, 1, 0);
    assert!(dry.is_some_and(|at| at.abs_diff(180_000) <= 100), "{dry:?}");
}

#[test]
fn only_a_rest_restarts_the_time_and_the_volume_of_the_water() {
    // Steam up to its time, and water up to 1.4 l.
    for (heat, time, pause, is_restarted) in [
        (STEAM, 170_000, 2_900, false),
        (STEAM, 170_000, 3_100, true),
        (HOLD, 300_000, 900, false),
        (HOLD, 300_000, 1_100, true),
    ] {
        let mut bench = Bench::new(130);
        bench.seen.heat = heat;
        assert_eq!(pump(&mut bench, time, 2, 1), None, "{heat:?}");
        bench.seen.switched.pump = None;
        bench.seen.switched.valves.boiler = false;
        assert_eq!(bench.faults(pause, 0), None, "a pause of {pause} ms");
        assert_eq!(pump(&mut bench, time, 2, 1).is_none(), is_restarted, "{heat:?} after {pause} ms");
    }
}

#[test]
fn more_water_than_a_tank_holds_is_a_fault() {
    // Full flow, and noise that is faster than water.
    for (pace, pulses, longest) in [(2, 1, 430_000_u32), (1, 50, 108_000)] {
        let mut bench = Bench::new(90);
        let tripped = pump(&mut bench, 1_000_000, pace, pulses);
        assert!(tripped.is_some_and(|at| at <= longest), "{pulses}: {tripped:?}");
        assert_eq!(bench.guard.fault(), Some(Fault::LoadTime), "too much");
    }
}

/// Get a machine that makes milk, with a sensor that has just failed.
fn steaming(heat: Heat, accessory: Accessory) -> Bench {
    let mut bench = Bench::new(130);
    bench.seen.heat = heat;
    bench.seen.inputs.accessory = accessory;
    bench.step();
    bench.read(0);
    bench.faults(1_000, 0);
    assert_eq!(bench.guard.fault(), Some(Fault::BoilerSensor), "a broken sensor");
    bench
}

#[test]
fn a_broken_sensor_during_steam_allows_cold_water_for_4_s() {
    let mut bench = steaming(STEAM, Accessory::HotMilk);
    let mut time = 0_u32;
    while bench.permit.cooling(bench.now) {
        assert!(!bench.permit.heater(bench.now) && !bench.permit.loads(bench.now), "nothing else");
        bench.guard.acknowledge();
        bench.step();
        time = time.strict_add(PACE);
    }
    assert_eq!(time, 4_000, "the time of the original");
    for _ in 0_u32..1_000 {
        bench.step();
        assert!(!bench.permit.cooling(bench.now), "only once");
    }
}

#[test]
fn cold_water_needs_steam_and_a_complete_machine() {
    for (heat, accessory) in
        [(HOLD, Accessory::HotMilk), (Heat::Flow(at(95)), Accessory::Spout), (STEAM, Accessory::None)]
    {
        let bench = steaming(heat, accessory);
        assert!(!bench.permit.cooling(bench.now), "{heat:?} with {accessory:?}");
    }
    for part in 0_u8..3 {
        let mut bench = steaming(STEAM, Accessory::ColdMilk);
        assert!(bench.permit.cooling(bench.now), "allowed");
        let complete = bench.seen.inputs;
        match part {
            0 => bench.seen.inputs.tank = false,
            1 => bench.seen.inputs.container = false,
            _ => bench.seen.inputs.accessory = Accessory::None,
        }
        bench.step();
        assert!(!bench.permit.cooling(bench.now), "part {part} is missing");
        bench.seen.inputs = complete;
        bench.step();
        assert!(!bench.permit.cooling(bench.now), "it does not go on");
    }
}

#[test]
fn other_faults_allow_no_water() {
    let mut bench = Bench::new(130);
    bench.seen.heat = STEAM;
    bench.seen.inputs.accessory = Accessory::HotMilk;
    bench.read(895);
    assert!(bench.faults(1_000, 0).is_some(), "too hot");
    assert_eq!(bench.guard.fault(), Some(Fault::OverTemperature), "too hot");
    assert!(!bench.permit.cooling(bench.now), "everything stays off");
}

#[test]
fn a_permit_for_cold_water_leaves_all_other_loads_off() {
    let rhythm = |pattern| Some((pattern, Rhythm::new(pattern, None)));
    let valves = Valves { boiler: true, outlet: true, spare: false };
    let all = Outputs {
        brew: Drive::Motor(Direction::Up),
        grinder: true,
        heater: Level::FULL,
        pump: rhythm(Pattern::Full),
        valves,
    };
    let now = Millis::new(300);
    let permit = Permit::new(Millis::START, true, Scope::Cooling);
    let expected = Outputs { pump: rhythm(Pattern::Full), valves, ..Outputs::default() };
    assert_eq!(all.permitted(now, Some(&permit)), expected, "pump and valves");
    let steam = Outputs { pump: rhythm(Pattern::Steam), ..all };
    assert_eq!(steam.permitted(now, Some(&permit)), Outputs { valves, ..Outputs::default() }, "no steam");
    assert_eq!(all.permitted(now.after(1), Some(&permit)), Outputs::default(), "it expires");
}

#[test]
fn bad_samples_do_not_hide_the_heat() {
    let mut bench = Bench::new(60);
    // A tenth of the half waves, while every third sample is bad.
    for round in 0_u32..3_200 {
        bench.read(if round.is_multiple_of(3) { 1_023 } else { at(60).get() });
        bench.seen.switched.heater = bench.seen.switched.heater.wrapping_add(u32::from(round.is_multiple_of(2)));
        bench.step();
    }
    assert_eq!(bench.guard.fault(), Some(Fault::NoRise), "within 160 s, as with good samples");
}
