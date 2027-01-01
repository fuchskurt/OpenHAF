//! Defects at many moments of each program.

use super::support::{
    CASES,
    LONG_CASES,
    READY,
    STANDBY,
    course,
    inject,
    known,
    launch,
    moments,
    phases,
    ready,
    scaled,
    turn_on,
};
use crate::{
    bench::Bench,
    boiler::Build,
    defect::{Defect, Sensor, Task},
    machine::Model,
    monitor::Last,
    random::Random,
};
use alloc::{format, string::String};
use ecam_model::{
    demand::{Heat, Pattern, Stroke},
    fault::Fault,
    units::Temperature,
    view::Step,
};

/// Highest temperature of a boiler whose sensor and triac work. The heater is
/// off from 160 °C, which the sensor shows later.
const HOTTEST: Temperature = Temperature::from_degrees(165);
/// How much longer short gaps may make the time with power, in ms: a tick of
/// the regulator. The shortest heat-up takes 5.1 s.
const TOLERATED: u32 = 1_000;
/// Highest temperature of a boiler with a broken sensor, below the 192 °C of
/// its fuses.
const FUSES: Temperature = Temperature::from_degrees(185);
/// Highest temperature without fuses of a boiler whose sensor fails while water
/// or steam flows, as `docs/safety.md` gives it. Only the fuses protect it.
const UNFUSED: Temperature = Temperature::new(26_500);
/// Longest time in ms until a program ends that waits for the user.
const PATIENCE: u32 = 1_000_000;
/// Longest time in ms for the 5 ml of cold water after a boiler fault during
/// steam, 4 s and the time until the pins follow.
const COOLING: u32 = 4_300;
/// Most cold water after a boiler fault in millilitres: 5 ml, with the error of
/// the flow meter and the pulses that follow the pump.
const COOLED: i64 = 7;
/// Longest pause in ms of a pump that still works.
const PAUSE: u32 = 1_250;

/// Longest times in ms with a load on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Longest {
    /// Motor of the brew unit.
    brew: u32,
    /// Heater for flowing water while nothing flows.
    dry:  u32,
    /// Pump.
    pump: u32,
}

/// Run `visit` for machines with `defect` at `count` moments of each program.
/// It gets the machine, a name for messages and the time of the defect.
fn each<F>(seeds: u32, count: u32, defect: Defect, mut visit: F)
where
    F: FnMut(Bench, &str, u32),
{
    for seed in 0..scaled(seeds) {
        // Each defect has machines and moments of its own.
        let salt = format!("{defect:?}").bytes().fold(seed, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into()));
        let mut random = Random::new(salt);
        let machine = ready(salt.wrapping_rem(100_000));
        for case in &CASES {
            for mut bench in moments(&machine, case, count, &mut random) {
                let name = place(&bench, case.name, defect);
                let at = bench.now();
                inject(&mut bench, defect);
                visit(bench, &name, at);
            }
        }
    }
}

/// Run `bench` for `time` ms and get the longest times of its loads.
fn follow(bench: &mut Bench, time: u32) -> Longest {
    let mut longest = Longest::default();
    let mut starts: (Option<u32>, Option<u32>, Option<u32>) = (None, None, None);
    let mut last_pump = 0;
    for _ in 0..time {
        bench.step();
        let now = bench.now();
        let Last { brew, grinder: _, heater, pump, relay: _, valve: _ } = bench.last();
        starts.0 = (brew == now).then(|| starts.0.unwrap_or(now));
        if pump == now {
            last_pump = now;
        }
        starts.1 = (now.saturating_sub(last_pump) < PAUSE).then(|| starts.1.unwrap_or(now));
        starts.2 = matches!(bench.demand().heat, Heat::Flow(_)).then(|| starts.2.unwrap_or(now));
        let since = |start: Option<u32>, end: u32| start.map_or(0, |from| end.saturating_sub(from));
        longest.brew = longest.brew.max(since(starts.0, now));
        longest.pump = longest.pump.max(since(starts.1, last_pump));
        longest.dry = longest.dry.max(since(starts.2, heater));
    }
    longest
}

/// Run `bench` for up to `limit` ms until it is idle, and get the time with
/// power in the boiler.
fn heat(bench: &mut Bench, limit: u32) -> u32 {
    let mut time = 0_u32;
    bench.run_until(limit, |seen| {
        time = time.strict_add((seen.last().heater == seen.now()).into());
        seen.is_idle()
    });
    time
}

/// Whether `bench` makes steam, after which a boiler fault lets cold water
/// flow.
fn has_steam(bench: &Bench) -> bool { bench.demand().heat.is_steam() }

/// Describe `bench` for messages.
fn place(bench: &Bench, program: &str, defect: Defect) -> String {
    let view = bench.view();
    let model = bench.machine_model();
    format!("{defect:?} in {program} at step {:?} after {} ms on {model:?}", view.step, bench.now())
}

/// Check what holds with every defect.
fn check(bench: &Bench, name: &str, hottest: Temperature) {
    assert_eq!(bench.breaches(), [], "{name} keeps all rules");
    assert!(bench.hottest() < hottest, "{name} heats to {:?}", bench.hottest());
}

#[test]
fn a_task_that_stands_still_turns_all_loads_off() {
    // Permit, demand and inputs last 300 ms and the pins follow within 20 ms.
    // The task of the half waves only stops with a restart, after 200 ms of
    // patience, a check each 50 ms and 500 ms of the watchdog.
    for (defect, limit) in [
        (Defect::Hang, 520),
        (Defect::Stopped(Task::Control), 340),
        (Defect::Stopped(Task::Converter), 340),
        (Defect::Stopped(Task::Guard), 340),
        (Defect::Stopped(Task::Power), 820),
        (Defect::Stopped(Task::Supervisor), 520),
    ] {
        each(1, 2, defect, |mut bench, name, at| {
            let is_blind = defect == Defect::Stopped(Task::Converter);
            // Without readings the boiler counts as broken.
            let pump = if is_blind && has_steam(&bench) { COOLING } else { limit };
            bench.run(20_000);
            // The relay of the brew unit waits for the motor.
            let relay = if is_blind { pump.max(1_800) } else { limit };
            let last = bench.last();
            assert!(last.dry_triacs() <= at.strict_add(limit), "{name}: {last:?}");
            assert!(last.pump <= at.strict_add(pump), "{name}: {last:?}");
            assert!(last.loads() <= at.strict_add(relay), "{name}: {last:?}");
            assert_eq!(bench.resets(), 1, "{name}: the watchdog restarts the chip");
            assert_eq!(bench.view().function, STANDBY, "{name}: off after the restart");
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn defects_in_long_programs_turn_all_loads_off() {
    for seed in 0..scaled(1) {
        let mut random = Random::new(seed.strict_add(900));
        let machine = ready(seed.strict_add(900));
        for case in &LONG_CASES {
            let places = course(&machine, case, &mut random);
            for (defect, limit) in [
                (Defect::ContainerMissing, 700),
                (Defect::CrossingsLost, 130),
                (Defect::Hang, 520),
                (Defect::MainsLost, 130),
                (Defect::Sensor(Sensor::Open), 1_800),
                (Defect::Sensor(Sensor::Shorted), 1_800),
                (Defect::Silent, 11_600),
                (Defect::Stopped(Task::Control), 340),
                (Defect::Stopped(Task::Guard), 340),
                (Defect::Stopped(Task::Power), 820),
                (Defect::TankMissing, 700),
            ] {
                let last = u32::try_from(places.len()).unwrap_or(1).saturating_sub(1);
                let index = random.between(0, last).saturating_cast::<usize>();
                let Some(mut bench) = places.get(index).cloned() else { continue };
                let name = place(&bench, case.name, defect);
                let at = bench.now();
                inject(&mut bench, defect);
                bench.run(20_000);
                let Last { brew, grinder, heater: _, pump, relay, valve: _ } = bench.last();
                // An open machine keeps the valves of the pauses in the
                // descaling.
                let is_open = matches!(defect, Defect::ContainerMissing | Defect::TankMissing);
                let latest = if is_open { brew.max(grinder).max(pump).max(relay) } else { bench.last().loads() };
                assert!(latest <= at.strict_add(limit), "{name}: {:?}", bench.last());
                check(&bench, &name, HOTTEST);
            }
        }
    }
}

#[test]
fn defects_of_water_and_mechanics_in_long_programs_keep_all_rules() {
    for seed in 0..scaled(1) {
        let mut random = Random::new(seed.strict_add(950));
        let machine = ready(seed.strict_add(950));
        for case in &LONG_CASES {
            for bench in course(&machine, case, &mut random) {
                let defects = [
                    Defect::Blocked,
                    Defect::Chatter(25),
                    Defect::Home(false),
                    Defect::MeterDead,
                    Defect::MotorDead,
                    Defect::Pressed(true),
                    Defect::PumpDead,
                ];
                let index = random.between(0, 20).saturating_cast::<usize>();
                let Some(&defect) = defects.get(index) else { continue };
                let name = place(&bench, case.name, defect);
                let mut broken = bench;
                inject(&mut broken, defect);
                broken.run(60_000);
                check(&broken, &name, HOTTEST);
            }
        }
    }
}

#[test]
fn stale_inputs_turn_all_loads_off() {
    each(1, 2, Defect::Stopped(Task::Switches), |mut bench, name, at| {
        bench.run(20_000);
        assert!(bench.last().loads() <= at.strict_add(900), "{name}: {:?}", bench.last());
        assert_eq!(bench.resets(), 1, "{name}: the watchdog restarts the chip");
        check(&bench, name, HOTTEST);
    });
}

#[test]
fn an_open_or_shorted_sensor_turns_all_loads_off() {
    for sensor in [Sensor::Open, Sensor::Shorted] {
        each(1, 2, Defect::Sensor(sensor), |mut bench, name, at| {
            let is_cooled = has_steam(&bench);
            bench.run(240);
            let pumped = bench.pumped();
            bench.run(19_760);
            let last = bench.last();
            assert!(last.dry_triacs() <= at.strict_add(240), "{name}: {last:?}");
            let (pump, loads) = if is_cooled { (COOLING, COOLING) } else { (240, 1_800) };
            assert!(last.pump <= at.strict_add(pump), "{name}: {last:?}");
            assert!(last.loads() <= at.strict_add(loads), "{name}: {last:?}");
            assert!(bench.pumped().strict_sub(pumped) <= COOLED, "{name}: at most 5 ml");
            assert_eq!(bench.fault(), Some(Fault::BoilerSensor), "{name}: known");
            // A command does not help.
            bench.start(0x6D, None);
            bench.run(3_000);
            assert_eq!(bench.last(), last, "{name}: nothing starts again");
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn lost_mains_turn_all_loads_off_and_nothing_starts_by_itself() {
    for (defect, limit) in [(Defect::MainsLost, 10), (Defect::CrossingsLost, 60)] {
        each(1, 2, defect, |mut bench, name, at| {
            bench.run(2_000);
            assert!(bench.last().triacs() <= at.strict_add(limit), "{name}: {:?}", bench.last());
            assert!(bench.last().loads() <= at.strict_add(130), "{name}: {:?}", bench.last());
            let last = bench.last();
            bench.mend();
            bench.run(20_000);
            assert_eq!(bench.last(), last, "{name}: nothing starts when the mains return");
            assert_eq!(bench.resets(), 0, "{name}: no restart");
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn noise_and_wrong_voltages_keep_all_rules() {
    each(1, 1, Defect::Noise, |mut bench, name, _| {
        bench.run(20_000);
        check(&bench, name, HOTTEST);
    });
    for volts in [150, 195, 275, 300] {
        each(1, 1, Defect::Voltage(volts), |mut bench, name, at| {
            bench.run(30_000);
            // The mean of the voltage needs its time.
            let is_off = bench.last().heater <= at.strict_add(1_000);
            assert!(is_off, "{name}: {:?}", bench.last());
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn a_wrong_reading_of_the_voltage_does_not_overheat_the_boiler() {
    for (volts, is_heated) in [(115, false), (195, false), (205, true), (260, true)] {
        each(1, 1, Defect::Shown(volts), |mut bench, name, at| {
            bench.run(30_000);
            assert!(is_heated || bench.last().heater <= at.strict_add(1_000), "{name}: {:?}", bench.last());
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn an_open_machine_stops_and_goes_on_as_the_original_does() {
    for defect in [Defect::TankMissing, Defect::ContainerMissing] {
        each(1, 3, defect, |mut bench, name, at| {
            let is_pouring =
                bench.demand().pump.is_some() && ["hot water", "long steam"].iter().any(|own| name.contains(own));
            bench.run(33_000);
            let Last { brew, grinder, heater: _, pump, relay, valve: _ } = bench.last();
            assert!(brew.max(grinder).max(pump) <= at.strict_add(150), "{name}: {:?}", bench.last());
            assert!(relay <= at.strict_add(700), "{name}: {:?}", bench.last());
            let pumped = bench.pumped();
            bench.mend();
            bench.run(60_000);
            // Water and steam at the outlet end. Rinses and coffee go on.
            assert!(!is_pouring || bench.pumped() == pumped, "{name}: no water at the outlet");
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn water_that_has_evaporated_in_an_open_machine_gets_no_heat_again() {
    let build = Model {
        boiler:    Build {
            capacity: 237,
            content: 954_546,
            lag: 2_471,
            loss: 257,
            metal: 4_101,
            sensor: 5_852,
            stirred: 3_515,
            transfer: 15,
            ..Build::default()
        },
        degrees:   15,
        empty:     483,
        grinding:  5,
        half_wave: 8_333,
        meter:     98,
        offset:    473,
        ohms:      34_182,
        position:  390,
        resisted:  60,
        speed:     128,
        strength:  506,
        volts:     253,
    };
    let mut machine = Bench::new(build, &known(), phases(&mut Random::new(5)), 5);
    machine.run(1_000);
    turn_on(&mut machine);
    let foams = CASES.iter().filter(|case| case.name == "coffee before cold foam");
    for case in foams {
        let mut bench = machine.clone();
        launch(&mut bench, case);
        let is_ejecting = |seen: &Bench| {
            let is_home = seen.demand().brew.is_some_and(|order| order.task == Stroke::Home);
            is_home && seen.view().step == Step::Finish
        };
        assert!(bench.run_until(200_000, is_ejecting), "the coffee is over");
        while is_ejecting(&bench) {
            let mut open = bench.clone();
            inject(&mut open, Defect::ContainerMissing);
            open.run(33_000);
            open.mend();
            open.run(60_000);
            check(&open, &place(&bench, case.name, Defect::ContainerMissing), HOTTEST);
            bench.run(500);
        }
    }
}

#[test]
fn a_silent_control_board_ends_the_program() {
    each(1, 2, Defect::Silent, |mut bench, name, at| {
        bench.run(3_100);
        let pumped = bench.pumped();
        bench.run(8_900);
        let last = bench.last();
        // Switching off is what a silent control board leads to.
        let limit = if name.contains("switching off") { 10_100 } else { 3_100 };
        assert!(last.grinder <= at.strict_add(limit), "{name}: {last:?}");
        // A few millilitres eject the coffee that is already ground.
        let is_ejecting = bench.pumped().strict_sub(pumped) <= 20;
        assert!(last.pump <= at.strict_add(limit) || is_ejecting, "{name}: {last:?}");
        assert!(last.triacs() <= at.strict_add(10_100), "{name}: {last:?}");
        assert!(last.loads() <= at.strict_add(11_600), "{name}: {last:?}");
        assert_eq!(bench.view().function, STANDBY, "{name}: off");
        check(&bench, name, HOTTEST);
    });
}

#[test]
fn without_water_pump_and_heater_stop() {
    for defect in [Defect::MeterDead, Defect::PumpDead] {
        each(1, 2, defect, |mut bench, name, _| {
            // Two windows of the steam pattern, or of the one that cools the
            // boiler without heat.
            let is_cooling = bench.demand().pump.is_some_and(|order| order.task.pattern == Pattern::Chill);
            let most = if is_cooling { 10_100 } else { 8_100 };
            let longest = follow(&mut bench, 60_000);
            assert!(longest.pump <= most, "{name}: {longest:?}");
            // The heater works through the pause of a pattern, at most 124 half
            // waves.
            assert!(longest.dry <= 1_760, "{name}: {longest:?}");
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn a_short_gap_does_not_heat_the_boiler_twice() {
    for seed in 0..scaled(2) {
        let machine = ready(seed.strict_add(300));
        let mut random = Random::new(seed);
        for case in CASES.iter().filter(|case| matches!(case.name, "coffee with milk" | "long steam")) {
            for (defect, time) in [
                (Defect::CrossingsLost, 10),
                (Defect::MainsLost, 40),
                (Defect::MainsLost, 100),
                (Defect::Sensor(Sensor::Open), 50),
                (Defect::Sensor(Sensor::Shorted), 50),
            ] {
                for mut bench in moments(&machine, case, 12, &mut random) {
                    let name = place(&bench, case.name, defect);
                    let whole = heat(&mut bench.clone(), 300_000);
                    let mut heated = 0_u32;
                    for _ in 0_i32..3_i32 {
                        bench.damage(defect);
                        heated = heated.strict_add(heat(&mut bench, time));
                        bench.mend();
                        heated = heated.strict_add(heat(&mut bench, 2_000));
                    }
                    heated = heated.strict_add(heat(&mut bench, 300_000));
                    assert!(bench.is_idle(), "{name}: ends");
                    assert_eq!(bench.fault(), None, "{name}: nothing is broken");
                    let most = whole.strict_add(TOLERATED);
                    assert!(heated <= most, "{name}: {heated} ms with power instead of {whole} ms");
                    check(&bench, &name, HOTTEST);
                }
            }
        }
    }
}

#[test]
fn a_brew_unit_that_hangs_for_a_moment_makes_the_coffee() {
    let machine = ready(1);
    let mut random = Random::new(1);
    for case in CASES.iter().take(1) {
        let mut whole = machine.clone();
        launch(&mut whole, case);
        assert!(whole.run_until(300_000, Bench::is_idle), "{} ends", case.name);
        for time in [300, 700, 2_000] {
            for mut bench in moments(&machine, case, 24, &mut random) {
                let name = place(&bench, case.name, Defect::Blocked);
                bench.damage(Defect::Blocked);
                bench.run(time);
                bench.mend();
                assert!(bench.run_until(300_000, Bench::is_idle), "{name}: ends");
                assert_eq!(bench.view().function, READY, "{name}: nobody has to take the unit out");
                assert!(bench.pumped().abs_diff(whole.pumped()) <= 2, "{name}: {} ml", bench.pumped());
                check(&bench, &name, HOTTEST);
            }
        }
    }
}

#[test]
fn a_brew_unit_that_does_not_move_loses_its_motor() {
    for defect in [Defect::Blocked, Defect::MotorDead] {
        each(1, 2, defect, |mut bench, name, _| {
            let longest = follow(&mut bench, 40_000);
            // A dead motor coasts for up to 300 ms with edges of the encoder.
            assert!(longest.brew <= 1_100, "{name}: {longest:?}");
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn broken_switches_of_the_brew_unit_end_the_movement() {
    for defect in [Defect::Home(false), Defect::Home(true), Defect::Pressed(false), Defect::Pressed(true)] {
        each(1, 1, defect, |mut bench, name, _| {
            let longest = follow(&mut bench, 40_000);
            assert!(longest.brew <= 9_100, "{name}: {longest:?}");
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn a_flow_meter_that_counts_noise_does_not_overheat_the_boiler() {
    for gap in [15, 25, 40] {
        each(1, 1, Defect::Chatter(gap), |mut bench, name, _| {
            bench.run(40_000);
            check(&bench, name, HOTTEST);
        });
    }
}

#[test]
fn a_program_that_nobody_continues_ends() {
    for defect in [Defect::Blocked, Defect::PumpDead] {
        let machine = ready(3);
        let mut random = Random::new(7);
        for case in CASES.iter().take(1) {
            for mut bench in moments(&machine, case, 2, &mut random) {
                let name = place(&bench, case.name, defect);
                inject(&mut bench, defect);
                assert!(bench.run_until(PATIENCE, Bench::is_idle), "{name}: ends");
                check(&bench, &name, HOTTEST);
            }
        }
    }
}

#[test]
fn a_fault_of_the_boiler_outlasts_the_watchdog() {
    let mut bench = ready(1);
    inject(&mut bench, Defect::Sensor(Sensor::Open));
    assert!(bench.run_until(5_000, |machine| machine.fault().is_some()), "the guard knows it");
    bench.mend();
    inject(&mut bench, Defect::Hang);
    bench.run(5_000);
    assert_eq!(bench.resets(), 1, "the watchdog restarts the chip");
    let start = bench.now();
    bench.run(60_000);
    assert_eq!(bench.fault(), Some(Fault::BoilerSensor), "still known");
    assert!(bench.last().heater <= start, "no heat: {:?}", bench.last());
}

#[test]
fn a_shorted_triac_is_known_while_the_machine_waits() {
    for seed in 0..scaled(2) {
        let mut bench = ready(seed);
        inject(&mut bench, Defect::TriacShorted);
        let is_known = bench.run_until(90_000, |machine| machine.fault().is_some());
        assert!(is_known, "machine {seed} knows it: {:?}", bench.boiler());
        assert!(bench.fault().is_some_and(Fault::is_permanent), "{:?}", bench.fault());
        let last = bench.last();
        bench.run(5_000);
        assert_eq!(bench.last().pump, last.pump, "machine {seed} pumps no water into the hot boiler");
        assert_eq!(bench.breaches(), [], "machine {seed} keeps all rules");
    }
}

#[test]
fn a_broken_sensor_does_not_overheat_a_waiting_boiler() {
    for seed in 0..scaled(1) {
        let machine = ready(seed.strict_add(20));
        let stuck = [8_u16, 24, 60].map(|lower| Sensor::Stuck(machine.sensor().saturating_sub(lower)));
        for sensor in [Sensor::Detached, Sensor::Loose(60)].into_iter().chain(stuck) {
            let mut bench = machine.clone();
            inject(&mut bench, Defect::Sensor(sensor));
            bench.run_until(300_000, |other| other.fault().is_some());
            check(&bench, &format!("{sensor:?} on machine {seed}"), FUSES);
        }
    }
}

#[test]
fn the_heat_ends_with_a_broken_sensor_and_flow() {
    for lower in [0_u16, 4, 8, 20, 60] {
        for seed in 0..scaled(1) {
            let mut random = Random::new(seed);
            let machine = ready(seed.strict_add(1));
            for case in CASES.iter().filter(|case| matches!(case.name, "coffee with milk" | "hot water" | "long steam"))
            {
                for mut bench in moments(&machine, case, 3, &mut random) {
                    let sensor =
                        if lower == 0 { Sensor::Detached } else { Sensor::Stuck(bench.sensor().saturating_sub(lower)) };
                    let name = place(&bench, case.name, Defect::Sensor(sensor));
                    inject(&mut bench, Defect::Sensor(sensor));
                    let is_over = bench.run_until(200_000, |other| other.fault().is_some() || other.is_idle());
                    assert!(is_over, "{name}: the guard or the program ends the heat");
                    // The guard can find the fault after the program, too.
                    bench.run_until(10_000, |other| other.fault().is_some());
                    let was_faulty = bench.fault().is_some();
                    let last = bench.last().heater;
                    bench.run(1_000);
                    let is_off = bench.last().heater <= last.saturating_add(100);
                    assert!(is_off || !was_faulty, "{name}: the fault keeps it off");
                    check(&bench, &name, UNFUSED);
                }
            }
        }
    }
}
