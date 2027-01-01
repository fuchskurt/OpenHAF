//! Recipes of the firmware.

use super::{
    programs::{ALARMS, check},
    support::{CASES, Case, READY, known, launch, phases, scaled, turn_on},
};
use crate::{bench::Bench, machine::Model, random::Random};
use ecam_messages::{
    drink::{Drink, Page},
    recipe::{Key, Order, Profile, Shift, Size, Strength},
};
use ecam_model::{
    observation::Accessory,
    settings::Grindings,
    units::{Milligrams, Volts},
    view::{Alarm, Chamber, Function},
};

/// Encoder edges of a full grounds container.
const CONTAINER: u32 = 562;
/// Most difference between the grounds of a brewing and its dose in encoder
/// edges.
const UNEVEN: u32 = 2;
/// Most water in ml that the grounds of a brewing and the pipes hold.
const HELD: i64 = 17;
/// Most water in ml that rinses or cools before a small coffee, a cold brew or
/// a drink with milk, or replaces the steam.
const PREPARED: u16 = 68;
/// Coffee in ml from which a hot brewing needs no rinse.
const WARMING: u16 = 80;
/// Content of a travel mug in ml.
const MUG: i64 = 470;
/// Volume of a pulse of an exact flow meter in percent.
const EXACT: i64 = 100;
/// Volume of a pulse of a flow meter that counts too little in percent.
const SLOW: i64 = 110;
/// Water in ml that replaces steam and counts as cold coffee.
const REFILL: u16 = 14;
/// Number of the parameter with the content of the grounds container.
const GROUNDS: u16 = 1_001;
/// Flow through 10.5 g of usual and of dense coffee in percent of the free
/// flow. With weak mains and 48 % the 14 g of a doppio+ end with an alarm.
const DENSITIES: [i64; 2] = [60, 50];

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
fn machine(volts: Volts, state: State, before: Before, resisted: i64, meter: i64) -> Bench {
    let usual = Model::default();
    let degrees = match state {
        State::Cold => 8,
        State::Hot => 92,
        State::Warm => 60,
    };
    let strength = usual.strength.strict_mul(volts.get().into()).strict_div(230);
    let build = Model { degrees, meter, resisted, strength, volts: volts.get(), ..usual };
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
    assert_eq!(bench.view().function, Function::Drink, "{name} starts");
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
    let cups = i64::from(recipe.cups);
    // What the flow meter counts is more with a slow one.
    let real = |counted: u16| i64::from(counted).strict_mul(bench.machine_model().meter).strict_div(100);
    let poured = real(wanted.strict_add(recipe.water.get()));
    // The steam takes less than 0.5 ml each second.
    let steam = i64::from(recipe.milk).strict_div(20);
    let is_plain = recipe.cups == 0 || recipe.water.get() > 0 || recipe.coffee.get() >= WARMING;
    let prepared = if is_plain && recipe.milk == 0 && !drink.is_cold_brew() { 0 } else { real(PREPARED) };
    let most_used = poured.strict_add(HELD.strict_mul(cups)).strict_add(steam).strict_add(prepared);
    assert!((poured.strict_sub(2)..=most_used.strict_add(2)).contains(&used), "{name}: {used} ml from the tank");
    assert!(drink.page() != Page::ToGo || used <= MUG, "{name}: {used} ml for a mug");
    let content = bench.parameter(GROUNDS);
    let edges = recipe.dose.map_or(0, |dose| {
        let whole = u32::from(dose.get()).strict_div(Milligrams::EDGE.get().into());
        if drink.given(size).strength == Strength::Double {
            whole
        } else {
            whole.min(Grindings::MOST_SINGLE.strict_div(256))
        }
    });
    let found = content.strict_sub(grounds);
    let uneven = found.abs_diff(edges.strict_mul(recipe.cups.into()));
    assert!(uneven <= UNEVEN.strict_mul(recipe.cups.into()), "{name}: {found} edges instead of {edges} for each");
    assert!(content < CONTAINER, "{name}: {content} edges in the container");
}

/// Create the machines with mains of `volts` and the flow meter.
fn machines(volts: u16, meter: i64) -> Vec<Bench> {
    let mut machines = Vec::new();
    for resisted in DENSITIES {
        for state in [State::Cold, State::Warm, State::Hot] {
            for before in [Before::Nothing, Before::Milk, Before::ColdBrew] {
                machines.push(machine(Volts::new(volts), state, before, resisted, meter));
            }
        }
    }
    machines
}

/// Make each of `drinks` in each size. The `machines` take turns from number
/// `first` on. With a scale of 18 each one makes all drinks.
fn serve_all<I>(machines: &[Bench], first: usize, drinks: I)
where
    I: Iterator<Item = Drink>,
{
    for drink in drinks {
        for (size, offset) in Size::ALL.into_iter().zip([0_usize, 7, 14]) {
            // Neighbouring drinks and sizes differ in what was made before.
            let start = usize::from(drink.number()).strict_mul(5).strict_add(offset).strict_add(first);
            let rounds = usize::try_from(scaled(1)).unwrap_or(usize::MAX);
            for bench in machines.iter().cycle().skip(start).take(rounds) {
                serve(bench, drink, size);
            }
        }
    }
}

#[test]
fn all_drinks_are_good_with_weak_mains() { serve_all(&machines(207, EXACT), 0, Drink::all()); }

#[test]
fn all_drinks_are_good_with_usual_mains() { serve_all(&machines(230, EXACT), 7, Drink::all()); }

#[test]
fn all_drinks_are_good_with_strong_mains() { serve_all(&machines(253, EXACT), 14, Drink::all()); }

#[test]
fn a_mug_does_not_overflow_with_a_slow_flow_meter() {
    serve_all(&machines(230, SLOW), 0, Drink::all().filter(|drink| drink.page() == Page::ToGo));
}
