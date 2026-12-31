//! What must hold in each step of each program.

use super::{BREW_PATH, Machine, STEP, are_motors_off, espresso, is_off, is_still};
use alloc::{format, string::String, vec::Vec};
use ecam_model::{
    command::{Action, Recipe},
    demand::{Amount, Demand, Grind, Heat, Order, Valves, Water},
    fault::Fault,
    observation::Accessory,
    settings::Settings,
    thermistor::Reading,
    units::{Millilitres, Temperature},
    view::Alarm,
};

/// Steps that the walk has to reach.
const STEPS: [&str; 90] = [
    "Cleaning(Ask)",
    "Cleaning(Rest)",
    "Cleaning(Warm)",
    "Cleaning(Wash)",
    "Coffee(Brew(",
    "Coffee(Clear)",
    "Coffee(Drip)",
    "Coffee(Dwell(",
    "Coffee(Eject)",
    "Coffee(Extra)",
    "Coffee(Grind)",
    "Coffee(Home)",
    "Coffee(Infuse(",
    "Coffee(Lead(",
    "Coffee(Press)",
    "Coffee(Rest(",
    "Coffee(Settle)",
    "Coffee(Steep(",
    "Coffee(Tamp(",
    "Descale(Finish)",
    "Descale(Refill(",
    "Descale(Refresh(Spent))",
    "Descale(Rest)",
    "Descale(Resume)",
    "Descale(Return(",
    "Descale(Run(",
    "Descale(Start)",
    "Descale(Store)",
    "Descale(Warm)",
    "Empty(Ask)",
    "Empty(Blow)",
    "Empty(BlowAgain)",
    "Empty(BlowBoth)",
    "Empty(BlowSpout)",
    "Empty(Dry)",
    "Empty(Finish)",
    "Empty(First)",
    "Empty(Heat)",
    "Empty(Home(First))",
    "Empty(Mark)",
    "Empty(Park)",
    "Empty(Press(First))",
    "Empty(Store)",
    "Empty(Vent)",
    "End(Drip)",
    "End(Eject)",
    "End(Press)",
    "End(Rest(",
    "End(Vent(",
    "End(Wet(",
    "Exercise(Ask)",
    "Exercise(Home)",
    "Exercise(Park)",
    "Exercise(Press)",
    "Fill(Ask)",
    "Fill(Home)",
    "Fill(Last)",
    "Fill(Main)",
    "Fill(Rest)",
    "Filter(Rest)",
    "Filter(Vent)",
    "Filter(Wash)",
    "Milk(Cool)",
    "Milk(Drain)",
    "Milk(Fade)",
    "Milk(Flash)",
    "Milk(Froth)",
    "Milk(Purge)",
    "Milk(Tail)",
    "Milk(Warm)",
    "Refill(Beans)",
    "Refill(Powder)",
    "Repair(Ask)",
    "Repair(Fit)",
    "Repair(Home(",
    "Repair(Locate)",
    "Repair(Park)",
    "Repair(Press(",
    "Repair(Prime)",
    "Repair(Return)",
    "Water(Cool(",
    "Water(Delay(",
    "Water(Drip)",
    "Water(Pump)",
    "Water(Rest)",
    "Water(Settle)",
    "Water(Warm)",
    "Rinse, step: Home(Second)",
    "Rinse, step: Press(Second)",
    "Rinse, step: Rest",
];

/// Machine at the start of a step, with a name for messages.
type Snapshot = (String, Machine);

/// Program with the accessory that it needs.
struct Case {
    /// Accessory.
    accessory: Accessory,
    /// Code.
    code:      u8,
    /// Recipe.
    recipe:    Option<Recipe>,
}

impl Case {
    /// Create from its parts.
    const fn new(code: u8, accessory: Accessory, recipe: Option<Recipe>) -> Self { Self { accessory, code, recipe } }
}

/// Get a machine at the start of each step of each program.
fn walk() -> Vec<Snapshot> {
    let milk = Recipe { milk: 120, ..Recipe::default() };
    let water = Recipe { water: Millilitres::new(100), ..Recipe::default() };
    let long = Recipe { pre_rinse: false, water: Millilitres::new(100), ..espresso() };
    let mut list = Vec::new();
    for Case { accessory, code, recipe } in [
        Case::new(0x02, Accessory::None, Some(Recipe { cups: 2, ..espresso() })),
        Case::new(0x06, Accessory::None, Some(espresso())),
        Case::new(0x07, Accessory::None, Some(espresso())),
        Case::new(0x10, Accessory::HotMilk, Some(Recipe { milk: 120, ..espresso() })),
        Case::new(0x0F, Accessory::ColdMilk, Some(milk)),
        Case::new(0x26, Accessory::Spout, Some(milk)),
        Case::new(0x27, Accessory::HotMilkCleaning, Some(milk)),
        Case::new(0x28, Accessory::Spout, Some(water)),
        Case::new(0x29, Accessory::None, Some(long)),
        Case::new(0x6B, Accessory::None, None),
        Case::new(0x6D, Accessory::None, None),
        Case::new(0x6E, Accessory::HotMilkCleaning, None),
        Case::new(0x6F, Accessory::Spout, None),
        Case::new(0x71, Accessory::Spout, None),
        Case::new(0x74, Accessory::Spout, None),
        Case::new(0x79, Accessory::None, None),
    ] {
        let mut machine = Machine::ready();
        machine.fit(accessory);
        machine.send(Action::Start, code, recipe);
        assert_eq!(machine.view.function, code, "started");
        follow(&mut machine, &mut list);
    }
    for command in [Action::Stop, Action::Confirm] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.send(Action::Start, 0x10, Some(Recipe { milk: 120, ..espresso() }));
        machine.idle(8_000);
        machine.send(command, 0x10, None);
        follow(&mut machine, &mut list);
    }
    for fault in [Fault::NoFlow, Fault::BrewBlocked, Fault::BrewMissing] {
        for has_stroke in [true, false] {
            let mut machine = Machine::ready();
            machine.fit(Accessory::Spout);
            if !has_stroke {
                machine.report.stroke = None;
            }
            machine.send(Action::Start, 0x02, Some(espresso()));
            machine.run_until("work", |seen| {
                if fault == Fault::NoFlow { seen.demand.pump.is_some() } else { seen.demand.brew.is_some() }
            });
            machine.give_up(fault);
            follow(&mut machine, &mut list);
        }
    }
    walk_special(&mut list);
    list
}

/// Add the steps that need a certain history.
fn walk_special(list: &mut Vec<Snapshot>) {
    let mut start = Machine::new(&Settings::default());
    start.idle(1_000);
    start.press_key();
    follow(&mut start, list);

    for (code, first, amount) in [(0x32, 0x6D, None), (0x02, 0x33, Some(espresso()))] {
        // Hot water before a cold beverage, and cold water before a hot one.
        let mut rinsed = Machine::ready();
        for _ in 0_u8..2 {
            rinsed.send(Action::Start, first, amount);
            rinsed.run_until("ready", |seen| seen.view.function == 0x67);
        }
        rinsed.send(Action::Start, code, Some(Recipe { pre_rinse: true, ..espresso() }));
        assert!(rinsed.view.step == 5, "{code:#X} asks for the rinse");
        follow(&mut rinsed, list);
    }

    let mut beans = Machine::ready();
    beans.send(Action::Start, 0x02, Some(Recipe { dose: None, ..espresso() }));
    follow(&mut beans, list);

    let mut empty = Machine::ready();
    empty.send(Action::Start, 0x02, Some(espresso()));
    empty.run_until("coffee is ground", |seen| seen.view.sub_state == 5);
    empty.loaded = 0;
    follow(&mut empty, list);

    let mut powder = Machine::ready();
    powder.leftover = 40;
    powder.send(Action::Start, 0x02, Some(Recipe { cups: 2, dose: None, ..espresso() }));
    follow(&mut powder, list);

    let mut dirty = Machine::ready();
    dirty.leftover = 44;
    dirty.send(Action::Start, 0x6D, None);
    follow(&mut dirty, list);

    let mut hot = Machine::ready();
    hot.set_boiler(Reading::at(Temperature::from_degrees(140)));
    hot.fit(Accessory::HotMilkCleaning);
    hot.send(Action::Start, 0x6E, None);
    follow(&mut hot, list);

    let mut steamed = Machine::ready();
    steamed.set_boiler(Reading::at(Temperature::from_degrees(140)));
    steamed.fit(Accessory::Spout);
    let water = Recipe { water: Millilitres::new(100), ..Recipe::default() };
    steamed.send(Action::Start, 0x28, Some(water));
    follow(&mut steamed, list);

    let mut turned = Machine::ready();
    turned.idle(100);
    turned.fit(Accessory::HotMilkCleaning);
    turned.idle(300);
    follow(&mut turned, list);

    let mut used = Machine::ready();
    used.send(Action::Start, 0x02, Some(espresso()));
    used.run_until("ready", |seen| seen.view.function == 0x67);
    used.send(Action::Start, 0x6B, None);
    follow(&mut used, list);

    let mut fresh = Machine::new(&Settings { is_new: true, ..Settings::default() });
    fresh.idle(1_000);
    fresh.fit(Accessory::Spout);
    let mut raised = fresh.clone();
    raised.observation.inputs.home = false;
    raised.observation.inputs.pressed = true;
    follow(&mut raised, list);
    follow(&mut fresh, list);

    let mut left = Machine::new(&Settings { is_descaling: true, ..Settings::default() });
    left.idle(1_000);
    left.fit(Accessory::Spout);
    left.press_key();
    left.idle(500);
    follow(&mut left, list);

    let mut loaded = Machine::ready();
    loaded.send(Action::Start, 0x02, Some(espresso()));
    loaded.run_until("coffee is ground", |seen| seen.view.sub_state == 5);
    loaded.send(Action::Stop, 0, None);
    follow(&mut loaded, list);

    let mut broken = Machine::ready();
    broken.send(Action::Start, 0x02, Some(espresso()));
    broken.run_until("coffee is ground", |seen| seen.view.sub_state == 5);
    broken.fail(Fault::LoadTime);
    broken.step(None);
    broken.send(Action::Confirm, 0, None);
    broken.send(Action::Start, 0x02, Some(espresso()));
    follow(&mut broken, list);

    let mut more = Machine::ready();
    more.send(Action::Start, 0x02, Some(espresso()));
    more.run_until("the end of the water", |seen| seen.view.step == 4);
    more.send(Action::More, 0x02, None);
    follow(&mut more, list);
}

/// Run a program to its end and remember the machine at each new step.
fn follow(machine: &mut Machine, list: &mut Vec<Snapshot>) {
    let mut before = None;
    let mut refills = 0_u32;
    for _ in 0_u32..1_080_000 {
        let view = machine.view;
        if matches!(view.function, 0x67 | 0x69) {
            return;
        }
        let current = (view.function, view.step, view.sub_state, machine.demand);
        if before != Some(current) {
            list.push((format!("{:#04X} step {:#04X}.{}", current.0, current.1, current.2), machine.clone()));
            before = Some(current);
        }
        let is_care = matches!((view.function, view.step), (0x6F | 0x74, 4));
        let is_repair = matches!((view.function, view.step), (0x73, 1));
        if is_care || is_repair || matches!(view.step, 3 | 5 | 6 | 7) {
            if view.function == 0x74 {
                machine.observation.inputs.is_water_low = true;
            }
            // Coffee that is missing twice is missing for good.
            refills = refills.strict_add(format!("{:?}", machine.session).contains("Refill(Powder)").into());
            let answer =
                if view.alarms.contains(Alarm::Waiting) || refills > 2 { Action::Stop } else { Action::Confirm };
            match view.function {
                0x71 => machine.send(Action::Start, 0x71, None),
                0x73 => {
                    machine.observation.inputs.tank = false;
                    machine.idle(100);
                    machine.observation.inputs.tank = true;
                    machine.step(None);
                },
                _ => machine.send(answer, 0, None),
            }
        } else {
            machine.step(None);
        }
    }
    assert!(matches!(machine.view.function, 0x67 | 0x69), "the program does not end: {:?}", machine.session);
}

/// Whether the pump is off, or only wets dry coffee before it is ejected.
fn wets_at_most(machine: &Machine) -> bool {
    machine.demand.pump.is_none_or(|order| {
        machine.view.step == 0x1A && matches!(order.task.amount, Amount::Volume(volume) if volume.get() <= 11)
    })
}

/// Whether `order` is the rest of a job before a pause.
fn is_resumed(order: Order<Water>) -> bool { order.task.amount == Amount::Resume }

/// Whether nothing works except the boiler that a ready machine keeps warm.
fn is_quiet(machine: &Machine) -> bool {
    let rest = Demand { heat: Heat::Off, ..machine.demand };
    is_off(&machine.demand) || is_off(&rest) && matches!(machine.view.function, 0x67 | 0x6E)
}

/// Whether `machine` is turning off.
const fn is_turning_off(machine: &Machine) -> bool { machine.view.function == 0x6B }

/// Get the degrees that the original holds in `start` while tank or grounds
/// container are missing, `None` for a boiler that stays off.
fn held(start: &Machine) -> Option<&'static [u8]> {
    let state = format!("{:?}", start.session);
    let is_asking = matches!(start.view.step, 1 | 3 | 5..=7);
    match start.view.function {
        // The question between two cups.
        0x02 if start.view.step == 6 => None,
        // The parts through the coffee and through the empty brew unit.
        0x02 | 0x06 | 0x07 | 0x29 | 0x32 if !is_asking && start.view.state != 7 => Some(&[96]),
        0x02 | 0x06 | 0x07 | 0x29 if !is_asking => Some(&[95, 96, 99, 100]),
        0x10 if start.view.state == 7 => Some(&[95, 99, 100]),
        // A full cup.
        0x02..=0x60 if start.view.step == 7 && state.contains("Remove") => Some(&[96]),
        0x67 => Some(&[90]),
        0x6D => Some(&[95]),
        _ => None,
    }
}

#[test]
fn in_an_open_machine_only_the_boiler_and_the_valves_of_the_original_work() {
    for (name, start) in walk() {
        for (tank, container) in [(false, true), (true, false), (false, false)] {
            let mut machine = start.clone();
            machine.observation.inputs.tank = tank;
            machine.observation.inputs.container = container;
            for time in [STEP, 3_000] {
                machine.idle(time);
                let Demand { brew: _, grinder: _, heat, pump: _, valves } = machine.demand;
                assert!(is_still(&machine.demand), "{name}: {:?}", machine.demand);
                let is_kept = held(&start).is_some();
                // The question of the cleaning keeps what it had, the pauses of
                // the descaling and the end of the filling keep their valves,
                // and the last heat-up of the descaling needs no tank.
                let is_other = matches!(start.view.function, 0x6C | 0x6E | 0x6F);
                match held(&start) {
                    // The program is over.
                    _ if machine.view.function == 0x67 => {},
                    Some(list) => {
                        let targets = list.iter().map(|&degrees| Reading::at(Temperature::from_degrees(degrees)));
                        let is_known = targets.clone().any(|target| heat == Heat::Hold(target));
                        assert!(is_known || is_off(&machine.demand), "{name}: {heat:?}");
                    },
                    None => assert!(is_other || heat == Heat::Off, "{name}: {heat:?}"),
                }
                let is_closed = valves == Valves::default();
                assert!(is_closed || is_other || is_kept && valves == start.demand.valves, "{name}: {valves:?}");
            }
        }
    }
}

#[test]
fn a_pause_keeps_the_valves_open_for_three_minutes() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("half of the coffee", |seen| seen.view.coffee >= Millilitres::new(20));
    machine.set_closed(false);
    machine.idle(100);
    let hold = Heat::Hold(Reading::at(Temperature::from_degrees(100)));
    assert_eq!(machine.demand, Demand { heat: hold, valves: BREW_PATH, ..Demand::default() }, "as in the original");
    machine.idle(179_800);
    assert_eq!(machine.demand.valves, BREW_PATH, "just before");
    machine.idle(200);
    assert_eq!(machine.demand, Demand { heat: hold, ..Demand::default() }, "only the boiler stays warm");
    machine.set_closed(true);
    machine.step(None);
    let heat = Heat::HeatUp(Reading::at(Temperature::from_degrees(113)));
    assert_eq!(machine.demand, Demand { heat, valves: BREW_PATH, ..Demand::default() }, "it heats first");
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    assert!(machine.demand.pump.is_some_and(is_resumed), "the rest of the water");
    assert!(machine.report.boiler >= Some(Temperature::new(11_200)), "hot: {:?}", machine.report.boiler);
}

#[test]
fn water_flows_at_once_after_a_short_pause() {
    for (time, is_short) in [(9_000, true), (11_000, false)] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, 0x02, Some(espresso()));
        machine.run_until("half of the coffee", |seen| seen.view.coffee >= Millilitres::new(20));
        machine.set_closed(false);
        machine.idle(time);
        machine.set_closed(true);
        machine.step(None);
        assert_eq!(machine.demand.pump.is_some_and(is_resumed), is_short, "{time} ms: {:?}", machine.demand);
    }
}

#[test]
fn the_boiler_is_hot_before_water_flows_after_a_pause() {
    for (name, start) in walk() {
        let is_care = start.view.function == 0x6F && start.view.step == 4;
        if is_off(&start.demand) && (is_care || matches!(start.view.step, 3 | 5..=7)) {
            // A question is no pause. The boiler is off as in the original.
            continue;
        }
        let mut machine = start.clone();
        machine.set_closed(false);
        // A rest of the descaling takes 15 s, and the pause begins after it.
        machine.idle(30_000);
        if machine.demand.heat == Heat::Off {
            machine.set_boiler(Reading::at(Temperature::from_degrees(30)));
        }
        machine.set_closed(true);
        machine.send(Action::Confirm, 0, None);
        for _ in 0_u32..12_000 {
            if matches!(machine.view.function, 0x67 | 0x69) || machine.view.function != start.view.function {
                break;
            }
            if let Heat::Flow(target) = machine.demand.heat
                && machine.demand.pump.is_some()
            {
                // The original cleans from 70 °C and rinses from 80 °C on.
                let least = match machine.view.function {
                    0x6D => 80,
                    0x6E => 70,
                    _ => target.temperature().hundredths().strict_div(100).saturating_cast::<u8>(),
                };
                let shown = machine.report.boiler.unwrap_or_default();
                let is_hot = shown.above(Temperature::from_degrees(least)) > -100_i32;
                assert!(is_hot, "{name}: {shown:?} for {target:?}");
                break;
            }
            machine.step(None);
        }
    }
}

#[test]
fn each_program_goes_on_or_ends_when_the_tank_is_back() {
    for (name, mut machine) in walk() {
        let before = machine.view;
        let was_asking = is_off(&machine.demand) && matches!(before.step, 3 | 5..=7);
        machine.set_closed(false);
        machine.idle(1_000);
        machine.set_closed(true);
        machine.step(None);
        let (function, step) = (before.function, before.step);
        match function {
            // Hot water, steam and milk end. Coffee that is already ground is
            // thrown away.
            0x0F | 0x26 | 0x27 | 0x28 => {
                machine.run_until(&name, |seen| {
                    let is_over = seen.view.function == 0x67;
                    let is_idle = seen.demand.pump.is_none() && seen.demand.heat == Heat::Off;
                    assert!(is_over || is_idle, "{name}: nothing more");
                    is_over
                });
            },
            // These wait for a command.
            0x6E | 0x71 | 0x74 | 0x75 => {
                machine.idle(120_000);
                assert!(is_quiet(&machine), "{name}: {:?}", machine.demand);
            },
            0x6C if step != 0x0E => {
                machine.idle(120_000);
                assert!(machine.view.function != 0x6C || is_off(&machine.demand), "{name}: {:?}", machine.demand);
            },
            0x6F => machine.idle(120_000),
            _ if was_asking => {
                machine.idle(120_000);
                assert!(machine.view.function == function || function == 0x73, "{name}: it still asks");
            },
            // Everything else goes on by itself.
            _ => {
                machine.run_until(&name, |seen| {
                    matches!(seen.view.function, 0x67 | 0x69) || matches!(seen.view.step, 3 | 5..=7)
                });
            },
        }
    }
}

#[test]
fn descaling_waits_for_a_confirmation_only_while_it_works() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::Spout);
    machine.send(Action::Start, 0x6F, None);
    machine.set_closed(false);
    machine.idle(10_000);
    assert!(is_off(&machine.demand), "off");
    machine.set_closed(true);
    machine.idle(60_000);
    assert_eq!((machine.view.step, is_off(&machine.demand)), (3, true), "the first movement waits");
    machine.send(Action::Confirm, 0x6F, None);
    machine.run_until("the pause", |seen| (seen.view.sub_state, seen.view.step) == (6, 0x0A));
    machine.set_closed(false);
    machine.idle(5_000);
    machine.set_closed(true);
    machine.idle(11_000);
    assert_eq!(machine.view.sub_state, 7, "a pause without loads goes on");
    assert!(!is_off(&machine.demand), "and what follows it");
}

#[test]
fn cleaning_without_a_tank_asks_again_with_a_cold_boiler() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilkCleaning);
    machine.send(Action::Start, 0x6E, None);
    machine.run_until("the water", |seen| seen.demand.pump.is_some());
    machine.set_closed(false);
    machine.idle(5_000);
    machine.set_closed(true);
    machine.idle(5_000);
    assert_eq!((machine.view.step, is_off(&machine.demand)), (3, true), "it asks");
    machine.send(Action::Confirm, 0x6E, None);
    machine.idle(200);
    assert!(!is_off(&machine.demand), "the whole cleaning");
}

#[test]
fn a_stop_without_the_tank_is_not_lost() {
    for (name, start) in walk() {
        for action in [Action::Confirm, Action::Stop] {
            let mut machine = start.clone();
            let is_brewing = matches!(start.view.function, 0x02..=0x60) && start.view.step != 6;
            machine.set_closed(false);
            machine.idle(1_000);
            machine.send(action, 0, None);
            assert!(is_still(&machine.demand), "{name}: {action:?} moves nothing while it is open");
            machine.set_closed(true);
            if is_brewing && action == Action::Stop {
                machine.run_until(&name, |seen| {
                    let is_part = |order: Order<Water>| start.demand.pump.is_some() && is_resumed(order);
                    assert!(wets_at_most(seen) || seen.demand.pump.is_some_and(is_part), "{name}: no more water");
                    // A coffee without flow ends with its question.
                    matches!(seen.view.function, 0x67 | 0x75)
                });
            }
            follow(&mut machine, &mut Vec::new());
            assert!(matches!(machine.view.function, 0x67 | 0x69), "{name}: ended after {action:?}");
        }
    }
}

#[test]
fn a_fault_turns_all_loads_off() {
    for (name, start) in walk() {
        for fault in [
            Fault::BoilerSensor,
            Fault::HeaterStuck,
            Fault::HeaterTime,
            Fault::LoadTime,
            Fault::NoRise,
            Fault::OverTemperature,
        ] {
            let mut machine = start.clone();
            let is_sensor = matches!(fault, Fault::BoilerSensor | Fault::NoRise);
            let is_steaming = start.demand.heat.is_steam() || matches!(machine.view.sub_state, 4 | 7 | 12);
            machine.fail(fault);
            machine.step(None);
            if is_sensor && is_steaming {
                // The machine checks in each step that only the 5 ml of cold
                // water flow.
                machine.idle(4_000);
            }
            assert!(is_off(&machine.demand), "{name}: {fault:?} leaves {:?}", machine.demand);
            for _ in 0_u32..6_000 {
                machine.step(None);
                assert!(is_off(&machine.demand), "{name}: {fault:?} stays");
            }
        }
    }
}

#[test]
fn a_stop_turns_the_loads_off_and_ends_the_program() {
    for (name, mut machine) in walk() {
        let function = machine.view.function;
        machine.send(Action::Stop, 0, None);
        // The original ignores the stop in these programs, or asks again.
        if matches!(function, 0x6A..=0x6C | 0x6F | 0x70 | 0x73..=0x75) {
            follow(&mut machine, &mut Vec::new());
            continue;
        }
        let is_moving_home = machine.view.step == 0x1A && machine.demand.brew.is_some();
        let is_late = matches!(machine.view.step, 0x0D | 0x0E) || machine.view.sub_state >= 8;
        let is_ready = matches!(machine.view.function, 0x67 | 0x6A);
        assert!(
            is_ready || is_moving_home || is_late || are_motors_off(&machine.demand),
            "{name}: {:?}",
            machine.demand
        );
        while machine.view.function == function {
            assert!(wets_at_most(&machine) && machine.demand.grinder.is_none(), "{name}: no pump, no grinder");
            machine.step(None);
        }
        // A coffee without flow ends with its question.
        assert!(matches!(machine.view.function, 0x67 | 0x6A | 0x75), "{name}: {:?}", machine.session);
    }
}

#[test]
fn a_silent_control_board_ends_the_program() {
    for (name, mut machine) in walk() {
        let was_turning_off = is_turning_off(&machine);
        let is_automatic = matches!(machine.view.function, 0x70 | 0x73);
        machine.is_linked = false;
        machine.idle(3_000);
        machine.step(None);
        if !is_automatic && !was_turning_off && !is_turning_off(&machine) {
            let is_ready = machine.view.function == 0x67;
            let is_moving_home = matches!(machine.view.step, 0x0D | 0x0E | 0x1A) && machine.demand.brew.is_some();
            assert!(is_ready || are_motors_off(&machine.demand) || is_moving_home, "{name}: {:?}", machine.demand);
        }
        machine.idle(7_010);
        assert!(is_off(&machine.demand), "{name}: standby after 10 s");
        assert_eq!(machine.view.function, 0x69, "{name}: standby after 10 s");
        machine.idle(60_000);
        assert!(is_off(&machine.demand), "{name}: it stays off");
    }
}

#[test]
fn the_power_key_works_in_each_step() {
    for (name, mut machine) in walk() {
        let was_turning_off = is_turning_off(&machine);
        machine.press_key();
        assert!(
            was_turning_off || wets_at_most(&machine) && machine.demand.grinder.is_none(),
            "{name}: {:?}",
            machine.demand
        );
        machine.run_until(&name, |seen| seen.view.function == 0x69);
        assert!(is_off(&machine.demand), "{name}: off");
    }
}

#[test]
fn missing_mains_turn_the_machine_off() {
    for (name, mut machine) in walk() {
        machine.observation.mains.half_wave = None;
        machine.idle(340);
        assert!(is_off(&machine.demand), "{name}: off");
        assert_eq!(machine.view.function, 0x69, "{name}: standby");
        machine.observation.mains.half_wave = Some(10_000);
        machine.idle(60_000);
        assert!(is_off(&machine.demand), "{name}: it stays off");
    }
}

#[test]
fn a_lost_accessory_closes_the_outlet() {
    let mut count = 0_u32;
    for (name, mut machine) in walk() {
        if !machine.demand.valves.outlet {
            continue;
        }
        count = count.strict_add(1);
        machine.fit(Accessory::None);
        machine.step(None);
        // The grinder goes on for the coffee after the milk.
        let Demand { brew, grinder: _, heat, pump, valves } = machine.demand;
        let rest = Demand { brew, grinder: None, heat, pump, valves };
        assert!(is_off(&rest), "{name}: {:?}", machine.demand);
        let function = machine.view.function;
        machine.idle(2_500);
        let waits = matches!(function, 0x6C | 0x6F | 0x71 | 0x74 | 0x75) && is_off(&machine.demand);
        let is_ending = machine.view.step == 0x1A;
        assert!(waits || is_ending || machine.view.function != function, "{name}: the program ends or waits");
    }
    assert!(count > 10, "steps with an open outlet");
}

#[test]
fn the_brew_unit_moves_only_after_the_pressure_has_fallen() {
    for (name, start) in walk() {
        let is_ended_by_user = matches!(start.view.function, 0x02..=0x60 | 0x6D);
        if start.demand.pump.is_none() || start.demand.valves.outlet || !is_ended_by_user {
            continue;
        }
        for (what, action) in [("stop", Action::Stop), ("confirm", Action::Confirm)] {
            let mut machine = start.clone();
            machine.send(action, 0, None);
            for _ in 0_u32..100 {
                assert!(machine.demand.brew.is_none(), "{name}: no movement a second after {what}");
                machine.step(None);
            }
        }
    }
}

#[test]
fn a_paused_coffee_gets_only_the_rest_of_its_water() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(Recipe { coffee: Millilitres::new(100), ..espresso() }));
    machine.run_until("half of the coffee", |seen| seen.view.coffee >= Millilitres::new(50));
    for _ in 0_u8..2 {
        machine.set_closed(false);
        machine.idle(1_000);
        assert_eq!(machine.view.step, 0x0A, "it waits");
        machine.set_closed(true);
        machine.idle(1_000);
    }
    assert!(machine.view.coffee < Millilitres::new(75), "nothing is counted twice");
    let mut most = Millilitres::ZERO;
    while machine.view.function == 0x02 {
        most = most.max(machine.view.coffee);
        machine.step(None);
    }
    assert_eq!(most, Millilitres::new(100), "the whole coffee");
}

#[test]
fn an_interrupted_grinding_goes_on() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("grinding", |seen| seen.demand.grinder.is_some());
    machine.set_closed(false);
    machine.idle(1_000);
    machine.set_closed(true);
    machine.step(None);
    assert_eq!(machine.demand.grinder.map(|order| order.task), Some(Grind::Resume), "the rest of the dose");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(machine.view.coffee >= Millilitres::new(40), "a whole coffee");
}

#[test]
fn a_stop_during_a_pause_of_the_grinder_throws_the_coffee_away() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("grinding", |seen| seen.demand.grinder.is_some());
    machine.set_closed(false);
    machine.send(Action::Stop, 0x02, None);
    machine.idle(1_000);
    machine.set_closed(true);
    machine.step(None);
    while machine.view.function == 0x02 {
        let is_dry = machine.demand.pump.is_none_or(|order| order.task.amount == Amount::Volume(Millilitres::new(5)));
        assert!(machine.demand.grinder.is_none() && is_dry, "at most some drops");
        machine.step(None);
    }
}

#[test]
fn the_walk_covers_all_steps() {
    let list = walk();
    let sessions = format!("{list:?}");
    for step in STEPS {
        assert!(sessions.contains(step), "{step}");
    }
    for purpose in ["Dilution", "PreRinse", "Rinse", "SwitchOff", "SwitchOn"] {
        for position in ["Home(First)", "Press(First)", "Open", "Pump", "Drip", "Return"] {
            let is_known = match purpose {
                "PreRinse" => position != "Home(First)",
                "SwitchOff" => !matches!(position, "Drip" | "Open"),
                "SwitchOn" => position != "Drip",
                _ => true,
            };
            let step = format!("purpose: {purpose}, step: {position}");
            assert_eq!(sessions.contains(&step), is_known, "{step}");
        }
    }
}
