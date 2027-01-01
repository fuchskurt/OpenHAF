//! Machine that is opened during a program and closed again.

use super::support::{CASES, Case, LONG_CASES, READY, launch, moments, ready};
use crate::{
    bench::Bench,
    defect::{Defect, Sensor},
    random::Random,
};
use alloc::{collections::BTreeMap, format, string::String, vec::Vec};
use ecam_model::{
    command::{Command, Recipe},
    demand::{Demand, Heat},
    units::Temperature,
};

/// Highest temperature of a boiler in an open machine, that of steam in a
/// closed one.
const HOTTEST: Temperature = Temperature::from_degrees(165);
/// The same with a stuck sensor, below the 192 °C of its fuses.
const FUSES: Temperature = Temperature::from_degrees(185);
/// Longest time of a program in ms.
const LONGEST: u32 = 9_000_000;
/// Times in ms for which the machine is open. Only some places have the last
/// one.
const TIMES: [u32; 3] = [5_000, 60_000, 600_000];
/// Interval between two places with the last time.
const SPARSE: usize = 4;
/// Difference to the target or to a run without a pause that counts as the
/// same, in 0.01 K. The law of the original holds still water up to 6 K below
/// its target.
const SAME: i32 = -600;
/// Time in ms after the first pause in which a pause keeps the valves open.
const VENTING: u32 = 180_000;

/// Function, step, and what the actuators and the valves do.
type Key = String;

/// What a program does without a disturbance.
struct Usual {
    /// Lowest temperature of each step while heated water flows.
    lowest: BTreeMap<Key, Temperature>,
    /// Machine 400 ms after the start of each step.
    places: Vec<Bench>,
}

impl Usual {
    /// Run `case` with `machine`.
    fn new(machine: &Bench, case: &Case) -> Self {
        let mut bench = machine.clone();
        launch(&mut bench, case);
        let mut usual = Self { lowest: BTreeMap::new(), places: Vec::new() };
        let mut known = Vec::new();
        while !bench.is_idle() && bench.now().strict_sub(machine.now()) < LONGEST {
            let current = key(&bench);
            if !known.contains(&current) {
                known.push(current.clone());
                let mut soon = bench.clone();
                soon.run(400);
                usual.places.push(soon);
            }
            if is_pouring(&bench) {
                let coldest = usual.lowest.entry(current).or_insert_with(|| bench.boiler());
                *coldest = (*coldest).min(bench.boiler());
            }
            bench.step();
        }
        assert!(bench.is_idle(), "{} ends", case.name);
        usual
    }
}

/// Get what the machine shows.
fn key(bench: &Bench) -> Key {
    let (view, demand) = (bench.view(), bench.demand());
    let brew = demand.brew.map(|order| order.task);
    let pump = demand.pump.map(|order| order.task.pattern);
    format!("{:?}, {:?}, {brew:?}, {pump:?}, {:?}", view.function, view.step, demand.valves)
}

/// Whether heated water flows.
fn is_pouring(bench: &Bench) -> bool {
    bench.last().pump == bench.now() && matches!(bench.demand().heat, Heat::Flow(_))
}

/// Get the lowest temperature with which the water of `bench` may flow.
fn least(bench: &Bench, usual: &Usual) -> Temperature {
    let target = bench.demand().heat.target().unwrap_or_default().temperature();
    let coldest = usual.lowest.get(&key(bench)).copied().unwrap_or(target).min(target);
    // The original waits for 80 and 70 °C.
    match bench.view().function.code() {
        0x6D => Temperature::from_degrees(80),
        0x6E => Temperature::from_degrees(70),
        _ => coldest.saturating_add(SAME),
    }
}

/// Open the machine in every `pace`th step of `case`, and check what works
/// until heated water flows again. Get how often the boiler was kept warm.
fn interrupt(seed: u32, case: &Case, pace: usize) -> usize {
    let machine = ready(seed);
    let usual = Usual::new(&machine, case);
    let mut count = 0_usize;
    for (index, place) in usual.places.iter().step_by(pace).enumerate() {
        let is_sparse = index.is_multiple_of(SPARSE);
        for time in TIMES.into_iter().filter(|&time| time < 100_000 || is_sparse) {
            let mut bench = place.clone();
            let (at, from) = (bench.now(), key(&bench));
            let name = format!("{} at {from} for {time} ms", case.name);
            bench.damage(Defect::TankMissing);
            bench.run(time);
            let last = bench.last();
            assert!(last.triacs() <= at.strict_add(150) || last.triacs() == last.heater, "{name}: {last:?}");
            assert!(last.brew.max(last.grinder).max(last.pump) <= at.strict_add(150), "{name}: {last:?}");
            let demand = *bench.demand();
            let expected = Demand { heat: demand.heat, valves: demand.valves, ..Demand::default() };
            assert_eq!(demand, expected, "{name}: only heater and valves");
            assert!(matches!(demand.heat, Heat::Hold(_) | Heat::HeatUp(_) | Heat::Off), "{name}: {demand:?}");
            // At its end the program may be over, and the ready machine keeps
            // its boiler warm.
            let is_running = bench.view().function == case.function();
            count = count.strict_add((is_running && matches!(demand.heat, Heat::Hold(_))).into());
            assert!(last.valve <= at.strict_add(VENTING).strict_add(100), "{name}: {last:?}");
            bench.mend();
            let was_poured = bench.run_until(300_000, |seen| is_pouring(seen) || seen.is_idle());
            if is_pouring(&bench) {
                let (shown, limit) = (bench.boiler(), least(&bench, &usual));
                assert!(shown >= limit, "{name}: {shown:?} instead of {limit:?} in {}", key(&bench));
            }
            assert!(was_poured, "{name}: it goes on, but {}", key(&bench));
            assert!(bench.run_until(LONGEST, Bench::is_idle), "{name}: it ends");
            assert_eq!((bench.fault(), bench.breaches()), (None, [].as_slice()), "{name}: no fault");
        }
    }
    count
}

/// Interrupt the program with this `name` in every `pace`th step.
fn interrupt_named(name: &str, pace: usize) -> usize {
    let case = CASES.iter().chain(&LONG_CASES).find(|case| case.name == name);
    case.map_or(0, |known| interrupt(1, known, pace))
}

#[test]
fn a_coffee_goes_on_with_a_hot_boiler() {
    assert!(interrupt_named("espresso", 1) > 0, "warm");
}

#[test]
fn a_long_coffee_goes_on_with_a_hot_boiler() {
    assert!(interrupt_named("long coffee", 1) > 0, "warm");
}

#[test]
fn a_coffee_with_water_goes_on_with_a_hot_boiler() {
    assert!(interrupt_named("coffee with water", 1) > 0, "warm");
}

#[test]
fn a_coffee_with_milk_goes_on_with_a_hot_boiler_or_ends() {
    assert!(interrupt_named("coffee with milk", 1) > 0, "warm");
}

#[test]
fn a_cold_brew_leaves_the_boiler_cold() {
    assert_eq!(interrupt_named("cold brew", 1), 0, "off");
}

#[test]
fn hot_water_and_steam_end() {
    for name in ["hot water", "long steam"] {
        // Afterwards the machine is ready.
        interrupt_named(name, 1);
    }
}

#[test]
fn a_rinse_goes_on_with_a_hot_boiler() {
    assert!(interrupt_named("rinse", 1) > 0, "warm");
}

#[test]
fn a_cleaning_begins_anew() {
    // Only the question before it keeps the boiler warm.
    interrupt_named("cleaning", 1);
}

#[test]
fn a_descaling_heats_again_before_its_water() {
    assert_eq!(interrupt_named("descaling", 7), 0, "off");
}

#[test]
fn an_emptying_goes_on_with_a_cold_boiler() {
    assert_eq!(interrupt_named("emptying", 2), 0, "off");
}

#[test]
fn a_machine_that_opens_again_and_again_does_not_overheat_the_boiler() {
    let machine = ready(1);
    for case in CASES.iter().filter(|case| matches!(case.name, "espresso" | "long coffee" | "rinse")) {
        for (open, closed) in [(100, 900), (500, 500), (11_000, 1_000)] {
            let mut random = Random::new(open);
            for place in moments(&machine, case, 4, &mut random) {
                let stuck = Sensor::Stuck(place.sensor());
                for sensor in [Sensor::Good, Sensor::Loose(80), stuck] {
                    let mut bench = place.clone();
                    bench.leave();
                    for _ in 0_i32..30_i32 {
                        bench.damage(Defect::Sensor(sensor));
                        bench.damage(Defect::TankMissing);
                        bench.run(open);
                        bench.mend();
                        bench.damage(Defect::Sensor(sensor));
                        bench.run(closed);
                    }
                    let name = format!("{} open for {open} ms with {sensor:?}", case.name);
                    let limit = if sensor == stuck { FUSES } else { HOTTEST };
                    assert!(bench.hottest() < limit, "{name}: {:?}", bench.hottest());
                    assert_eq!(bench.breaches(), [], "{name}");
                }
            }
        }
    }
}

#[test]
fn a_ready_machine_heats_without_the_tank_but_not_without_the_container() {
    for (defect, is_warm) in [(Defect::TankMissing, true), (Defect::ContainerMissing, false)] {
        let mut bench = ready(1);
        bench.run(600_000);
        let before = bench.boiler();
        bench.damage(defect);
        bench.run(600_000);
        assert_eq!(bench.view().function, READY, "it stays on");
        assert_eq!(bench.boiler().above(before) > -200_i32, is_warm, "{defect:?}: {:?}", bench.boiler());
        assert_eq!((bench.fault(), bench.breaches()), (None, [].as_slice()), "no fault");
    }
}

#[test]
fn a_grinder_that_stops_at_the_end_of_the_milk_goes_on() {
    let [_, _, _, _, milk, ..] = CASES;
    let mut bench = ready(3);
    let recipe = milk.recipe.map(|usual| Recipe { milk: 300, ..usual });
    launch(&mut bench, &Case { recipe, ..milk });
    assert!(bench.run_until(60_000, |seen| seen.demand().grinder.is_some()), "it grinds during the milk");
    bench.run(1_500);
    bench.send(Command::Confirm);
    bench.run(200);
    bench.damage(Defect::ContainerMissing);
    bench.run(2_000);
    bench.mend();
    assert!(bench.run_until(200_000, Bench::is_idle), "the coffee follows");
    assert_eq!((bench.fault(), bench.view().function), (None, READY), "a whole coffee");
    assert!(bench.view().coffee.get() >= 38, "{:?}", bench.view().coffee);
}
