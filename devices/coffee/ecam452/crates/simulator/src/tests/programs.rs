//! Programs of a good machine.

use super::support::{
    CASES,
    Case,
    LONG_CASES,
    LONGEST,
    MEASURED,
    MISSED,
    READY,
    SAVING,
    STANDBY,
    START,
    SWITCH_ON,
    SWITCHES,
    WEIGHED,
    known,
    launch,
    model,
    phases,
    ready,
    ready_with,
    scaled,
    turn_on,
};
use crate::{bench::Bench, boiler::Build, defect::Defect, machine::Model, random::Random};
use ecam_model::{
    command::{Command, Recipe},
    demand::{Heat, Pattern, Stroke},
    observation::Accessory,
    record::Record,
    settings::Storage,
    thermistor::Reading,
    units::{Milligrams, Millilitres, Temperature},
    view::{Alarm, Function, Question, Step},
};

/// Highest temperature of a boiler without a defect, the limit of the guard.
const HOTTEST: Temperature = Temperature::from_degrees(160);
/// Alarms that a good machine does not have.
pub const ALARMS: [Alarm; 7] = [
    Alarm::BoilerSensor,
    Alarm::BrewUnit,
    Alarm::BrewUnitMissing,
    Alarm::Service,
    Alarm::TooFine,
    Alarm::TooMuchCoffee,
    Alarm::WaterCircuit,
];

/// Check that `bench` has no fault after `name`.
pub fn check(bench: &Bench, name: &str) {
    let model = bench.machine_model();
    assert_eq!(bench.fault(), None, "{name} without a fault: {model:?}");
    assert_eq!(bench.breaches(), [], "{name} keeps all rules: {model:?}");
    assert_eq!(bench.refused(), [], "{name} writes only what the original accepts: {model:?}");
    assert_eq!(bench.resets(), 0, "{name} without a restart: {model:?}");
    assert!(bench.hottest() < HOTTEST, "{name} heats to {:?}: {model:?}", bench.hottest());
    for alarm in ALARMS {
        assert!(!bench.view().alarms.contains(alarm), "{name} without {alarm:?}: {model:?}");
    }
}

#[test]
fn every_machine_runs_all_programs() {
    for seed in 0..scaled(3) {
        let mut random = Random::new(seed);
        let mut bench = ready(seed);
        check(&bench, "switching on");
        for case in &CASES {
            let before = bench.pumped();
            launch(&mut bench, case);
            assert_eq!(bench.view().function, case.function(), "{} starts on machine {seed}", case.name);
            assert!(bench.run_until(400_000, Bench::is_idle), "{} ends on machine {seed}", case.name);
            let end = if case.name == "switching off" { STANDBY } else { READY };
            assert_eq!(bench.view().function, end, "{} ends well on machine {seed}", case.name);
            check(&bench, case.name);
            let model = bench.machine_model();
            assert!(bench.pumped() > before, "{} pumps on machine {seed}: {model:?}", case.name);
            bench.run(random.between(0, 20_000));
        }
        assert!(bench.is_off(), "machine {seed} is off at the end");
    }
}

#[test]
fn cold_water_is_no_fault_of_the_boiler() {
    let [_, _, coffee, ..] = CASES;
    let recipe = coffee.recipe.map(|usual| Recipe { coffee: Millilitres::new(250), ..usual });
    for seed in 0..scaled(6) {
        let mut random = Random::new(seed);
        let usual = model(&mut random);
        // The flow meter counts a tenth too little.
        let build = Model { boiler: Build { inlet: 5_000_000, ..usual.boiler }, meter: 110, ..usual };
        let mut bench = Bench::new(build, &known(), phases(&mut random), seed);
        bench.run(1_000);
        turn_on(&mut bench);
        launch(&mut bench, &Case { recipe, ..coffee });
        assert!(bench.run_until(400_000, Bench::is_idle), "the coffee ends on machine {seed}");
        check(&bench, "a long coffee with cold water");
    }
}

#[test]
fn a_weak_supply_still_makes_long_steam() {
    let [_, _, _, _, _, _, _, steam, ..] = CASES;
    for volts in [207, 215, 225] {
        let mut random = Random::new(volts.into());
        let build = Model { ohms: 41_500, strength: 495, volts, ..model(&mut random) };
        let mut bench = Bench::new(build, &known(), phases(&mut random), volts.into());
        bench.run(1_000);
        turn_on(&mut bench);
        launch(&mut bench, &steam);
        // The boiler and its first steam need up to 60 s.
        bench.run(60_000);
        while matches!(bench.demand().heat, Heat::Steam(_)) {
            assert!(bench.boiler() > Temperature::from_degrees(105), "{volts} V: {:?}", bench.boiler());
            bench.step();
        }
        assert!(bench.run_until(60_000, Bench::is_idle), "{volts} V: it ends");
        check(&bench, "long steam");
    }
}

#[test]
fn a_machine_that_waits_stays_warm_and_turns_itself_off() {
    let mut saving = known();
    assert_eq!(saving.apply(Record::SetBits(SWITCHES, SAVING)), Ok(()), "a machine that saves energy");
    for (seed, (parameters, lowest)) in
        (100..).zip([(known(), 80), (saving, 40)].into_iter().cycle().take(scaled(2).saturating_cast()))
    {
        let mut bench = ready_with(seed, &parameters);
        bench.run(180_000);
        while bench.view().function == READY {
            let boiler = bench.boiler();
            let is_warm = (Temperature::from_degrees(lowest)..Temperature::from_degrees(100)).contains(&boiler);
            assert!(is_warm, "machine {seed} waits with {boiler:?}: {:?}", bench.machine_model());
            bench.run(1_000);
        }
        assert!(bench.now() < 1_200_000, "machine {seed} turns itself off after 14 minutes");
        assert!(bench.run_until(120_000, |machine| machine.view().function == STANDBY), "machine {seed} ends");
        let off = bench.now();
        bench.run(60_000);
        assert!(bench.last().loads() <= off, "nothing happens in standby");
        assert!(!bench.is_supplied(), "the auxiliary supply is off");
        check(&bench, "waiting");
    }
}

#[test]
fn every_machine_runs_all_long_programs() {
    for seed in 0..scaled(2) {
        let mut bench = ready(seed.strict_add(300));
        for case in &LONG_CASES {
            // The solution needs a full tank.
            bench.fill();
            launch(&mut bench, case);
            let model = *bench.machine_model();
            assert_eq!(bench.view().function, case.function(), "{} starts on {model:?}", case.name);
            assert!(bench.run_until(LONGEST, Bench::is_idle), "{} ends on {model:?}", case.name);
            check(&bench, case.name);
            let settings = bench.settings();
            match case.name {
                "descaling" => assert!(!settings.is_descaling && settings.scale == 0, "descaled: {settings:?}"),
                "emptying" => assert!(settings.is_new, "it needs a new filling: {settings:?}"),
                "filter" => assert!(settings.has_filter, "a new filter: {settings:?}"),
                _ => {},
            }
            bench.run(3_000);
            if bench.view().function == STANDBY && !settings.is_new {
                turn_on(&mut bench);
            }
        }
    }
}

#[test]
fn a_new_machine_is_filled_first() {
    for seed in 0..scaled(3) {
        let mut random = Random::new(seed.strict_add(400));
        let mut parameters = known();
        assert_eq!(parameters.apply(Record::SetBits(START, 1)), Ok(()), "a new machine");
        let build = model(&mut random);
        let mut bench = Bench::new(build, &parameters, phases(&mut random), seed);
        bench.fit(Accessory::Spout);
        bench.run(1_000);
        bench.start(SWITCH_ON, None);
        bench.run(100);
        assert!(!bench.is_idle(), "it asks first");
        assert!(bench.run_until(400_000, Bench::is_idle), "it ends on {build:?}");
        check(&bench, "first filling");
        assert!(bench.pumped() >= 90, "{} ml on {build:?}", bench.pumped());
        bench.run(3_000);
        assert!(!bench.settings().is_new, "filled");
        if bench.view().function == STANDBY {
            turn_on(&mut bench);
        }
        check(&bench, "switching on");
    }
}

#[test]
fn the_user_gets_more_coffee() {
    let [espresso, ..] = CASES;
    for seed in 0..scaled(2) {
        let machine = ready(seed.strict_add(500));
        let mut pumped = [0_i64; 2];
        for (volume, is_more) in pumped.iter_mut().zip([false, true]) {
            let mut bench = machine.clone();
            let before = bench.pumped();
            launch(&mut bench, &espresso);
            for _ in 0_u32..1_000 {
                if bench.is_idle() {
                    break;
                }
                if is_more && bench.view().step == Step::More && bench.view().coffee > Millilitres::ZERO {
                    bench.send(Command::More);
                }
                bench.run(200);
            }
            assert!(bench.is_idle(), "it ends: {:?}", bench.machine_model());
            check(&bench, "more coffee");
            *volume = bench.pumped().strict_sub(before);
        }
        let [plain, more] = pumped;
        assert!(more > plain.strict_add(100), "{plain} ml and {more} ml");
    }
}

#[test]
fn the_cleaning_starts_when_the_container_is_turned() {
    let mut bench = ready(600);
    let [_, _, _, _, milk, ..] = CASES;
    launch(&mut bench, &milk);
    assert!(bench.run_until(400_000, Bench::is_idle), "the milk ends");
    assert!(bench.view().alarms.contains(Alarm::MilkDirty), "it is dirty");
    bench.fit(Accessory::HotMilkCleaning);
    bench.run(1_000);
    assert_eq!(bench.view().function, Function::Cleaning, "it asks");
    assert!(bench.run_until(200_000, Bench::is_idle), "it ends");
    assert!(!bench.view().alarms.contains(Alarm::MilkDirty), "clean");
    check(&bench, "cleaning");
}

#[test]
fn a_restart_keeps_what_was_learned_and_counted() {
    let mut bench = ready(800);
    let [espresso, ..] = CASES;
    launch(&mut bench, &espresso);
    assert!(bench.run_until(200_000, Bench::is_idle), "a coffee");
    assert_eq!(bench.settings().storage, Storage::Pending);
    assert!(bench.run_until(5_000, |seen| seen.settings().storage == Storage::Stored), "both copies verified");
    let before = bench.settings();
    assert!(before.grounds > 0 && before.scale > 0 && before.strokes.is_some(), "{before:?}");
    bench.damage(Defect::Hang);
    bench.run(3_000);
    assert_eq!((bench.resets(), bench.settings()), (1, before), "nothing is lost");
}

#[test]
fn a_pot_with_much_coffee_is_no_fault() {
    for dose in [12_500, 14_000] {
        let mut bench = ready(5);
        let case = Case {
            accessory: Accessory::None,
            code:      0x06,
            name:      "pot",
            recipe:    CASES[0].recipe.map(|recipe| Recipe {
                coffee: Millilitres::new(125),
                cups: 2,
                dose: Some(Milligrams::new(dose)),
                ..recipe
            }),
        };
        let before = bench.pumped();
        launch(&mut bench, &case);
        while !bench.is_idle() {
            bench.step();
            assert!(!bench.view().alarms.contains(Alarm::TooFine), "{dose} mg at {} ml", bench.pumped());
        }
        assert!(bench.pumped().strict_sub(before) > 250, "both cups: {} ml", bench.pumped().strict_sub(before));
        check(&bench, "a pot");
    }
}

#[test]
fn a_power_cut_during_a_coffee_does_not_leave_the_rinse_out() {
    for work in ["grinding", "pressing"] {
        let mut bench = ready(1);
        launch(&mut bench, &CASES[0]);
        let is_reached = |seen: &Bench| match work {
            "grinding" => seen.last().grinder == seen.now(),
            _ => seen.demand().brew.is_some_and(|order| order.task == Stroke::Press),
        };
        assert!(bench.run_until(60_000, is_reached), "{work}");
        bench.run(2_000);
        bench.damage(Defect::MainsLost);
        bench.run(1_000);
        bench.mend();
        // The boiler becomes cold.
        bench.run(1_800_000);
        let before = bench.pumped();
        turn_on(&mut bench);
        let rinsed = bench.pumped().strict_sub(before);
        assert!((60..=85).contains(&rinsed), "{work}: a rinse of {rinsed} ml");
        assert!(bench.boiler() > Temperature::from_degrees(60), "{work}: warm, {:?}", bench.boiler());
        check(&bench, work);
    }
}

#[test]
fn the_descaling_marker_survives_a_restart_from_the_first_pump() {
    let mut bench = ready(301);
    bench.fit(Accessory::Spout);
    bench.run(1_000);
    bench.start(0x6F, None);
    bench.run(100);
    assert_eq!(bench.view().function, Function::Descaling);
    assert!(bench.settings().is_descaling);
    let mut early = bench.clone();
    early.damage(Defect::Hang);
    assert!(early.run_until(3_000, |seen| seen.resets() > 0));
    assert!(!early.settings().is_descaling);
    assert!(bench.run_until(60_000, |seen| seen.demand().pump.is_some()));
    bench.damage(Defect::Hang);
    assert!(bench.run_until(3_000, |seen| seen.resets() > 0));
    assert!(bench.settings().is_descaling);
    bench.leave();
    bench.run(3_000);
    bench.start(SWITCH_ON, None);
    bench.run(500);
    assert_eq!((bench.view().function, bench.view().question), (Function::Descaling, Some(Question::Confirm)));
}

#[test]
fn an_eeprom_failure_keeps_the_solution_in_the_tank() {
    let mut bench = ready(301);
    bench.fit(Accessory::Spout);
    bench.run(3_000);
    bench.damage(Defect::Eeprom);
    let before = bench.pumped();
    bench.start(0x6F, None);
    bench.run(5_000);
    assert_eq!(bench.view().function, Function::Descaling);
    assert_eq!(bench.settings().storage, Storage::Failed);
    assert_eq!(bench.pumped(), before);
}

#[test]
fn a_reset_can_retry_after_the_eeprom_recovers() {
    let mut bench = ready(301);
    bench.leave();
    bench.run(3_000);
    bench.damage(Defect::Eeprom);
    bench.start(0x72, None);
    // Each of the 59 groups gets ten attempts of 10 ms.
    bench.run(7_000);
    assert_eq!(bench.settings().storage, Storage::Failed);
    assert_eq!((bench.view().function, bench.view().progress), (Function::Restore, 0));
    bench.send(Command::Stop);
    bench.run(100);
    bench.mend();
    bench.start(0x72, None);
    bench.run(5_000);
    assert_eq!(bench.settings().storage, Storage::Stored);
    assert_eq!((bench.view().function, bench.view().progress), (Function::Restore, 100));
}

/// Run `case` on `bench` to its end and get the hottest boiler of all moments
/// that `is_watched`.
fn watch<F>(bench: &mut Bench, case: &Case, is_watched: F) -> Temperature
where
    F: Fn(&Bench) -> bool,
{
    launch(bench, case);
    let mut hottest = Temperature::default();
    while !bench.is_idle() {
        if is_watched(bench) {
            hottest = hottest.max(bench.boiler());
        }
        bench.step();
    }
    hottest
}

#[test]
fn a_cold_coffee_does_not_let_the_next_steam_overheat_the_boiler() {
    let [_, _, _, _, milk, foam, ..] = CASES;
    let orders = [
        (Accessory::HotMilk, true),
        (Accessory::ColdMilk, true),
        (Accessory::HotMilk, false),
        (Accessory::ColdMilk, false),
    ];
    for (seed, (accessory, coffee_first)) in (0..).zip(orders.into_iter().cycle().take(scaled(4).saturating_cast())) {
        let mut bench = ready(seed);
        let recipe = foam.recipe.map(|usual| Recipe { coffee_first, milk: 200, ..usual });
        let iced = Case { accessory, code: 0x33, name: "iced milk", recipe };
        for case in [&iced, &iced, &milk] {
            launch(&mut bench, case);
            assert!(bench.run_until(400_000, Bench::is_idle), "{} ends on machine {seed}", case.name);
            check(&bench, case.name);
        }
    }
}

#[test]
fn a_coffee_after_milk_is_not_brewed_with_steam() {
    let [_, _, _, _, milk, ..] = CASES;
    for seed in 0..scaled(3) {
        let mut bench = ready(seed);
        let first = watch(&mut bench, &milk, |seen| {
            seen.demand().pump.is_some_and(|order| order.task.pattern == Pattern::Full)
        });
        check(&bench, milk.name);
        assert!(first < Temperature::from_degrees(120), "machine {seed}: {first:?}");
    }
}

#[test]
fn steam_after_a_coffee_is_as_hot_as_before_it() {
    let [_, _, _, _, before, after, ..] = CASES;
    for seed in 0..scaled(3) {
        let machine = ready(seed);
        let [first, second] = [before, after].map(|case| {
            let mut bench = machine.clone();
            watch(&mut bench, &case, |seen| {
                seen.demand().pump.is_some_and(|order| order.task.pattern == Pattern::SteamStart)
            })
        });
        assert!(second.above(first) > -600_i32, "machine {seed}: {second:?} after {first:?}");
    }
}

#[test]
fn hot_water_after_steam_comes_without_steam() {
    let [_, _, _, _, _, _, water, steam, ..] = CASES;
    for seed in 0..scaled(3) {
        let mut bench = ready(seed);
        let short = Case { recipe: steam.recipe.map(|usual| Recipe { milk: 300, ..usual }), ..steam };
        launch(&mut bench, &short);
        assert!(bench.run_until(200_000, Bench::is_idle), "the steam ends on machine {seed}");
        let first = watch(&mut bench, &water, |seen| seen.demand().valves.outlet && seen.demand().pump.is_some());
        check(&bench, water.name);
        assert!(first < Temperature::from_degrees(108), "machine {seed}: {first:?}");
    }
}

#[test]
fn a_machine_that_is_switched_on_is_warm() {
    for seed in 0..scaled(3) {
        let bench = ready(seed);
        assert!(bench.boiler() > Temperature::from_degrees(85), "machine {seed}: {:?}", bench.boiler());
    }
}

#[test]
fn the_water_keeps_its_temperature_with_any_mains() {
    let [espresso, _, long, _, _, _, water, ..] = CASES;
    for volts in [215_u16, 230, 245] {
        let mut random = Random::new(volts.into());
        let usual = model(&mut random);
        let build = Model { boiler: Build { inlet: 15_000_000, ..Build::default() }, volts, ohms: 37_800, ..usual };
        let mut bench = Bench::new(build, &known(), phases(&mut random), volts.into());
        bench.run(1_000);
        turn_on(&mut bench);
        for case in [&espresso, &long, &water] {
            launch(&mut bench, case);
            let (mut count, mut sum) = (0_i64, 0_i64);
            while !bench.is_idle() {
                if let Heat::Flow(target) = bench.demand().heat
                    && bench.demand().pump.is_some()
                {
                    let error = bench.boiler().above(target.temperature());
                    count = count.strict_add(1);
                    sum = sum.strict_add(i64::from(error).strict_mul(error.into()));
                }
                bench.step();
            }
            // 3 K, and 5 K for an espresso, which takes the full power of a
            // weak mains.
            let limit = if case.name == "espresso" { 250_000 } else { 90_000 };
            assert!(sum <= count.strict_mul(limit), "{} at {volts} V: {sum} after {count} ms", case.name);
        }
    }
}

#[test]
fn cold_foam_keeps_its_temperature() {
    let [_, _, _, _, _, foam, ..] = CASES;
    for seed in 0..scaled(4) {
        let mut bench = ready(seed);
        launch(&mut bench, &foam);
        let (mut count, mut sum) = (0_i64, 0_i64);
        while !bench.is_idle() {
            if let Heat::Steam(target) = bench.demand().heat {
                let error = bench.boiler().above(target.temperature());
                count = count.strict_add(1);
                sum = sum.strict_add(i64::from(error).strict_mul(error.into()));
            }
            bench.step();
        }
        check(&bench, foam.name);
        // 12 K, also with the weakest heater and mains.
        assert!(sum <= count.strict_mul(1_440_000), "machine {seed}: {sum} after {count} ms");
    }
}

#[test]
fn repeated_steam_stays_below_the_limit_of_the_guard() {
    let [_, _, _, _, milk, _, _, steam, ..] = CASES;
    let short = Case { recipe: steam.recipe.map(|usual| Recipe { milk: 600, ..usual }), ..steam };
    for seed in 0..scaled(4) {
        let mut random = Random::new(seed);
        // A brew unit with this stroke is not measured.
        let build = Model { empty: if seed.is_multiple_of(2) { 485 } else { 470 }, ..model(&mut random) };
        let mut bench = Bench::new(build, &known(), phases(&mut random), seed);
        bench.run(1_000);
        turn_on(&mut bench);
        for case in [&short, &short, &milk, &milk] {
            launch(&mut bench, case);
            assert!(bench.run_until(400_000, Bench::is_idle), "{} ends", case.name);
            assert_eq!(bench.fault(), None, "{}: {build:?}", case.name);
            assert!(bench.hottest() < Temperature::from_degrees(163), "{:?}: {build:?}", bench.hottest());
            bench.run(3_000);
        }
    }
}

#[test]
fn a_boiler_as_measured_makes_steam_of_an_even_temperature() {
    let [_, _, _, _, milk, foam, _, steam, _, cleaning, ..] = CASES;
    let coffee = Case { recipe: milk.recipe.map(|usual| Recipe { milk: 290, ..usual }), ..milk };
    let short = Case { recipe: steam.recipe.map(|usual| Recipe { milk: 600, ..usual }), ..steam };
    for (seed, boiler) in (0..scaled(4)).zip(MEASURED.into_iter().cycle()) {
        let mut random = Random::new(seed);
        let build = Model { boiler, meter: MISSED, ohms: 37_800, strength: WEIGHED, ..model(&mut random) };
        let mut bench = Bench::new(build, &known(), phases(&mut random), seed);
        bench.run(1_000);
        turn_on(&mut bench);
        for case in [&coffee, &coffee, &short, &short, &cleaning, &foam, &milk, &milk, &cleaning] {
            launch(&mut bench, case);
            let (mut count, mut sum, mut shown) = (0_i64, 0_i64, Temperature::default());
            while !bench.is_idle() {
                if let Heat::Steam(target) = bench.demand().heat {
                    let error = bench.boiler().above(target.temperature());
                    count = count.strict_add(1);
                    sum = sum.strict_add(i64::from(error).strict_mul(error.into()));
                    shown = shown.max(Reading::new(bench.sensor()).temperature());
                }
                bench.step();
            }
            assert_eq!(bench.fault(), None, "{}: {build:?}", case.name);
            assert!(shown < Temperature::from_degrees(150), "{} shows {shown:?}: {build:?}", case.name);
            // 10 K, with the time in which the heat-up still goes on.
            assert!(sum <= count.strict_mul(1_000_000), "{}: {sum} after {count} ms: {build:?}", case.name);
            bench.run(3_000);
        }
    }
}

#[test]
fn a_cold_boiler_that_is_turned_off_soon_is_not_stuck() {
    let slow = Build { capacity: 255, lag: 3_300, loss: 170, metal: 4_300, sensor: 5_900, ..Build::default() };
    for boiler in MEASURED.into_iter().chain([slow]) {
        for (volts, degrees) in [(230, 8), (250, 8), (237, 20)] {
            let build = Model { boiler, degrees, volts, ..Model::default() };
            let mut bench = Bench::new(build, &known(), phases(&mut Random::new(1)), 1);
            bench.run(1_000);
            bench.start(SWITCH_ON, None);
            bench.run(9_000);
            for second in 10_u8..=24 {
                let mut off = bench.clone();
                off.press(true);
                off.run(300);
                off.press(false);
                off.run(60_000);
                assert_eq!(off.fault(), None, "off after {second} s: {build:?}");
                assert!(off.is_off(), "off after {second} s: {build:?}");
                bench.run(1_000);
            }
        }
    }
}

#[test]
fn steam_that_is_started_again_with_cold_water_is_no_fault() {
    let [_, _, _, _, _, _, _, steam, ..] = CASES;
    let case = Case { recipe: steam.recipe.map(|usual| Recipe { milk: 620, ..usual }), ..steam };
    for boiler in MEASURED {
        for volts in [225, 235] {
            let cold = Build { inlet: 5_000_000, ..boiler };
            let build = Model { boiler: cold, meter: MISSED, strength: WEIGHED, volts, ..Model::default() };
            let mut bench = Bench::new(build, &known(), phases(&mut Random::new(1)), 1);
            bench.run(1_000);
            turn_on(&mut bench);
            launch(&mut bench, &case);
            assert!(bench.run_until(200_000, Bench::is_idle), "the first one ends");
            launch(&mut bench, &case);
            bench.run(50_000);
            for second in 50_u8..=60 {
                let mut again = bench.clone();
                again.send(Command::Stop);
                assert!(again.run_until(60_000, Bench::is_idle), "it stops");
                launch(&mut again, &case);
                assert!(again.run_until(200_000, Bench::is_idle), "the last one ends");
                assert_eq!(again.fault(), None, "again after {second} s: {build:?}");
                bench.run(1_000);
            }
        }
    }
}

#[test]
fn more_of_a_pot_is_not_too_fine() {
    let [espresso, ..] = CASES;
    let recipe = espresso.recipe.map(|usual| Recipe {
        coffee: Millilitres::new(125),
        dose: Some(Milligrams::new(14_000)),
        ..usual
    });
    let mut bench = ready(2);
    launch(&mut bench, &Case { code: 0x06, recipe, ..espresso });
    assert!(bench.run_until(200_000, |seen| seen.view().step == Step::More), "the end of the coffee");
    bench.send(Command::More);
    assert!(bench.run_until(400_000, Bench::is_idle), "it ends");
    assert!(!bench.view().alarms.contains(Alarm::TooFine), "a good cake");
    assert!(bench.view().coffee >= Millilitres::new(280), "{:?}", bench.view().coffee);
}

#[test]
fn a_weak_pump_finishes_the_descaling() {
    let [_, _, descaling, ..] = LONG_CASES;
    let mut random = Random::new(5);
    let build = Model { meter: 110, strength: 405, ..model(&mut random) };
    let mut bench = Bench::new(build, &known(), phases(&mut random), 5);
    bench.run(1_000);
    turn_on(&mut bench);
    launch(&mut bench, &descaling);
    assert!(bench.run_until(LONGEST, Bench::is_idle), "it ends");
    check(&bench, descaling.name);
}

#[test]
fn energy_and_coffee_are_counted_as_they_are_used() {
    let [espresso, ..] = CASES;
    let mut bench = ready(3);
    let read = |machine: &Bench| [8_000, 8_001, 8_002, 8_003, 8_004].map(|number| machine.parameter(number));
    let before = read(&bench);
    for _ in 0_u8..3 {
        launch(&mut bench, &espresso);
        assert!(bench.run_until(200_000, Bench::is_idle), "it ends");
        bench.run(5_000);
    }
    let after = read(&bench);
    let [energy, coffee, minutes, starts, rinsed] = after;
    let [_, _, _, _, rinsed_before] = before;
    assert!((10..60).contains(&energy), "{energy} Wh for a warm-up and three coffees");
    let grounds = bench.parameter(1_001).strict_mul(237).strict_div(100);
    assert!(grounds > 0 && grounds.abs_diff(coffee) <= 3, "{coffee} times 0.1 g, all in the grounds container");
    assert!((2..8).contains(&minutes), "{minutes} minutes");
    assert_eq!((starts, rinsed), (1, rinsed_before), "one start, and a coffee is no rinse");
    assert!(rinsed > 0, "but the start rinses");
}
