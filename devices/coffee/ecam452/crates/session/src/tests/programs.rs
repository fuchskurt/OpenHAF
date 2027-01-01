//! Each program from its start to its end.

use super::{BREW_PATH, Machine, OUTLET_PATH, espresso, is_off};
use alloc::{format, vec, vec::Vec};
use ecam_model::{
    command::{Command, Recipe},
    demand::{Amount, Demand, Grind, Heat, Pattern, Stroke, Valves},
    observation::Accessory,
    record::{Parameter, Record},
    settings::{Settings, Strokes},
    thermistor::Reading,
    units::{Millilitres, Temperature},
    view::{Alarm, Chamber, Function, Question, Step as Shown, Warmth},
};

/// Movement to the home switch.
const HOME: Deed = Deed::Move(Stroke::Home);
/// Movement up.
const PRESS: Deed = Deed::Move(Stroke::Press);
/// Press without coffee and learn the empty stroke.
const MEASURE: Deed = Deed::Move(Stroke::Measure);

/// What the actuators do, without repetitions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Deed {
    /// Grind this many milligrams.
    Grind(u16),
    /// Move.
    Move(Stroke),
    /// Pump.
    Pump(Pattern, Amount, Valves),
}

/// Get the deed of `demand`.
fn deed(demand: &Demand) -> Option<Deed> {
    let brew = demand.brew.map(|order| Deed::Move(order.task));
    let grinder = demand.grinder.map(|order| match order.task {
        Grind::Dose(dose) => Deed::Grind(dose.get()),
        Grind::Resume => Deed::Grind(0),
    });
    let pump = demand.pump.map(|order| Deed::Pump(order.task.pattern, order.task.amount, demand.valves));
    brew.or(pump).or(grinder)
}

/// Run until the machine is ready or in standby. Returns the deeds.
fn deeds(machine: &mut Machine) -> Vec<Deed> {
    let mut list = Vec::new();
    let mut before = None;
    for _ in 0_u32..180_000 {
        let current = deed(&machine.demand);
        if current != before {
            list.extend(current);
        }
        before = current;
        if machine.is_idle() {
            return list;
        }
        machine.step(None);
    }
    assert!(machine.is_idle(), "the program does not end: {:?}", machine.session);
    list
}

/// Get `volume` through the brew unit.
fn brew(pattern: Pattern, volume: u16) -> Deed {
    Deed::Pump(pattern, Amount::Volume(Millilitres::new(volume)), BREW_PATH)
}

/// Run a beverage with `code`. Returns the deeds.
fn serve(machine: &mut Machine, code: u8, recipe: Recipe) -> Vec<Deed> {
    machine.start(code, Some(recipe));
    assert_eq!(machine.code(), code, "the beverage starts");
    deeds(machine)
}

#[test]
fn the_machine_starts_into_standby() {
    let mut machine = Machine::new(&Settings::default());
    machine.step(None);
    assert_eq!(machine.view.function, Function::Start, "starting");
    machine.run_until("standby", |seen| seen.view.function == Function::Standby);
    machine.idle(1_000);
    assert_eq!((machine.view.step, machine.view.question), (Shown::None, None), "nothing runs");
    assert!(machine.view.alarms.contains(Alarm::Usual), "the usual level");
    assert!(is_off(&machine.demand), "no loads");
}

#[test]
fn a_cold_machine_rinses_after_switching_on() {
    let mut machine = Machine::new(&Settings::default());
    machine.idle(1_000);
    machine.start(0x6A, None);
    assert_eq!(machine.view.function, Function::SwitchOn, "switching on");
    let closed = Deed::Pump(Pattern::Fill, Amount::Volume(Millilitres::new(71)), Valves::default());
    let expected = vec![HOME, MEASURE, closed, brew(Pattern::Fill, 71), HOME];
    assert_eq!(deeds(&mut machine), expected, "a rinse, whose first water finds the valve closed");
    assert_eq!(machine.view.function, Function::Ready, "ready");
    machine.step(None);
    assert_eq!(machine.demand.heat, Heat::Hold(Reading::at(Temperature::from_degrees(90))), "it stays warm");
}

#[test]
fn coffee_from_before_a_power_cut_is_ejected_before_the_rinse() {
    let closed = Deed::Pump(Pattern::Fill, Amount::Volume(Millilitres::new(71)), Valves::default());
    let rinse = [closed, brew(Pattern::Fill, 71), HOME];
    for (degrees, leftover, expected) in [
        (20, 0, [vec![HOME, MEASURE, HOME, MEASURE], rinse.to_vec()].concat()),
        // What a second movement does not eject stays, and so does the pump.
        (20, 44, vec![HOME, MEASURE, HOME, MEASURE, HOME]),
        (85, 0, vec![HOME, MEASURE, HOME]),
    ] {
        let mut machine = Machine::new(&Settings::default());
        machine.set_boiler(Reading::at(Temperature::from_degrees(degrees)));
        machine.idle(1_000);
        machine.loaded = 44;
        machine.leftover = 44;
        machine.press_key();
        let mut list = Vec::new();
        machine.run_until("the first press", |seen| seen.report.thickness == Some(44));
        machine.leftover = leftover;
        let mut before = Some(MEASURE);
        list.extend([HOME, MEASURE]);
        while machine.view.function != Function::Ready {
            machine.step(None);
            let current = deed(&machine.demand);
            if current != before {
                list.extend(current);
            }
            before = current;
        }
        assert_eq!(list, expected, "{degrees} degrees, {leftover} left");
        let counted = Record::Set(Parameter::new(1_001), if leftover > 0 { 88 } else { 44 });
        assert!(machine.records.contains(&counted), "in the grounds container: {:?}", machine.records);
    }
}

#[test]
fn a_hot_machine_does_not_rinse() {
    let mut machine = Machine::new(&Settings::default());
    machine.set_boiler(Reading::at(Temperature::from_degrees(85)));
    machine.idle(1_000);
    machine.press_key();
    assert_eq!(deeds(&mut machine), vec![HOME, MEASURE, HOME], "only the empty stroke");
    for (is_out, expected) in [(false, vec![HOME]), (true, vec![HOME, MEASURE, HOME])] {
        machine.press_key();
        machine.run_until("standby", |seen| seen.view.function == Function::Standby);
        machine.set_closed(!is_out);
        machine.idle(100);
        machine.set_closed(true);
        machine.idle(500);
        machine.press_key();
        assert_eq!(deeds(&mut machine), expected, "it knows the stroke, unless the tank was out");
        machine.idle(500);
    }
}

#[test]
fn a_warm_machine_needs_no_rinse_soon_after_it_turned_itself_off() {
    // 60 °C are warm. The time counts only after the shortest time of the
    // settings.
    for (auto_off, pause, is_rinsed) in [(14, 800_000, false), (14, 900_000, true), (29, 100_000, true)] {
        let mut machine = Machine::new(&Settings { auto_off, ..Settings::default() });
        machine.idle(1_000);
        machine.press_key();
        machine.run_until("ready", |seen| seen.view.function == Function::Ready);
        machine.run_until("standby", |seen| seen.view.function == Function::Standby);
        machine.idle(pause);
        machine.set_boiler(Reading::at(Temperature::from_degrees(60)));
        machine.press_key();
        let has_water = deeds(&mut machine).iter().any(|each| matches!(each, Deed::Pump(..)));
        assert_eq!(has_water, is_rinsed, "{auto_off} min, {pause} ms");
        assert!(machine.session.warmth().1, "for the temperature of the coffee");
    }
}

#[test]
fn a_warm_machine_needs_no_rinse_soon_after_the_user_turned_it_off() {
    for (has_water, pause, is_rinsed) in [(true, 800_000, false), (true, 900_000, true), (false, 100_000, true)] {
        let mut machine = Machine::ready();
        serve(&mut machine, 0x02, espresso());
        machine.observation.inputs.is_water_low = !has_water;
        machine.press_key();
        machine.run_until("standby", |seen| seen.view.function == Function::Standby);
        machine.observation.inputs.is_water_low = false;
        machine.idle(pause);
        machine.set_boiler(Reading::at(Temperature::from_degrees(60)));
        machine.press_key();
        let has_rinsed = deeds(&mut machine).iter().any(|each| matches!(each, Deed::Pump(..)));
        assert_eq!(has_rinsed, is_rinsed, "rinsed before: {has_water}, {pause} ms");
    }
}

#[test]
fn a_restarted_machine_looks_for_coffee_in_its_brew_unit() {
    let strokes = Machine::ready().report.stroke.and_then(Strokes::new);
    assert!(strokes.is_some(), "a known stroke");
    let mut machine = Machine::new(&Settings { strokes, ..Settings::default() });
    machine.set_boiler(Reading::at(Temperature::from_degrees(85)));
    machine.idle(1_000);
    machine.loaded = 44;
    machine.leftover = 44;
    machine.press_key();
    assert_eq!(deeds(&mut machine), vec![HOME, MEASURE, HOME], "it presses although it is hot");
    assert_eq!(machine.loaded, 0, "the coffee is out");
}

#[test]
fn a_brew_unit_that_has_cooled_gets_hotter_water() {
    let mut machine = Machine::ready();
    for _ in 0_u8..2 {
        serve(&mut machine, 0x02, Recipe { coffee: Millilitres::new(130), ..espresso() });
    }
    assert_eq!(machine.session.warmth().0, Warmth::Hot, "after much coffee");
    machine.is_used = true;
    machine.idle(400_000);
    assert_eq!(machine.session.warmth().0, Warmth::Hot, "for some minutes");
    machine.idle(700_000);
    assert_eq!((machine.view.function, machine.session.warmth().0), (Function::Ready, Warmth::Warm), "not for ever");
    machine.press_key();
    machine.run_until("standby", |seen| seen.view.function == Function::Standby);
    // The warm rinse counts for some time.
    machine.idle(200_000);
    machine.press_key();
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
    assert_eq!(machine.session.warmth().0, Warmth::Warm, "a hot boiler alone does not warm it");
}

#[test]
fn the_rinse_after_switching_on_can_be_turned_off() {
    let mut machine = Machine::new(&Settings { has_rinse: false, ..Settings::default() });
    machine.idle(1_000);
    machine.press_key();
    assert_eq!(deeds(&mut machine), vec![HOME, MEASURE, HOME], "no water");
}

#[test]
fn a_saving_machine_is_cooler() {
    let mut machine = Machine::new(&Settings { is_saving: true, ..Settings::default() });
    machine.idle(1_000);
    machine.press_key();
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
    machine.step(None);
    assert_eq!(machine.demand.heat, Heat::Hold(Reading::at(Temperature::from_degrees(50))), "saving");
    machine.fit(Accessory::HotMilk);
    machine.step(None);
    assert_eq!(machine.demand.heat, Heat::Off, "a short pause");
    machine.idle(260);
    assert_eq!(machine.demand.heat, Heat::Hold(Reading::at(Temperature::from_degrees(90))), "milk comes next");
}

#[test]
fn a_coffee_has_all_steps() {
    let mut machine = Machine::ready();
    // 10.5 g are 44 edges, which hold back 12 ml.
    let expected =
        vec![HOME, Deed::Grind(10_500), PRESS, brew(Pattern::Full, 12), PRESS, brew(Pattern::Full, 40), HOME];
    assert_eq!(serve(&mut machine, 0x02, espresso()), expected, "a coffee");
}

#[test]
fn ground_coffee_is_not_ground_again() {
    let mut machine = Machine::ready();
    machine.start(0x02, Some(Recipe { dose: None, ..espresso() }));
    machine.run_until("the brew unit is home", |seen| deed(&seen.demand) == Some(PRESS));
    machine.loaded = 40;
    let rest = deeds(&mut machine);
    assert_eq!(rest.first(), Some(&PRESS), "no grinder");
    assert_eq!(rest.len(), 5, "the rest of a coffee");
}

#[test]
fn the_second_cup_of_ground_coffee_waits_for_it() {
    let mut machine = Machine::ready();
    machine.start(0x02, Some(Recipe { cups: 2, dose: None, ..espresso() }));
    machine.run_until("the brew unit presses", |seen| deed(&seen.demand) == Some(PRESS));
    machine.loaded = 40;
    machine.run_until("the machine waits", |seen| seen.view.question == Some(Question::Coffee));
    machine.idle(5_000);
    assert!(is_off(&machine.demand), "it waits");
    assert!(!machine.view.alarms.contains(Alarm::Waiting), "beans are not missing");
    machine.send(Command::Confirm);
    assert_eq!(deed(&machine.demand), Some(HOME), "it goes on");
}

#[test]
fn special_coffees_have_their_own_pump_patterns() {
    for (code, waters) in [
        (0x05, vec![brew(Pattern::Direct, 52)]),
        (0x2C, vec![brew(Pattern::Direct, 52)]),
        (0x06, vec![brew(Pattern::Pot, 52)]),
        (0x07, vec![brew(Pattern::Soak, 8), brew(Pattern::Full, 44)]),
        (0x14, vec![brew(Pattern::Soak, 8), brew(Pattern::Full, 44)]),
        (0x32, vec![Deed::Pump(Pattern::Cold, Amount::Volume(Millilitres::new(52)), Valves::default())]),
    ] {
        let mut machine = Machine::ready();
        let mut list = serve(&mut machine, code, espresso());
        list.retain(|each| matches!(each, Deed::Pump(..)));
        assert_eq!(list, waters, "code {code:#04X}");
    }
}

#[test]
fn a_cold_brew_leaves_the_boiler_off() {
    let mut machine = Machine::ready();
    for _ in 0_u8..2 {
        machine.start(0x6D, None);
        deeds(&mut machine);
    }
    machine.start(0x36, Some(Recipe { pre_rinse: true, ..espresso() }));
    assert_eq!(machine.view.question, Some(Question::PlaceCup), "it asks for a cup");
    let mut answers = 0_u8;
    while machine.view.function == Function::Drink {
        assert_eq!(machine.demand.heat, Heat::Off, "no heat");
        assert_eq!(machine.demand.valves, Valves::default(), "no way through the boiler");
        answers = answers.strict_add(machine.is_asking().into());
        machine.answer();
    }
    assert_eq!(answers, 2, "an empty cup, and its removal");
}

#[test]
fn the_parts_have_the_order_of_the_recipe() {
    let mut milk = Recipe { milk: 100, ..espresso() };
    for (is_first, last) in [(false, HOME), (true, Deed::Pump(Pattern::Steam, Amount::Time(6_000), OUTLET_PATH))] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        milk.coffee_first = is_first;
        let list = serve(&mut machine, 0x10, milk);
        assert_eq!(list.last(), Some(&last), "coffee first: {is_first}");
        assert!(list.contains(&Deed::Grind(10_500)), "a coffee");
        assert!(list.contains(&Deed::Pump(Pattern::SteamStart, Amount::Time(500), BREW_PATH)), "steam");
    }
}

#[test]
fn a_long_coffee_gets_its_water_through_the_brew_unit() {
    let mut machine = Machine::ready();
    let recipe = Recipe { water: Millilitres::new(110), ..espresso() };
    machine.start(0x29, Some(recipe));
    machine.run_until("the water", |seen| {
        deed(&seen.demand) == Some(brew(Pattern::Fill, 110)) && seen.view.water > Millilitres::ZERO
    });
    assert_eq!(machine.view.step, Shown::Water, "the water of the cup");
    assert_eq!(deeds(&mut machine).last(), Some(&HOME), "and goes home");
}

#[test]
fn hot_water_needs_the_spout() {
    let mut machine = Machine::ready();
    let recipe = Recipe { water: Millilitres::new(200), ..Recipe::default() };
    assert_eq!(serve(&mut machine, 0x10, recipe), vec![], "the part ends when its turn comes");
    machine.fit(Accessory::Spout);
    let expected = Deed::Pump(Pattern::Water, Amount::Volume(Millilitres::new(200)), OUTLET_PATH);
    assert_eq!(serve(&mut machine, 0x10, recipe), vec![expected], "water");
}

#[test]
fn a_drink_that_begins_without_the_tank_is_complete_afterwards() {
    let tea = Recipe { tea: 3, water: Millilitres::new(200), ..Recipe::default() };
    let milk = Recipe { milk: 200, ..Recipe::default() };
    let water = Recipe { tea: 0, ..tea };
    for (code, recipe, accessory) in
        [(0x2B, tea, Accessory::Spout), (0x10, water, Accessory::Spout), (0x0F, milk, Accessory::HotMilk)]
    {
        let mut usual = Machine::ready();
        usual.fit(accessory);
        let expected = serve(&mut usual, code, recipe);
        for (before, missing) in [(0, 500), (0, 60_000), (100, 500), (100, 60_000)] {
            let mut machine = Machine::ready();
            machine.fit(accessory);
            machine.set_closed(before > 0);
            machine.idle(100);
            machine.start(code, Some(recipe));
            machine.idle(before);
            machine.set_closed(false);
            machine.idle(missing);
            assert_eq!(machine.code(), code, "it waits");
            assert!(machine.is_asking() && machine.demand.pump.is_none(), "it asks for the tank without water");
            machine.set_closed(true);
            machine.step(None);
            assert_eq!(
                deeds(&mut machine),
                expected,
                "{code:#04X}: {before} ms with and {missing} ms without the tank"
            );
        }
    }
}

#[test]
fn the_rest_of_water_and_milk_follows_when_the_tank_is_back() {
    for missing in [1_000, 60_000] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::Spout);
        machine.start(0x2B, Some(Recipe { tea: 3, water: Millilitres::new(200), ..Recipe::default() }));
        machine.run_until("half of the water", |seen| seen.view.water >= Millilitres::new(100));
        machine.set_closed(false);
        machine.idle(missing);
        assert!(machine.is_asking() && machine.demand.pump.is_none(), "it asks for the tank");
        machine.set_closed(true);
        machine.run_until("the end", Machine::is_idle);
        assert_eq!(machine.view.water, Millilitres::new(200), "all of the water after {missing} ms");

        for (code, accessory, last) in [(0x0F, Accessory::HotMilk, 200), (0x0F, Accessory::ColdMilk, 200)] {
            for begin in [0_u16, 1, 60, 120, 170, 190] {
                let mut milk = Machine::ready();
                milk.fit(accessory);
                milk.start(code, Some(Recipe { milk: last, ..Recipe::default() }));
                milk.run_until("steam", |seen| seen.view.step == Shown::Milk && seen.view.milk >= begin);
                milk.set_closed(false);
                milk.idle(missing);
                let before = milk.view.milk;
                milk.set_closed(true);
                milk.run_until("the end", Machine::is_idle);
                let expected = if last.strict_sub(before) < 25 { before..=before } else { last..=last.strict_add(1) };
                assert!(expected.contains(&milk.view.milk), "{} tenths from {before}", milk.view.milk);
            }
        }
    }
}

#[test]
fn a_coffee_before_milk_is_brewed_without_the_container() {
    let mut machine = Machine::ready();
    let list = serve(&mut machine, 0x10, Recipe { coffee_first: true, milk: 100, ..espresso() });
    assert!(list.contains(&brew(Pattern::Full, 40)), "the coffee: {list:?}");
    assert!(!list.iter().any(|each| matches!(each, Deed::Pump(Pattern::SteamStart, ..))), "no steam");
}

#[test]
fn a_beverage_asks_for_a_rinse_only_if_the_brew_unit_needs_it() {
    let recipe = Recipe { pre_rinse: true, ..espresso() };
    let mut machine = Machine::ready();
    machine.start(0x02, Some(recipe));
    assert_eq!(machine.view.step, Shown::Move, "a warm one needs none");
    deeds(&mut machine);
    serve(&mut machine, 0x32, espresso());
    machine.start(0x02, Some(recipe));
    let asked = (machine.view.question, machine.view.chamber);
    assert_eq!(asked, (Some(Question::PlaceCup), Chamber::Cold), "a cold one asks");
    machine.send(Command::Confirm);
    machine.run_until("the rinse", |seen| seen.view.step == Shown::Rinse);
}

#[test]
fn tea_water_has_its_own_temperatures() {
    for (tea, degrees) in [(0, 78), (1, 86), (2, 91), (3, 96), (4, 96), (7, 96)] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::Spout);
        let recipe = Recipe { tea, water: Millilitres::new(200), ..Recipe::default() };
        machine.start(0x2B, Some(recipe));
        assert_eq!(machine.demand.heat, Heat::HeatUp(Reading::at(Temperature::from_degrees(degrees))), "profile {tea}");
    }
}

#[test]
fn cold_foam_is_cooler() {
    for (accessory, degrees) in [(Accessory::HotMilk, 145), (Accessory::ColdMilk, 135)] {
        let mut machine = Machine::ready();
        machine.fit(accessory);
        machine.start(0x0F, Some(Recipe { milk: 200, ..Recipe::default() }));
        let heat_up = Heat::SteamUp(Reading::at(Temperature::from_degrees(145)));
        assert_eq!(machine.demand.heat, heat_up, "{accessory:?}: the first water cools the boiler");
        machine.run_until("the steam", |seen| matches!(seen.demand.heat, Heat::Steam(_)));
        let steam = Heat::Steam(Reading::at(Temperature::from_degrees(degrees)));
        assert_eq!(machine.demand.heat, steam, "{accessory:?}");
    }
}

#[test]
fn each_milk_program_has_its_accessory() {
    let recipe = Recipe { milk: 100, ..Recipe::default() };
    let all = [
        Accessory::None,
        Accessory::Spout,
        Accessory::HotMilk,
        Accessory::HotMilkCleaning,
        Accessory::Unknown,
        Accessory::ColdMilk,
        Accessory::ColdMilkCleaning,
    ];
    for (code, fitting) in
        [(0x13, vec![Accessory::HotMilk, Accessory::ColdMilk]), (0x0F, vec![Accessory::HotMilk, Accessory::ColdMilk])]
    {
        for accessory in all {
            let mut machine = Machine::ready();
            machine.idle(100);
            machine.fit(accessory);
            let is_steaming = !serve(&mut machine, code, recipe).is_empty();
            assert_eq!(is_steaming, fitting.contains(&accessory), "{code:#04X} with {accessory:?}");
            assert_eq!(machine.view.alarms.contains(Alarm::MilkDirty), is_steaming, "{code:#04X} with {accessory:?}");
        }
    }
}

#[test]
fn a_rinse_goes_through_the_empty_brew_unit() {
    let mut machine = Machine::ready();
    machine.start(0x6D, None);
    assert_eq!(machine.view.function, Function::Rinse, "a rinse");
    assert_eq!(deeds(&mut machine), vec![HOME, MEASURE, brew(Pattern::Fill, 70), HOME], "70 ml");
}

#[test]
fn coffee_in_the_brew_unit_is_ejected_before_a_rinse() {
    let mut machine = Machine::ready();
    machine.loaded = 44;
    machine.start(0x6D, None);
    machine.run_until("home", |seen| deed(&seen.demand) == Some(MEASURE));
    machine.loaded = 44;
    assert_eq!(deeds(&mut machine), vec![MEASURE, HOME, MEASURE, brew(Pattern::Fill, 70), HOME], "a second try");
}

#[test]
fn a_jammed_brew_unit_gets_no_water() {
    let mut machine = Machine::ready();
    machine.start(0x6D, None);
    machine.run_until("home", |seen| deed(&seen.demand) == Some(MEASURE));
    machine.loaded = 90;
    assert_eq!(deeds(&mut machine), vec![MEASURE, HOME], "given up");
    assert!(machine.view.alarms.contains(Alarm::GroundsFull), "the user looks into the machine");
}

#[test]
fn cleaning_needs_a_container_in_the_cleaning_position() {
    let mut machine = Machine::ready();
    machine.idle(100);
    machine.start(0x6E, None);
    assert_eq!(machine.view.function, Function::Ready, "refused");
    machine.fit(Accessory::HotMilkCleaning);
    machine.idle(300);
    assert_eq!((machine.code(), machine.view.question), (0x6E, Some(Question::Confirm)), "it asks");
    machine.idle(5_000);
    let expected = Demand { heat: Heat::Hold(Reading::at(Temperature::from_degrees(90))), ..Demand::default() };
    assert_eq!(machine.demand, expected, "only the boiler gets ready");
    machine.send(Command::Confirm);
    let washing = Deed::Pump(Pattern::Clean, Amount::Time(8_500), OUTLET_PATH);
    assert_eq!(deeds(&mut machine), vec![washing], "cleaned");
    machine.idle(5_000);
    assert_eq!(machine.view.function, Function::Ready, "once is enough");
}

#[test]
fn a_container_that_is_turned_after_the_milk_is_cleaned_at_once() {
    for is_water_low in [false, true] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.idle(1_000);
        machine.observation.inputs.is_water_low = is_water_low;
        machine.fit(Accessory::HotMilkCleaning);
        machine.idle(300);
        assert_eq!(machine.code(), if is_water_low { 0x67 } else { 0x6E }, "enough water: {}", !is_water_low);
        assert!(!machine.is_asking(), "no question");
        if is_water_low {
            machine.set_closed(false);
            machine.idle(5_000);
            machine.observation.inputs.is_water_low = false;
            machine.set_closed(true);
            machine.idle(1_000);
            assert_eq!((machine.code(), machine.is_asking()), (0x6E, true), "it asks after the refill");
        }
    }
}

#[test]
fn a_hot_boiler_is_not_cooled_before_the_cleaning() {
    for reading in [655, 847] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::ColdMilkCleaning);
        machine.set_boiler(Reading::new(reading));
        machine.start(0x6E, None);
        let washing = Deed::Pump(Pattern::Clean, Amount::Time(8_500), OUTLET_PATH);
        assert_eq!(deeds(&mut machine), vec![washing], "{reading}: all water passes the milk container");
    }
}

#[test]
fn switching_off_rinses_only_after_coffee() {
    let mut machine = Machine::ready();
    machine.start(0x6B, None);
    assert_eq!(machine.view.function, Function::SwitchOff, "switching off");
    let park = Deed::Move(Stroke::Park);
    assert_eq!(deeds(&mut machine), vec![HOME, MEASURE, park], "nothing to rinse");
    assert_eq!(machine.view.function, Function::Standby, "standby");
    machine.press_key();
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
    serve(&mut machine, 0x02, espresso());
    machine.press_key();
    assert_eq!(deeds(&mut machine), vec![HOME, MEASURE, brew(Pattern::Full, 25), park], "after a coffee");
}

#[test]
fn empty_recipes_end_cleanly() {
    let mut machine = Machine::ready();
    for recipe in [
        Recipe::default(),
        Recipe { cups: 0, ..espresso() },
        Recipe { coffee: Millilitres::ZERO, ..espresso() },
        Recipe { pre_rinse: true, ..Recipe::default() },
    ] {
        machine.start(0x02, Some(recipe));
        machine.idle(100);
        assert_eq!(machine.view.function, Function::Ready, "ready after {recipe:?}");
    }
}

#[test]
fn other_functions_leave_the_machine_ready() {
    let mut machine = Machine::ready();
    for code in [0x00, 0x01, 0x67, 0x69, 0x6A, 0x6C, 0x6E, 0x70, 0x73, 0x75] {
        machine.start(code, None);
        assert_eq!(machine.view.function, Function::Ready, "code {code:#04X}");
    }
}

#[test]
fn the_amounts_of_a_drink_stay_until_the_next_one() {
    let mut machine = Machine::ready();
    machine.start(0x02, Some(espresso()));
    assert_eq!(machine.view.drink, 1, "its number");
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
    machine.start(0x6D, None);
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
    assert_eq!((machine.view.drink, machine.view.coffee), (0, Millilitres::new(40)), "a rinse is no drink");
    machine.start(0x02, Some(espresso()));
    assert_eq!(machine.view.coffee, Millilitres::ZERO, "the next one");
}

#[test]
fn a_confirmation_ends_the_milk_and_starts_the_coffee() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    machine.start(0x10, Some(Recipe { milk: 300, ..espresso() }));
    machine.run_until("milk", |seen| seen.view.milk > 20);
    machine.send(Command::Confirm);
    assert_eq!(machine.demand.heat, Heat::Off, "no more heat");
    assert_eq!(machine.demand.valves, OUTLET_PATH, "the pressure falls");
    assert!(deeds(&mut machine).contains(&Deed::Grind(10_500)), "the coffee follows");
}

#[test]
fn a_confirmation_ends_all_cups() {
    let mut machine = Machine::ready();
    machine.start(0x02, Some(Recipe { cups: 2, ..espresso() }));
    machine.run_until("coffee", |seen| seen.view.coffee > Millilitres::new(10));
    machine.send(Command::Confirm);
    assert_eq!(deeds(&mut machine), vec![HOME], "no second cup");
}

#[test]
fn the_progress_only_rises() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    machine.start(0x10, Some(Recipe { cups: 2, milk: 200, ..espresso() }));
    let mut last = 0;
    while machine.view.function == Function::Drink {
        assert!(machine.view.progress >= last, "{} after {last}", machine.view.progress);
        last = machine.view.progress;
        machine.step(None);
    }
    assert_eq!(last, 100, "complete");
}

#[test]
fn the_longest_beverages_end() {
    let most = Recipe { coffee: Millilitres::new(1_000), cups: 6, milk: 1_800, ..espresso() };
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    let list = serve(&mut machine, 0x10, most);
    let count = |volume| list.iter().filter(|&each| *each == brew(Pattern::Full, volume)).count();
    assert_eq!((count(26), count(12)), (0, 6), "six cups, also the first one after steam");
}

#[test]
fn a_milk_container_that_is_turned_early_is_cleaned() {
    let mut machine = Machine::ready();
    machine.idle(100);
    machine.fit(Accessory::HotMilk);
    machine.idle(300);
    machine.start(0x1C, Some(Recipe { milk: 100, ..Recipe::default() }));
    machine.run_until("milk", |seen| seen.view.milk > 50);
    machine.fit(Accessory::HotMilkCleaning);
    machine.run_until("the question", |seen| (seen.code(), seen.is_asking()) == (0x6E, true));
    assert!(machine.view.alarms.contains(Alarm::MilkDirty), "the container is not clean");
    machine.send(Command::Stop);
    machine.idle(5_000);
    assert_eq!(machine.view.function, Function::Ready, "it asks once");
    machine.start(0x6E, None);
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
    assert!(!machine.view.alarms.contains(Alarm::MilkDirty), "clean");
}

#[test]
fn a_recipe_can_have_temperatures_of_its_own() {
    let hottest = |is_fixed| {
        let mut machine = Machine::ready();
        machine.set_boiler(Reading::at(Temperature::from_degrees(20)));
        machine.step(None);
        machine.start(0x02, Some(Recipe { is_fixed, ..espresso() }));
        machine.run_until("heat for the first water", |seen| matches!(seen.demand.heat, Heat::Flow(_)));
        machine.demand.heat
    };
    assert_eq!(hottest(false), Heat::Flow(Reading::at(Temperature::from_degrees(113))), "of the setting");
    assert_eq!(hottest(true), Heat::Flow(Reading::at(Temperature::from_degrees(111))), "of the recipe");
}

#[test]
fn a_hot_boiler_is_cooled_before_the_hot_water() {
    for (reading, is_cooled) in [(655, false), (847, true)] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::Spout);
        machine.set_boiler(Reading::new(reading));
        let water = Recipe { water: Millilitres::new(200), ..Recipe::default() };
        machine.start(0x28, Some(water));
        machine.run_until("water", |seen| seen.demand.pump.is_some());
        let pattern = machine.demand.pump.map(|order| order.task.pattern);
        assert_eq!(pattern == Some(Pattern::Chill), is_cooled, "{reading}: {pattern:?}");
        assert_eq!(machine.demand.valves.outlet, !is_cooled, "{reading}: no steam from the spout");
        machine.run_until("the cup", |seen| seen.demand.valves.outlet);
        assert_eq!(machine.view.water, Millilitres::ZERO, "{reading}: the cooling water is not in the cup");
    }
}

#[test]
fn ground_coffee_is_brewed_before_its_water() {
    let mut machine = Machine::ready();
    machine.loaded = 40;
    machine.leftover = 40;
    let water = Millilitres::new(100);
    machine.start(0x2F, Some(Recipe { coffee_first: true, dose: None, water, ..espresso() }));
    machine.run_until("ready", |seen| {
        assert!(!seen.is_asking(), "nothing is missing");
        seen.view.function == Function::Ready
    });
    assert!(machine.view.coffee >= Millilitres::new(40) && machine.view.water >= water, "coffee and water");
}

#[test]
fn few_beans_are_asked_for_once() {
    for (thickness, questions) in [(30, 0), (21, 1), (11, 1)] {
        let mut machine = Machine::ready();
        machine.start(0x02, Some(espresso()));
        let mut asked = 0_u32;
        while machine.view.function == Function::Drink {
            if machine.loaded > thickness {
                machine.loaded = thickness;
            }
            if machine.view.alarms.contains(Alarm::Waiting) {
                assert_eq!(machine.view.coffee, Millilitres::ZERO, "{thickness}: no brown water");
                asked = asked.strict_add(1);
                machine.send(Command::Confirm);
            } else {
                machine.step(None);
            }
        }
        assert_eq!(asked, questions, "{thickness} of 44 edges");
        assert!(machine.view.coffee >= Millilitres::new(40), "{thickness}: a coffee in the end");
    }
}

#[test]
fn standby_does_not_forget_the_milk() {
    for is_removed in [false, true] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.start(0x1C, Some(Recipe { milk: 100, ..Recipe::default() }));
        machine.run_until("ready", |seen| seen.view.function == Function::Ready);
        machine.press_key();
        machine.run_until("standby", |seen| seen.view.function == Function::Standby);
        machine.idle(1_000);
        assert!(!machine.view.alarms.contains(Alarm::MilkDirty), "nobody looks");
        if is_removed {
            machine.fit(Accessory::None);
        }
        machine.idle(1_000);
        if is_removed {
            // It comes back clean.
            machine.fit(Accessory::HotMilk);
        }
        machine.press_key();
        machine.run_until("ready", |seen| seen.view.function == Function::Ready);
        machine.idle(1_000);
        assert_eq!(machine.view.alarms.contains(Alarm::MilkDirty), !is_removed, "removed: {is_removed}");
    }
}

#[test]
fn a_coffee_that_is_ground_before_its_milk_survives_an_open_machine() {
    for name in ["Milk(Warm)", "Milk(Cool)"] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.start(0x10, Some(Recipe { milk: 120, ..espresso() }));
        machine.run_until(name, |seen| {
            let is_working = seen.demand.grinder.is_some() || name == "Milk(Cool)";
            is_working && format!("{:?}", seen.session).contains(name)
        });
        machine.set_closed(false);
        machine.idle(300);
        machine.set_closed(true);
        machine.run_until("ready", |seen| seen.view.function == Function::Ready);
        assert!(machine.view.coffee >= Millilitres::new(40), "{name}: {:?}", machine.view.coffee);
        assert_eq!(machine.view.milk, 120, "{name}: with its milk");
    }
}

#[test]
fn the_cooling_water_after_the_milk_is_no_steam_for_the_limescale() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    machine.start(0x10, Some(Recipe { milk: 120, ..espresso() }));
    machine.run_until("the cooling water", |seen| {
        seen.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Chill)
    });
    machine.records.clear();
    machine.run_until("the coffee", |seen| format!("{:?}", seen.session).contains("Coffee("));
    let scale: Vec<u32> = machine
        .records
        .iter()
        .filter_map(|&record| if let Record::Add(counter, count) = record { Some((counter, count)) } else { None })
        .filter(|&(counter, _)| counter == Parameter::new(1_000))
        .map(|(_, count)| count)
        .collect();
    assert!(!scale.is_empty(), "the water counts");
    assert!(scale.iter().all(|&count| count == 10), "ten for each pulse, not twelve times as much: {scale:?}");
}

#[test]
fn the_boiler_is_cooled_between_milk_and_coffee_before_the_brew_unit_closes() {
    for (is_water_low, pattern) in [(false, Pattern::Chill), (true, Pattern::Cool)] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.start(0x10, Some(Recipe { milk: 120, ..espresso() }));
        machine.run_until("the steam", |seen| matches!(seen.demand.heat, Heat::Steam(_)));
        machine.observation.inputs.is_water_low = is_water_low;
        machine
            .run_until("the cooling water", |seen| seen.demand.pump.is_some_and(|order| order.task.pattern == pattern));
        assert_eq!(machine.demand.brew.is_some(), is_water_low, "{pattern:?}: with little water it flows later");
    }
}

#[test]
fn an_accessory_that_is_gone_after_the_pause_ends_the_milk() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    machine.start(0x10, Some(Recipe { milk: 120, ..espresso() }));
    machine.run_until("grinding", |seen| seen.demand.grinder.is_some());
    machine.set_closed(false);
    machine.fit(Accessory::None);
    machine.idle(300);
    machine.set_closed(true);
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
}

#[test]
fn the_water_of_a_cold_coffee_is_cold() {
    let water = Millilitres::new(100);
    for coffee_first in [false, true] {
        let mut machine = Machine::ready();
        machine.start(0x34, Some(Recipe { coffee_first, water, ..espresso() }));
        machine.run_until("ready", |seen| {
            assert!(
                seen.view.function != Function::Drink || seen.demand.heat == Heat::Off,
                "no heat: {:?}",
                seen.demand
            );
            let is_water = seen.demand.pump.is_some_and(|order| order.task.pattern == Pattern::ColdRinse);
            assert!(!is_water || seen.demand.valves == Valves::default(), "past the boiler");
            seen.view.function == Function::Ready
        });
        assert!(machine.view.water >= water, "water first: {coffee_first}");
    }
}
