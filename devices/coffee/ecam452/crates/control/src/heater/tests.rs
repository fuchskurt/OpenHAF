use super::{Heater, Seen};
use crate::{
    rhythm::Rhythm,
    test_support::{Plant, Stream, at, mains, pulse},
};
use alloc::vec::Vec;
use core::mem;
use ecam_model::{
    demand::{Heat, Pattern},
    observation::Mains,
    report::Evaporation,
    thermistor::Reading,
    time::Millis,
    units::{Level, Temperature},
};

/// Boiler with its controller.
struct Bench {
    /// Tested controller.
    heater: Heater,
    /// Time.
    now:    Millis,
    /// What the controller sees.
    seen:   Seen,
}

impl Bench {
    /// Get the levels at the ends of `COUNT` seconds.
    fn levels<const COUNT: usize>(&mut self, heat: Heat) -> [u8; COUNT] {
        let mut levels = [0; COUNT];
        for level in &mut levels {
            for _ in 0_i32..100_i32 {
                *level = self.step(heat).get().strict_div(10);
            }
        }
        levels
    }

    /// Create a controller at 230 V with a sensor that always shows `degrees`.
    fn new(degrees: u8) -> Self {
        let seen = Seen {
            boiler:      Some(at(degrees)),
            evaporation: Evaporation::None,
            is_flowing:  false,
            mains:       mains(230),
            pulses:      0,
            rate:        0,
            rhythm:      None,
        };
        Self { heater: Heater::default(), now: Millis::new(100_000), seen }
    }

    /// Advance by 10 ms.
    fn step(&mut self, heat: Heat) -> Level {
        let level = self.heater.step(self.now, heat, &self.seen);
        self.now = self.now.after(10);
        level
    }

    /// Let water flow in the rhythm of `pattern` with `rate` pulses in 10 s.
    fn wet(mut self, pattern: Pattern, rate: u16) -> Self {
        self.seen = Seen {
            is_flowing: true,
            pulses: matches!(pattern, Pattern::Steam).into(),
            rate,
            rhythm: Some(Rhythm::new(pattern, Some(10_000))),
            ..self.seen
        };
        self
    }
}

#[test]
fn a_heat_up_takes_the_time_of_its_heat() {
    // Times in ms at 230 V.
    let degrees = [20, 60, 90, 110, 130, 140, 150, 160];
    let water = |target| Heat::HeatUp(at(target));
    let steam = |target| Heat::SteamUp(at(target));
    for (heat, times) in [
        (water(90), [12_759, 5_468, 0, 0, 0, 0, 0, 0]),
        (water(95), [13_670, 6_379, 911, 0, 0, 0, 0, 0]),
        (water(130), [20_050, 12_759, 7_290, 3_645, 0, 0, 0, 0]),
        (steam(135), [19_003, 13_826, 9_944, 7_193, 4_765, 3_956, 0, 0]),
        (steam(145), [20_622, 15_445, 11_563, 8_812, 5_574, 4_765, 3_956, 0]),
    ] {
        for (start, time) in degrees.into_iter().zip(times) {
            let mut bench = Bench::new(start);
            bench.step(heat);
            let state = bench.heater.report(&bench.seen);
            assert_eq!(state.heating, time, "{heat:?} from {start} °C");
        }
    }
}

#[test]
fn a_hot_boiler_gets_a_higher_target_for_steam() {
    // The original has 158 and 163 °C at the end, but steam gets no heat above
    // 156 °C.
    for (target, start, raised) in [
        (135, 110, None),
        (135, 130, Some(140)),
        (135, 140, Some(145)),
        (135, 160, Some(145)),
        (145, 130, None),
        (145, 140, Some(150)),
        (145, 150, Some(155)),
        (145, 160, Some(155)),
    ] {
        let mut bench = Bench::new(start);
        bench.step(Heat::SteamUp(at(target)));
        let state = bench.heater.report(&bench.seen);
        assert_eq!(state.raised, raised.map(at), "{target} °C from {start} °C");
    }
}

#[test]
fn a_heat_up_ends_once_with_its_time_or_its_temperature() {
    let heat = Heat::HeatUp(at(90));
    let mut bench = Bench::new(60);
    let on = (0_i32..3_000_i32).filter(|_| bench.step(heat) > Level::OFF).count();
    assert_eq!(on, 547, "5.5 s, and never again");
    assert!(bench.heater.is_ready(), "finished");
    bench.step(Heat::Off);
    assert!(!bench.heater.is_ready(), "nothing demanded");
    assert_eq!(bench.step(heat), Level::FULL, "a new demand starts anew");
    for (hot, demand) in [(at(90), heat), (at(136), Heat::HeatUp(at(150))), (at(145), Heat::SteamUp(at(145)))] {
        let mut early = Bench::new(60);
        assert_eq!(early.step(demand), Level::FULL, "{demand:?}");
        early.seen.boiler = Some(hot);
        assert_eq!(early.step(demand), Level::OFF, "the sensor ends {demand:?}");
        assert!(early.heater.is_ready(), "finished");
    }
}

#[test]
fn still_water_gets_100_w_for_each_kelvin() {
    for heat in [Heat::Hold(at(90)), Heat::Wet(at(90))] {
        for (degrees, level) in [(20, 100_u8), (75, 100), (85, 35), (89, 7), (90, 0), (95, 0)] {
            let near = level.max(3).strict_sub(3)..=level.strict_add(3);
            let found = Bench::new(degrees).step(heat).get();
            assert!(near.contains(&found), "{heat:?} at {degrees} °C: {found} %");
        }
    }
}

#[test]
fn flowing_water_gets_the_heat_that_it_takes() {
    // Pulses in 10 s and the power that they need at the target.
    for (pattern, rate, target, needed) in
        [(Pattern::Full, 50, 95, 52), (Pattern::Full, 85, 95, 92), (Pattern::Water, 50, 80, 33)]
    {
        for (degrees, least, most) in [(80, 0, 15), (95, 0, 8), (110, 100, 0)] {
            let mut bench = Bench::new(degrees).wet(pattern, rate);
            for _ in 0_i32..20_i32 {
                bench.step(Heat::Flow(at(target)));
            }
            let found = bench.step(Heat::Flow(at(target))).get();
            let limits = u8::saturating_sub(needed, least)..=u8::strict_add(needed, most).strict_add(5).min(100);
            if degrees <= target {
                assert!(limits.contains(&found), "{pattern:?} at {degrees} °C: {found} %, needed {needed} %");
            } else {
                assert!(found <= 5, "{pattern:?}: {found} % far above its target");
            }
        }
    }
}

#[test]
fn a_sensor_that_shows_too_little_gets_little_more_heat() {
    let rate = 50;
    let run = |degrees| {
        let mut bench = Bench::new(degrees).wet(Pattern::Full, rate);
        bench.levels::<60>(Heat::Flow(at(95))).into_iter().max()
    };
    assert!(run(60) <= Some(8), "at most 200 W more: {:?}", run(60));
}

#[test]
fn steam_gets_at_most_120_w_more_after_12_s() {
    for (degrees, first, last) in [(120, 90, 78), (145, 69, 70), (150, 40, 41)] {
        let mut bench = Bench::new(degrees).wet(Pattern::Steam, 20);
        let heat = Heat::Steam(at(145));
        let start = bench.step(heat).get();
        assert!(start.abs_diff(first) <= 1, "{degrees} °C: {start} % at first");
        let mut end = 0;
        for _ in 0_i32..30_000_i32 {
            end = bench.step(heat).get();
        }
        assert!(end <= u8::strict_add(last, 1), "{degrees} °C: {end} % after 5 min");
    }
}

#[test]
fn steam_gets_its_power_while_water_flows() {
    // The flow meter misses water, so that its rate does not count.
    for rate in [10, 33, 60] {
        let mut bench = Bench::new(145).wet(Pattern::Steam, rate);
        bench.levels::<7>(Heat::Steam(at(145)));
        assert_eq!(bench.step(Heat::Steam(at(145))).get(), 69, "{rate} pulses in 10 s");
        bench.seen.pulses = 0;
        let [before, _, after]: [u8; 3] = bench.levels(Heat::Steam(at(145)));
        assert!(before > 0 && after == 0, "without water it ends: {before}, {after}");
    }
}

#[test]
fn a_new_target_for_steam_is_no_new_start() {
    let mut bench = Bench::new(150).wet(Pattern::Steam, 20);
    bench.levels::<60>(Heat::Steam(at(145)));
    let next: [u8; 1] = bench.levels(Heat::Steam(at(146)));
    assert!(next < [4], "the unknown heat stays: {next:?}");
}

#[test]
fn a_rising_sensor_ends_heat_and_heat_up_early() {
    // 3 K per second.
    let heat = |bench: &mut Bench, demand, degrees: u8| {
        let mut level = Level::OFF;
        for step in 0..500_u16 {
            let above = i32::from(step.strict_mul(3)).strict_sub(1_500);
            bench.seen.boiler = Some(Reading::at(Temperature::from_degrees(degrees).saturating_add(above)));
            level = bench.step(demand);
        }
        level
    };
    for (degrees, expected) in [(95, Level::FULL), (130, Level::OFF)] {
        let mut bench = Bench::new(90);
        assert_eq!(heat(&mut bench, Heat::SteamUp(at(145)), degrees), expected, "heat-up at {degrees} °C");
    }
    let mut steady = Bench::new(140).wet(Pattern::Steam, 20);
    let mut rising = Bench::new(125).wet(Pattern::Steam, 20);
    let steam = Heat::Steam(at(145));
    let [_, _, _, _, usual]: [u8; 5] = steady.levels(steam);
    assert!(heat(&mut rising, steam, 140).get() < usual.strict_mul(10).strict_sub(20), "less than {usual}");
}

#[test]
fn water_that_stops_turns_the_heater_off() {
    let mut bench = Bench::new(80).wet(Pattern::Full, 100);
    let heat = Heat::Flow(at(95));
    assert!(bench.levels::<1>(heat) > [0], "water flows");
    bench.seen.is_flowing = false;
    assert_eq!(bench.step(heat), Level::OFF, "the rate alone does not heat");
}

#[test]
fn too_hot_boilers_are_not_heated() {
    for heat in [Heat::Flow(at(150)), Heat::Hold(at(150)), Heat::HeatUp(at(150)), Heat::Wet(at(150))] {
        let mut bench = Bench::new(136).wet(Pattern::Full, 100);
        assert_eq!(bench.levels(heat), [0; 3], "{heat:?} at 136 °C");
        // The guard takes heat for water from 817 on as a fault.
        for (reading, is_on) in [(816, true), (817, false)] {
            let mut edge = Bench::new(136).wet(Pattern::Full, 100);
            edge.seen.boiler = Some(Reading::new(reading));
            let has_power = (0_i32..300_i32).any(|_| edge.step(heat) > Level::OFF);
            assert_eq!(has_power, is_on, "{heat:?} at the reading {reading}");
        }
    }
    let mut bench = Bench::new(157).wet(Pattern::Steam, 20);
    assert_eq!(bench.levels(Heat::Steam(at(200))), [0; 3], "steam above 156 degrees");
    assert_eq!(Bench::new(156).wet(Pattern::Steam, 20).levels(Heat::Steam(at(200))), [10; 3], "steam at 156 degrees");
}

#[test]
fn without_good_measurements_the_heater_is_off() {
    let hold = Heat::Hold(at(90));
    let good = Bench::new(20).seen;
    for bad in [
        Seen { boiler: None, ..good },
        Seen { boiler: Some(Reading::new(14)), ..good },
        Seen { boiler: Some(Reading::new(1_005)), ..good },
        Seen { mains: mains(0), ..good },
        Seen { mains: Mains { voltage: None, ..good.mains }, ..good },
        Seen { mains: Mains { half_wave: None, ..good.mains }, ..good },
    ] {
        let mut bench = Bench::new(20);
        assert_eq!(bench.step(hold), Level::FULL, "all is well");
        bench.seen = bad;
        assert_eq!(bench.step(hold), Level::OFF, "{bad:?}");
        bench.seen = good;
        assert_eq!(bench.step(hold), Level::FULL, "it goes on");
    }
}

#[test]
fn a_gap_in_the_measurements_only_pauses_a_heat_up() {
    // An empty boiler at 20 °C, and a hot one that gets a higher target.
    for start in [20, 130] {
        let heat = Heat::SteamUp(Reading::new(851));
        let mut whole = Bench::new(start);
        let mut broken = Bench::new(start);
        let good = whole.seen;
        let mut times = [0_i32; 2];
        for step in 0_i32..10_000_i32 {
            // 200 ms in each second.
            let is_gap = step.strict_rem(100) >= 80_i32;
            broken.seen = if is_gap { Seen { mains: Mains { half_wave: None, ..good.mains }, ..good } } else { good };
            for (time, bench) in times.iter_mut().zip([&mut whole, &mut broken]) {
                *time = time.strict_add(i32::from(bench.step(heat) == Level::FULL));
            }
        }
        let [expected, paused] = times;
        // The last step before a gap does not count.
        let more = paused.strict_sub(expected);
        assert!((0_i32..=paused.strict_div(80)).contains(&more), "{start} °C: the same heat and {more} steps");
        assert!(broken.heater.is_ready(), "finished");
        broken.seen = Seen { boiler: None, ..good };
        assert_eq!(broken.step(heat), Level::OFF, "a gap after the end");
        broken.seen = good;
        assert_eq!(broken.step(heat), Level::OFF, "{start} °C: no second heat-up");
        assert!(broken.heater.is_ready(), "still finished");
    }
}

#[test]
fn a_demand_that_changes_in_a_gap_starts_anew() {
    let heat = Heat::HeatUp(at(90));
    let mut bench = Bench::new(60);
    let good = bench.seen;
    assert_eq!(bench.levels::<9>(heat).last(), Some(&0), "finished");
    bench.seen = Seen { boiler: None, ..good };
    assert_eq!(bench.step(Heat::Off), Level::OFF, "a gap");
    assert!(!bench.heater.is_ready(), "nothing demanded");
    assert_eq!(bench.step(heat), Level::OFF, "still a gap");
    bench.seen = good;
    assert_eq!(bench.step(heat), Level::FULL, "a new demand");
}

#[test]
fn the_heater_needs_200_v() {
    for (volts, level) in [(199, 0), (200, 10)] {
        let mut bench = Bench::new(20);
        bench.seen.mains = mains(volts);
        assert_eq!(bench.levels(Heat::Hold(at(95))), [level; 3], "{volts} V");
    }
}

#[test]
fn the_boiler_is_ready_38_counts_below_the_target() {
    for (raw, is_ready) in [(500, false), (501, true), (600, true)] {
        let mut bench = Bench::new(20);
        bench.seen.boiler = Some(Reading::new(raw));
        bench.step(Heat::Hold(Reading::new(538)));
        assert_eq!(bench.heater.is_ready(), is_ready, "{raw}");
    }
}

#[test]
fn a_boiler_with_a_slow_sensor_keeps_its_temperature() {
    // Heat demand, steps of 10 ms, flow in µl per 10 ms and bounds in °C.
    let hold = Heat::Hold(at(90));
    let steam = Heat::Steam(at(145));
    for lag in [1_000, 4_000, 7_000] {
        let mut bench = Bench::new(20);
        let mut plant = Plant::new(20);
        plant.lag = lag;
        let mut water = Stream::default();
        let mut pulses = 0;
        let mut bounds = Vec::new();
        for (heat, steps, flow, pattern) in [
            (hold, 18_000, 0, None),
            (Heat::Flow(at(95)), 4_000, 25, Some(Pattern::Water)),
            (Heat::SteamUp(at(145)), 6_000, 0, None),
            (steam, 6_000, 3, Some(Pattern::Steam)),
        ] {
            let mut range = (i64::MAX, 0_i64);
            for step in 0_u32..steps {
                if let Some(running) = pattern {
                    water.feed(bench.now, running, flow);
                    let known = water.state().pulses;
                    let fresh = known.strict_sub(mem::replace(&mut pulses, known));
                    bench = bench.wet(running, water.state().rate);
                    bench.seen.pulses = fresh;
                }
                bench.seen.boiler = Some(plant.reading());
                let level = bench.step(heat);
                let energy = i64::from(level.get()).strict_mul(1_399).strict_div(10);
                plant.step(10, energy, flow.into(), heat.is_steam());
                if step > 2_000 {
                    let (low, high) = range;
                    range = (low.min(plant.water), high.max(plant.water));
                }
            }
            bounds.push((range.0.strict_div(1_000_000), range.1.strict_div(1_000_000)));
        }
        let limits = [(65, 95), (88, 100), (95, 156), (115, 150)];
        for ((low, high), (least, most)) in bounds.iter().copied().zip(limits) {
            assert!(low >= least && high <= most, "{lag} ms: {bounds:?}");
        }
    }
    assert_eq!(pulse(Pattern::Steam), 111, "the pulses of the steam");
}

#[test]
fn a_heat_up_waits_while_the_guard_permits_no_heat() {
    let heat = Heat::HeatUp(at(90));
    for (boiler, volts) in [(at(20), 199), (at(20), 266), (Reading::new(29), 230)] {
        let mut bench = Bench::new(20);
        bench.seen = Seen { boiler: Some(boiler), mains: mains(volts), ..bench.seen };
        for _ in 0_i32..10_000_i32 {
            assert_eq!(bench.step(heat), Level::OFF, "{boiler:?} at {volts} V: no heat");
        }
        assert!(!bench.heater.is_ready(), "{boiler:?} at {volts} V: not ready");
        bench.seen = Seen { boiler: Some(at(20)), mains: mains(230), ..bench.seen };
        assert_eq!(bench.step(heat), Level::FULL, "{boiler:?} at {volts} V: it heats afterwards");
    }
}

#[test]
fn the_observer_sees_the_boiler_before_its_sensor() {
    let mut bench = Bench::new(20);
    let mut plant = Plant::new(20);
    plant.lag = 12_000;
    for _ in 0_i32..1_500_i32 {
        bench.seen.boiler = Some(plant.reading());
        let level = bench.step(Heat::Hold(at(130)));
        plant.step(10, i64::from(level.get()).strict_mul(1_399).strict_div(10), 0, false);
    }
    let shown = plant.reading().temperature();
    let known = bench.heater.observer.body(shown);
    let real: i32 = plant.water.strict_div(10_000).saturating_cast();
    let [near, far] = [known, shown].map(|value| value.hundredths().abs_diff(real));
    assert!(near.strict_mul(2) < far, "known {known:?}, shown {shown:?}, real {real}");
}

#[test]
fn a_heat_up_for_steam_is_not_forgotten() {
    for next in [Heat::HeatUp(at(97)), Heat::SteamUp(at(145))] {
        let mut bench = Bench::new(90);
        // The plant does not lose its water.
        bench.seen.evaporation = Evaporation::Steam;
        let mut plant = Plant::new(90);
        plant.lag = 6_000;
        let mut hottest = 0;
        for (heat, steps) in [(Heat::SteamUp(at(145)), 500_u32), (Heat::Hold(at(95)), 200), (next, 2_000)] {
            for _ in 0..steps {
                bench.seen.boiler = Some(plant.reading());
                let level = bench.step(heat);
                plant.step(10, i64::from(level.get()).strict_mul(1_399).strict_div(10), 0, false);
                hottest = hottest.max(plant.water);
            }
        }
        let limit = if next.is_steam() { 150_000_000 } else { 118_000_000 };
        assert!(hottest < limit, "{next:?}: {hottest}");
    }
}
