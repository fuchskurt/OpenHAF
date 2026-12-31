//! Water that has evaporated, and what replaces it.

use super::{BREW_PATH, Machine, OUTLET_PATH, espresso, is_off};
use alloc::{vec, vec::Vec};
use ecam_model::{
    command::{Action, Recipe},
    demand::{Amount, Heat, Pattern, Stroke, Valves, Water},
    fault::Fault,
    observation::Accessory,
    report::Evaporation,
    settings::Settings,
    thermistor::Reading,
    units::{Millilitres, Temperature},
    view::Alarm,
};

/// Volume of a pump job with its pattern and the valves.
type Portion = (Pattern, u16, Valves);

/// Run until the machine is ready or in standby. Returns the pump jobs by
/// volume, each only once.
fn portions(machine: &mut Machine) -> Vec<Portion> {
    let mut list = Vec::new();
    let mut before = None;
    while !matches!(machine.view.function, 0x67 | 0x69) {
        if let Some(order) = machine.demand.pump.filter(|&order| before != Some(order)) {
            before = Some(order);
            if let Amount::Volume(volume) = order.task.amount {
                list.push((order.task.pattern, volume.get(), machine.demand.valves));
            }
        }
        machine.step(None);
    }
    list
}

/// Run a program and get its pump jobs by volume.
fn run(machine: &mut Machine, code: u8, recipe: Option<Recipe>) -> Vec<Portion> {
    machine.send(Action::Start, code, recipe);
    assert_eq!(machine.view.function, code, "the program starts");
    portions(machine)
}

/// Create a ready machine whose boiler was above 105 °C.
fn hot() -> Machine {
    let mut machine = Machine::ready();
    machine.report.heater.evaporation = Evaporation::Water;
    machine
}

/// Create a ready machine after steam.
fn steamed() -> Machine {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    assert_eq!(run(&mut machine, 0x0F, Some(Recipe { milk: 100, ..Recipe::default() })), vec![], "only steam");
    machine
}

#[test]
fn a_rinse_replaces_the_evaporated_water() {
    for (mut machine, volume) in [(Machine::ready(), 70), (hot(), 76), (steamed(), 82)] {
        assert_eq!(run(&mut machine, 0x6D, None), vec![(Pattern::Rinse, volume, BREW_PATH)], "first rinse");
        assert_eq!(run(&mut machine, 0x6D, None), vec![(Pattern::Rinse, 70, BREW_PATH)], "the pipes are full");
    }
}

#[test]
fn hot_water_after_steam_replaces_the_water_before_the_cup() {
    let mut machine = steamed();
    machine.fit(Accessory::Spout);
    machine.send(Action::Start, 0x2B, Some(Recipe { water: Millilitres::new(200), ..Recipe::default() }));
    machine.run_until("the end of the water", |seen| seen.view.step == 4);
    assert_eq!(machine.view.water, Millilitres::new(200), "the cooling water has filled the boiler");
    let mut other = steamed();
    other.fit(Accessory::Spout);
    let recipe = Recipe { water: Millilitres::new(200), ..Recipe::default() };
    assert_eq!(
        run(&mut other, 0x10, Some(recipe)),
        vec![(Pattern::Chill, 50, BREW_PATH), (Pattern::Water, 200, OUTLET_PATH)],
        "both"
    );
}

#[test]
fn a_pre_rinse_replaces_the_evaporated_water() {
    for (code, portion) in
        [(0x02, (Pattern::Rinse, 62, BREW_PATH)), (0x32, (Pattern::ColdRinse, 52, Valves::default()))]
    {
        let mut machine = Machine::ready();
        for _ in 0_u8..2 {
            // Hot water before a cold beverage, and cold water before a hot
            // one.
            run(&mut machine, if code == 0x32 { 0x6D } else { 0x33 }, Some(espresso()));
        }
        machine.report.heater.evaporation = Evaporation::Steam;
        machine.send(Action::Start, code, Some(Recipe { pre_rinse: true, ..espresso() }));
        machine.send(Action::Confirm, code, None);
        machine.run_until("water", |seen| seen.demand.pump.is_some());
        let (pattern, volume, valves) = portion;
        let task = machine.demand.pump.map(|order| (order.task.pattern, order.task.amount, machine.demand.valves));
        assert_eq!(task, Some((pattern, Amount::Volume(Millilitres::new(volume)), valves)), "code {code:#04X}");
    }
}

#[test]
fn a_coffee_flushes_exactly_the_evaporated_water() {
    let full = |volume| (Pattern::Full, volume, BREW_PATH);
    let mut machine = hot();
    machine.fit(Accessory::Spout);
    let cooled = vec![(Pattern::Cool, 11, BREW_PATH), full(12), full(40)];
    assert_eq!(run(&mut machine, 0x02, Some(espresso())), cooled, "during the movement");
    let mut bare = hot();
    assert_eq!(run(&mut bare, 0x02, Some(espresso())), vec![full(12), full(40)], "not without an accessory");
}

#[test]
fn a_coffee_after_steam_gets_its_water_first() {
    let full = |volume| (Pattern::Full, volume, BREW_PATH);
    let cool = (Pattern::Cool, 14, BREW_PATH);
    let cold = |pattern, volume| (pattern, volume, Valves::default());
    for (code, waters) in [
        (0x02, vec![cool, full(12), full(40)]),
        (0x07, vec![cool, (Pattern::Soak, 8, BREW_PATH), full(44)]),
        (0x05, vec![cool, (Pattern::Direct, 52, BREW_PATH)]),
        (0x06, vec![cool, (Pattern::Pot, 52, BREW_PATH)]),
        (0x32, vec![cold(Pattern::Full, 14), cold(Pattern::Cold, 52)]),
    ] {
        let mut machine = steamed();
        assert_eq!(run(&mut machine, code, Some(espresso())), waters, "code {code:#04X}");
        let mut other = steamed();
        other.send(Action::Start, code, Some(espresso()));
        other.run_until("the pressure falls", |seen| (seen.view.step, seen.view.sub_state) == (4, 13));
        assert_eq!(
            other.view.coffee,
            Millilitres::new(if code == 0x32 { 54 } else { 40 }),
            "in the cup of {code:#04X}"
        );
    }
}

#[test]
fn the_boiler_makes_steam_while_the_coffee_is_ejected() {
    for (accessory, heat) in [
        (Accessory::HotMilk, Heat::SteamUp(Reading::at(Temperature::from_degrees(145)))),
        (Accessory::ColdMilk, Heat::SteamUp(Reading::at(Temperature::from_degrees(145)))),
        (Accessory::HotMilkCleaning, Heat::SteamUp(Reading::at(Temperature::from_degrees(145)))),
    ] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.send(Action::Start, 0x10, Some(Recipe { coffee_first: true, milk: 100, ..espresso() }));
        machine.run_until("the pressure falls", |seen| seen.view.sub_state == 13);
        machine.fit(accessory);
        machine
            .run_until("the brew unit moves", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Home));
        assert_eq!(machine.demand.heat, heat, "{accessory:?}");
    }
}

#[test]
fn a_tank_with_little_water_is_not_used_to_switch_off() {
    let mut machine = Machine::ready();
    run(&mut machine, 0x02, Some(espresso()));
    machine.observation.inputs.is_water_low = true;
    assert_eq!(run(&mut machine, 0x6B, None), vec![], "no rinse");
    assert_eq!(machine.view.function, 0x69, "standby");
}

/// Turn a machine on that has little water and a grounds container with
/// `content`.
fn turned_on(content: u16) -> Machine {
    let mut machine = Machine::new(&Settings { grounds: content, ..Settings::default() });
    machine.observation.inputs.is_water_low = true;
    machine.idle(1_000);
    machine.send(Action::Start, 0x6A, None);
    machine.idle(60_000);
    machine
}

#[test]
fn a_machine_with_little_water_waits_for_the_refill() {
    // 80 % of a full container are not enough to empty it, too.
    for (content, is_nearly_full) in [(450, false), (460, true)] {
        let mut machine = turned_on(content);
        assert_eq!((machine.view.function, machine.view.step, machine.view.sub_state), (0x6A, 0, 0), "it waits");
        assert!(is_off(&machine.demand), "without loads");
        assert_eq!(machine.view.alarms.contains(Alarm::GroundsFull), is_nearly_full, "the user sees why");
        machine.send(Action::Confirm, 0x6A, None);
        assert_eq!((machine.view.function, machine.view.step), (0x6A, 0), "a confirmation changes nothing");
        machine.observation.inputs.is_water_low = false;
        machine.idle(1_000);
        assert_eq!(machine.demand.brew.is_none(), is_nearly_full, "{content}: the refill is enough or not");
        if is_nearly_full {
            machine.set_closed(false);
            machine.idle(7_900);
            machine.set_closed(true);
            machine.idle(1_000);
            assert!(is_off(&machine.demand), "too short to empty it");
            machine.set_closed(false);
            machine.idle(9_000);
            assert!(is_off(&machine.demand), "the user empties it");
            machine.set_closed(true);
        }
        machine.run_until("ready", |seen| seen.view.function == 0x67);
    }
}

#[test]
fn the_wait_for_the_refill_has_an_end() {
    let machine = turned_on(460);
    let mut pressed = machine.clone();
    pressed.press_key();
    assert_eq!(pressed.view.function, 0x69, "power key");
    let mut silent = machine.clone();
    silent.is_linked = false;
    silent.idle(4_000);
    assert_eq!(silent.view.function, 0x69, "no control board");
    let mut forgotten = machine;
    forgotten.idle(779_000);
    assert_eq!(forgotten.view.function, 0x6A, "not yet");
    forgotten.idle(2_000);
    assert_eq!(forgotten.view.function, 0x69, "after the time of the settings");
}

#[test]
fn only_cold_water_follows_a_fault_of_the_boiler_during_milk() {
    for (fault, is_cooled) in [
        (Fault::BoilerSensor, true),
        (Fault::NoRise, true),
        (Fault::OverTemperature, false),
        (Fault::HeaterStuck, false),
    ] {
        for time in [100, 4_100, 5_000, 12_000] {
            let mut machine = Machine::ready();
            machine.fit(Accessory::HotMilk);
            machine.send(Action::Start, 0x10, Some(Recipe { milk: 120, ..espresso() }));
            machine.idle(time);
            assert_eq!(machine.view.state, 0x0A, "milk");
            machine.fail(fault);
            machine.idle(100);
            let task = machine.demand.pump.map(|order| order.task);
            let cold = Water { amount: Amount::Volume(Millilitres::new(5)), pattern: Pattern::Full };
            assert_eq!(task, is_cooled.then_some(cold), "{fault:?} after {time} ms");
            assert_eq!(machine.demand.valves.boiler, is_cooled, "{fault:?} after {time} ms: the way for the water");
            // The machine checks in each step that nothing else is on.
            machine.idle(4_000);
            assert!(is_off(&machine.demand), "{fault:?} after {time} ms: over");
            machine.send(Action::Confirm, 0, None);
            machine.send(Action::Start, 0x02, Some(espresso()));
            machine.idle(60_000);
            assert!(is_off(&machine.demand), "{fault:?} after {time} ms: until a restart");
        }
    }
}

#[test]
fn coffee_that_was_ground_during_the_milk_starts_with_the_code_of_its_water() {
    for (coffee_first, code) in [(false, 0x0A), (true, 9)] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.send(Action::Start, 0x10, Some(Recipe { coffee_first, milk: 120, ..espresso() }));
        machine.run_until("the coffee", |seen| matches!(seen.demand.brew, Some(order) if order.task == Stroke::Press));
        assert_eq!(machine.view.step, code, "coffee first: {coffee_first}");
    }
}

#[test]
fn an_open_machine_shows_the_codes_of_the_original() {
    for (code, accessory, recipe, step) in [
        (0x02, Accessory::None, Some(espresso()), 0x0A),
        (0x6D, Accessory::None, None, 0),
        (0x6A, Accessory::None, None, 0x0A),
        (0x2A, Accessory::Spout, Some(Recipe { water: Millilitres::new(100), ..Recipe::default() }), 0x1A),
    ] {
        let mut machine = if code == 0x6A { Machine::new(&Settings::default()) } else { Machine::ready() };
        machine.fit(accessory);
        machine.idle(1_000);
        machine.send(Action::Start, code, recipe);
        machine.run_until("water", |seen| seen.demand.pump.is_some());
        machine.set_closed(false);
        machine.idle(1_000);
        assert_eq!((machine.view.function, machine.view.step), (code, step), "open");
    }
}

#[test]
fn a_coffee_after_steam_without_an_accessory_fills_the_boiler_itself() {
    let mut machine = steamed();
    machine.fit(Accessory::None);
    let waters = [(Pattern::Full, 26, BREW_PATH), (Pattern::Full, 40, BREW_PATH)];
    assert_eq!(run(&mut machine, 0x02, Some(espresso())), waters, "the first water replaces the steam");
}

#[test]
fn the_steam_has_its_target_from_the_first_moment() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    machine.send(Action::Start, 0x1C, Some(Recipe { milk: 100, ..Recipe::default() }));
    machine.run_until("ready", |seen| {
        assert_ne!(seen.demand.heat, Heat::Steam(Reading::default()), "no heat for the first second");
        seen.view.function == 0x67
    });
}

#[test]
fn a_tank_that_ends_before_the_cooling_water_leaves_the_steam_to_the_first_water() {
    let mut machine = steamed();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("the cooling water", |seen| seen.demand.pump.is_some());
    machine.give_up(Fault::TankEmpty);
    machine.run_until("the first water", |seen| seen.demand.pump.is_some());
    let water = machine.demand.pump.map(|order| order.task.amount);
    assert_eq!(water, Some(Amount::Volume(Millilitres::new(26))), "with the 14 ml that are missing");
}
