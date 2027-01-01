//! Recipes of the firmware.

use super::{
    programs::{ALARMS, check},
    support::{CASES, Case, READY, known, launch, phases, scaled, turn_on},
};
use crate::{bench::Bench, machine::Model, random::Random};
use ecam_messages::{
    drink::Drink,
    recipe::{Key, Order, Profile, Shift, Size},
};
use ecam_model::{
    observation::Accessory,
    units::Volts,
    view::{Alarm, Chamber},
};

/// Water in ml between both sensors of the tank.
const TANK: i64 = 710;
/// Encoder edges of a full grounds container.
const CONTAINER: u32 = 562;
/// Encoder edge of coffee in mg.
const EDGE: u32 = 237;
/// Water in ml that replaces steam and counts as cold coffee.
const REFILL: u16 = 14;
/// Number of the parameter with the content of the grounds container.
const GROUNDS: u16 = 101;
/// Flow through usual coffee and through dense coffee in percent of the free
/// flow.
const DENSITIES: [i64; 2] = [60, 45];

/// Temperature of the machine that is switched on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Cold.
    Cold,
    /// Hot, also its brew unit.
    Hot,
    /// Warm.
    Warm,
}

/// What the machine has made before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Before {
    /// Cold brew, which leaves a cold brew unit.
    ColdBrew,
    /// Coffee with milk.
    Milk,
    /// Nothing.
    Nothing,
}

/// Run `case` of the tests to its end.
fn prepare(bench: &mut Bench, name: &str) {
    for case in CASES.iter().filter(|case| case.name == name) {
        launch(bench, case);
        assert!(bench.run_until(400_000, Bench::is_idle), "{name} ends");
        check(bench, name);
    }
}

/// Create a machine whose pump is as strong as the mains.
fn machine(volts: Volts, state: State, before: Before, resisted: i64) -> Bench {
    let usual = Model::default();
    let degrees = match state {
        State::Cold => 8,
        State::Hot => 92,
        State::Warm => 60,
    };
    let strength = usual.strength.strict_mul(volts.get().into()).strict_div(230);
    let build = Model { degrees, resisted, strength, volts: volts.get(), ..usual };
    let mut bench = Bench::new(build, &known(), phases(&mut Random::new(1)), 1);
    bench.run(1_000);
    turn_on(&mut bench);
    if state == State::Hot {
        prepare(&mut bench, "long coffee");
        assert_eq!(bench.view().chamber, Chamber::Hot, "a hot brew unit");
    }
    match before {
        Before::ColdBrew => prepare(&mut bench, "cold brew"),
        Before::Milk => prepare(&mut bench, "coffee with milk"),
        Before::Nothing => {},
    }
    bench.fill();
    bench
}

/// Make the recipe of `drink` for `size` and check what comes out.
fn serve(machine: &Bench, drink: Drink, size: Size) {
    let mut bench = machine.clone();
    let order = Order { key: Key { drink, profile: Profile::default(), size }, recipe: drink.given(size) };
    let recipe = order.program(Shift::None);
    let accessory = drink.needs().unwrap_or(Accessory::None);
    let case = Case { accessory, code: drink.code(), name: drink.name(), recipe: Some(recipe) };
    let name = format!("{drink:?}, {size:?}, {}", case.name);
    let (pumped, grounds) = (bench.pumped(), bench.parameter(GROUNDS));
    launch(&mut bench, &case);
    assert_eq!(bench.view().function, case.code, "{name} starts");
    let (mut foaming, mut shown) = (0_u32, (0_u16, 0_u16));
    while !bench.is_idle() {
        bench.step();
        let view = bench.view();
        for alarm in ALARMS.into_iter().chain([Alarm::BeansEmpty, Alarm::GroundsFull, Alarm::Waiting]) {
            assert!(!view.alarms.contains(alarm), "{name} with {alarm:?}: {:?}", bench.machine_model());
        }
        let (coffee, water) = shown;
        shown = (coffee.max(view.coffee.get()), water.max(view.water.get()));
        foaming = foaming.strict_add((recipe.milk > 0 && bench.demand().valves.outlet).into());
    }
    assert_eq!(bench.view().function, READY, "{name} ends well");
    check(&bench, &name);
    let (coffee, water) = shown;
    let wanted = recipe.coffee.get().strict_mul(recipe.cups.into());
    let most = if drink.is_cold_brew() { wanted.strict_add(REFILL) } else { wanted };
    assert!((wanted.saturating_sub(recipe.cups.into())..=most.strict_add(1)).contains(&coffee), "{name}: {coffee} ml");
    assert!(water.abs_diff(recipe.water.get()) <= 1, "{name}: {water} ml of water");
    assert!(foaming.abs_diff(u32::from(recipe.milk).strict_mul(100)) <= 200, "{name}: {foaming} ms of milk");
    let used = bench.pumped().strict_sub(pumped);
    assert!((i64::from(wanted)..TANK).contains(&used), "{name}: {used} ml from the tank");
    let content = bench.parameter(GROUNDS);
    let edges = recipe.dose.map_or(0, |dose| u32::from(dose.get()).strict_mul(recipe.cups.into()).strict_div(EDGE));
    let found = content.strict_sub(grounds);
    // The time of a single dose has a limit below the largest one.
    assert!((edges.strict_mul(4).strict_div(5)..=edges.strict_add(5)).contains(&found), "{name}: {found} edges");
    assert!(content < CONTAINER, "{name}: {content} edges in the container");
}

/// Make each drink in each size with mains of `volts`. The machines take
/// turns, and with a scale of 18 each one makes all drinks.
fn serve_all(volts: u16) {
    let mut machines = Vec::new();
    for resisted in DENSITIES {
        for state in [State::Cold, State::Warm, State::Hot] {
            for before in [Before::Nothing, Before::Milk, Before::ColdBrew] {
                machines.push(machine(Volts::new(volts), state, before, resisted));
            }
        }
    }
    let drinks: Vec<_> = Drink::all().flat_map(|drink| Size::ALL.map(|size| (drink, size))).collect();
    for round in 0..usize::try_from(scaled(1)).unwrap_or(usize::MAX) {
        for (&(drink, size), bench) in drinks.iter().zip(machines.iter().cycle().skip(round)) {
            serve(bench, drink, size);
        }
    }
}

#[test]
fn all_drinks_are_good_with_weak_mains() { serve_all(207); }

#[test]
fn all_drinks_are_good_with_usual_mains() { serve_all(230); }

#[test]
fn all_drinks_are_good_with_strong_mains() { serve_all(253); }
