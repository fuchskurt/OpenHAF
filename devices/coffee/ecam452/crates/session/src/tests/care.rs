//! Descaling, filter, emptying, first filling, deep standby and records.

use super::{Machine, STEP, espresso, is_off};
use alloc::vec::Vec;
use core::mem;
use ecam_model::{
    command::{Action, Recipe},
    demand::{Amount, Grind, Heat, Pattern, Stroke},
    fault::Fault,
    observation::Accessory,
    record::{Parameter, Record},
    report::{Evaporation, Progress},
    settings::{Contents, Settings, Storage},
    thermistor::Reading,
    units::{Milligrams, Millilitres, Temperature},
    view::{Alarm, Question},
};

/// Take all records of `machine`.
fn records(machine: &mut Machine) -> Vec<Record> { mem::take(&mut machine.records) }

/// Create a change of the value with `number`.
const fn set(number: u16, value: u32) -> Record { Record::Set(Parameter::new(number), value) }

/// Create a change of the counter with `number`.
const fn add(number: u16, count: u32) -> Record { Record::Add(Parameter::new(number), count) }

/// Start a program with the spout.
fn start(settings: &Settings, code: u8) -> Machine {
    let mut machine = Machine::new(settings);
    machine.idle(1_000);
    machine.fit(Accessory::Spout);
    machine.send(Action::Start, 0x6A, None);
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    records(&mut machine);
    machine.send(Action::Start, code, None);
    assert_eq!(machine.view.function, code, "started");
    machine
}

/// Start the emptying of a tank that the user has already emptied.
fn emptying() -> Machine {
    let mut machine = start(&Settings::default(), 0x74);
    machine.observation.inputs.is_water_low = true;
    machine
}

/// Report that no water flows for the current pump job.
fn dry(machine: &mut Machine) {
    if let Some(order) = machine.demand.pump {
        machine.report.pump = Progress::Failed(order.job, Fault::NoFlow);
    }
}

#[test]
fn descaling_asks_for_fresh_water_and_resets_the_counters() {
    let mut machine = start(&Settings { scale: 900_000, ..Settings::default() }, 0x6F);
    assert!(machine.view.alarms.contains(Alarm::Descale), "due");
    assert_eq!(records(&mut machine), [set(7_005, 1)], "remembered");
    let mut questions = Vec::new();
    while machine.view.function == 0x6F {
        if matches!(machine.view.step, 3..=6) {
            questions.push((machine.view.step, machine.view.question));
            machine.send(Action::Confirm, 0x6F, None);
        } else {
            assert_eq!(machine.view.question, None, "it works");
            machine.step(None);
        }
    }
    let [water, end] = [Question::FillTank, Question::Confirm].map(Some);
    assert_eq!(questions, [(4, water), (5, water), (6, end)], "fresh water, once more, the end");
    assert_eq!(machine.view.function, 0x67, "ready");
    assert!(!machine.view.alarms.contains(Alarm::Descale), "done");
    let list = records(&mut machine);
    for record in [set(7_005, 0), set(1_000, 0), add(1_002, 1)] {
        assert!(list.contains(&record), "{record:?} in {list:?}");
    }
}

#[test]
fn a_descaling_ends_only_with_the_power_key_and_goes_on_later() {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.idle(20_000);
    machine.send(Action::Stop, 0x6F, None);
    assert!(!is_off(&machine.demand), "a stop changes nothing");
    machine.send(Action::Start, 0x6B, None);
    assert_eq!((machine.view.function, machine.view.step), (0x6F, 3), "a start asks");
    machine.idle(4_000_000);
    assert_eq!((machine.view.function, machine.view.step), (0x6F, 3), "without an end");
    machine.press_key();
    machine.run_until("standby", |seen| seen.view.function == 0x69);
    machine.idle(1_000);
    machine.press_key();
    assert_eq!((machine.view.function, machine.view.step), (0x6F, 3), "it asks again");
    assert!(is_off(&machine.demand), "nothing moves");
    machine.send(Action::Confirm, 0x6F, None);
    let heat = Heat::HeatUp(Reading::at(Temperature::from_degrees(80)));
    assert_eq!(machine.demand.heat, heat, "the boiler was off during the question");
    machine.run_until("a movement", |seen| seen.demand.brew.is_some());
    assert_eq!(machine.demand.brew.map(|order| order.task), Some(Stroke::Home), "the brew unit first");
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    let pump = machine.demand.pump.map(|order| (order.task.pattern, order.task.amount));
    assert_eq!(pump, Some((Pattern::Trickle, Amount::Rest)), "the rest of the solution");
}

#[test]
fn coffee_in_the_brew_unit_is_no_part_of_a_descaling() {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.loaded = 91;
    machine.run_until("the repair", |seen| seen.view.function == 0x70);
    machine.run_until("the question", |seen| seen.view.function == 0x6F);
    assert_eq!(machine.view.step, 3, "it begins with the rest of the solution");
}

#[test]
fn an_empty_tank_during_the_rinse_is_refilled() {
    let mut machine = Machine::new(&Settings { is_descaling: true, ..Settings::default() });
    machine.idle(1_000);
    machine.fit(Accessory::Spout);
    machine.press_key();
    while machine.view.step != 0x0B || machine.demand.pump.is_none() {
        let action = if matches!(machine.view.step, 3 | 4) { Action::Confirm } else { Action::Check };
        machine.send(action, 0x6F, None);
    }
    machine.idle(1_000);
    machine.observation.inputs.is_water_low = true;
    let mut dried = machine.clone();
    dry(&mut dried);
    dried.step(None);
    assert!(dried.view.alarms.contains(Alarm::WaterCircuit), "no water flows");
    dried.send(Action::Confirm, 0x6F, None);
    let pattern = dried.demand.pump.map(|order| order.task.pattern);
    assert_eq!(pattern, Some(Pattern::Retry), "the pump tries again, with any level");
    machine.give_up(Fault::TankEmpty);
    assert_eq!(machine.view.step, 5, "it asks for water");
    assert!(is_off(&machine.demand), "off");
    machine.send(Action::Confirm, 0x6F, None);
    assert_eq!(machine.view.step, 5, "the tank is still empty");
    machine.observation.inputs.is_water_low = false;
    machine.send(Action::Confirm, 0x6F, None);
    let rest = machine.demand.pump.map(|order| order.task.amount);
    assert!(matches!(rest, Some(Amount::Volume(volume)) if volume < Millilitres::new(50)), "the rest: {rest:?}");
}

#[test]
fn a_new_filter_is_rinsed_and_counted() {
    let mut machine = start(&Settings { filter: 100_001, has_filter: true, ..Settings::default() }, 0x71);
    assert!(machine.view.alarms.contains(Alarm::Filter), "used up");
    machine.idle(5_000);
    machine.fit(Accessory::None);
    machine.idle(1_000);
    assert_eq!((machine.view.step, is_off(&machine.demand)), (3, true), "it waits for the spout");
    machine.send(Action::Start, 0x71, None);
    assert!(is_off(&machine.demand), "no spout");
    machine.fit(Accessory::Spout);
    machine.idle(1_000);
    assert!(is_off(&machine.demand), "not by itself");
    machine.send(Action::Start, 0x71, None);
    assert!(machine.demand.pump.is_some(), "the user wants it");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(!machine.view.alarms.contains(Alarm::Filter), "a new one");
    let list = records(&mut machine);
    for record in [set(1_005, 0), add(1_004, 1), Record::SetBits(Parameter::new(0x12), 0x80)] {
        assert!(list.contains(&record), "{record:?} in {list:?}");
    }
}

#[test]
fn a_filter_whose_rinse_was_stopped_is_not_new() {
    let mut machine = start(&Settings { filter: 100_001, has_filter: true, ..Settings::default() }, 0x71);
    machine.idle(5_000);
    machine.send(Action::Stop, 0x71, None);
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(machine.view.alarms.contains(Alarm::Filter), "still used up");
    let list = records(&mut machine);
    assert!(!list.contains(&set(1_005, 0)) && !list.contains(&add(1_004, 1)), "nothing is counted: {list:?}");
}

#[test]
fn an_empty_tank_does_not_block_the_new_filter() {
    let mut machine = start(&Settings::default(), 0x71);
    machine.idle(10_000);
    let failed = machine.demand.pump.map(|order| order.job);
    machine.give_up(Fault::TankEmpty);
    // The pump reports its last job until it gets another one.
    let report = failed.map_or(Progress::Idle, |job| Progress::Failed(job, Fault::TankEmpty));
    let wait = |seen: &mut Machine| {
        seen.report.pump = report;
        seen.step(None);
    };
    (0_u8..100).for_each(|_| wait(&mut machine));
    assert_eq!((machine.view.function, is_off(&machine.demand)), (0x71, true), "it waits");
    let mut left = machine.clone();
    left.observation.inputs.key = true;
    (0_u8..30).for_each(|_| wait(&mut left));
    left.observation.inputs.key = false;
    left.observation.inputs.is_clicked = true;
    wait(&mut left);
    left.observation.inputs.is_clicked = false;
    left.run_until("standby", |seen| seen.view.function == 0x69);
    machine.report.pump = report;
    machine.send(Action::Start, 0x71, None);
    let rest = machine.demand.pump.map(|order| order.task.amount);
    assert!(matches!(rest, Some(Amount::Volume(volume)) if volume <= Millilitres::new(401)), "the rest: {rest:?}");
}

#[test]
fn no_water_through_the_filter_is_repaired_and_the_rest_follows() {
    let mut machine = start(&Settings::default(), 0x71);
    machine.idle(10_000);
    dry(&mut machine);
    machine.step(None);
    assert_eq!((machine.view.function, machine.view.step), (0x75, 3), "it asks");
    machine.send(Action::Confirm, 0x75, None);
    assert_eq!(machine.demand.pump.map(|order| order.task.pattern), Some(Pattern::Retry), "a new try");
    machine.run_until("the filter again", |seen| seen.view.function != 0x75);
    machine.idle(5_000);
    assert_eq!((machine.view.function, machine.view.step), (0x71, 3), "it asks");
    assert!(is_off(&machine.demand), "only a start goes on");
    machine.send(Action::Confirm, 0x71, None);
    assert!(is_off(&machine.demand), "a confirmation is not enough");
    machine.send(Action::Start, 0x71, None);
    let rest = machine.demand.pump.map(|order| order.task.amount);
    assert!(matches!(rest, Some(Amount::Volume(volume)) if volume <= Millilitres::new(401)), "the rest: {rest:?}");
}

#[test]
fn an_empty_circuit_is_dried_with_a_way_out() {
    let mut machine = emptying();
    let mut most = Temperature::default();
    while machine.view.step != 4 {
        if let Some(target) = machine.demand.heat.target() {
            most = most.max(target.temperature());
            assert!(machine.demand.valves.outlet, "the steam has a way out");
        }
        let action = if machine.view.step == 3 { Action::Confirm } else { Action::Check };
        machine.send(action, 0x74, None);
    }
    assert_eq!(most, Temperature::from_degrees(110), "the heat of the original");
    assert!(records(&mut machine).contains(&Record::SetBits(Parameter::new(3), 1)), "the machine is new again");
    machine.send(Action::Confirm, 0x74, None);
    assert_eq!(machine.view.function, 0x69, "standby");
    machine.idle(1_000);
    machine.press_key();
    assert_eq!(machine.view.function, 0x6C, "it has to be filled");
}

#[test]
fn a_new_machine_is_filled_before_it_heats() {
    let mut machine = Machine::new(&Settings { is_new: true, ..Settings::default() });
    machine.idle(1_000);
    assert_eq!((machine.view.function, machine.view.step), (0x6C, 1), "it asks by itself, but has no spout");
    assert!(machine.records.contains(&Record::Contents(Contents::default())), "the tank is learned again");
    machine.send(Action::Confirm, 0x6C, None);
    assert!(is_off(&machine.demand), "refused");
    machine.fit(Accessory::Spout);
    machine.step(None);
    assert_eq!(machine.view.step, 3, "it asks");
    machine.send(Action::Confirm, 0x6C, None);
    while machine.view.function == 0x6C {
        assert_eq!(machine.demand.heat, Heat::Off, "no heat");
        machine.step(None);
    }
    assert_eq!(machine.view.function, 0x6A, "it switches on");
    machine.run_until("the first rinse", |seen| seen.demand.pump.is_some());
    let amount = machine.demand.pump.map(|order| order.task.amount);
    assert_eq!(amount, Some(Amount::Volume(Millilitres::new(100))), "more water than usual");
}

#[test]
fn a_cleaned_brew_unit_starts_its_counters_again() {
    let mut machine = start(&Settings::default(), 0x79);
    machine.run_until("the question", |seen| seen.view.step == 3);
    machine.set_closed(false);
    machine.idle(60_000);
    assert_eq!(machine.view.function, 0x79, "the user cleans it");
    machine.set_closed(true);
    machine.idle(10_000);
    assert!(is_off(&machine.demand), "nothing moves by itself");
    machine.send(Action::Confirm, 0x79, None);
    assert_eq!(machine.view.function, 0x6A, "a rinse follows");
    let list = records(&mut machine);
    for record in [add(1_014, 1), set(7_026, 0), set(7_027, 0)] {
        assert!(list.contains(&record), "{record:?} in {list:?}");
    }
    machine.run_until("the rinse of a hot machine", |seen| seen.demand.pump.is_some() || seen.view.function == 0x67);
    assert_eq!(machine.view.function, 0x6A, "the rinse is due");
}

#[test]
fn more_coffee_follows_only_a_request() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("the end of the water", |seen| seen.view.step == 4);
    machine.send(Action::More, 0x02, None);
    let pump = machine.demand.pump.map(|order| order.task.amount);
    assert_eq!(pump, Some(Amount::Volume(Millilitres::new(185))), "more");
    assert!(machine.demand.brew.is_none(), "with the same coffee");
    machine.idle(5_000);
    machine.send(Action::Confirm, 0x02, None);
    assert!(machine.demand.pump.is_none(), "the user ends it");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
}

#[test]
fn the_grinder_works_during_the_milk() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    machine.send(Action::Start, 0x10, Some(Recipe { milk: 120, ..espresso() }));
    let dose = Grind::Dose(Milligrams::new(10_500));
    assert_eq!(machine.demand.grinder.map(|order| order.task), Some(dose), "at once");
    let first = machine.demand.grinder.map(|order| order.job);
    machine.run_until("the coffee", |seen| seen.view.state == 7);
    assert_eq!(machine.demand.grinder.map(|order| order.job), first, "the same grinding");
    machine.run_until("the pressed coffee", |seen| seen.report.thickness == Some(44));
}

#[test]
fn coffee_that_was_ground_for_nothing_is_ejected() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::HotMilk);
    machine.send(Action::Start, 0x10, Some(Recipe { milk: 120, ..espresso() }));
    machine.idle(8_000);
    machine.fit(Accessory::None);
    machine.run_until("pressed", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
    machine.run_until("ejected", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Home));
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert_eq!(machine.loaded, 0, "empty");
}

#[test]
fn a_hot_boiler_is_cooled_while_the_coffee_is_pressed() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::Spout);
    machine.is_stuck = false;
    machine.send(Action::Start, 0x02, Some(Recipe { dose: None, ..espresso() }));
    machine.report.is_ready = false;
    machine.report.heater.evaporation = Evaporation::Water;
    machine.run_until("press", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
    let pump = machine.demand.pump.map(|order| order.task.pattern);
    assert_eq!(pump, Some(Pattern::Cool), "cooled");
}

#[test]
fn a_sleeping_machine_turns_the_supply_off_and_wakes_up() {
    let mut machine = Machine::new(&Settings::default());
    machine.idle(2_000);
    machine.send(Action::Confirm, 0x69, None);
    assert_eq!((machine.view.step, machine.view.progress), (0x0A, 50), "soon");
    machine.idle(9_000);
    assert!(machine.session.supply(), "not yet");
    machine.idle(1_100);
    assert!(!machine.session.supply(), "off");
    assert_eq!((machine.view.step, machine.view.progress), (0x0A, 100), "asleep");
    machine.is_linked = false;
    machine.idle(20_000);
    machine.press_key();
    assert!(machine.session.supply(), "the control board starts");
    assert_eq!(machine.view.function, 0x69, "nothing moves without it");
    machine.is_linked = true;
    machine.idle(1_000);
    assert_eq!(machine.view.function, 0x6A, "on");
}

#[test]
fn a_moved_drawer_wakes_the_control_board() {
    let mut machine = Machine::new(&Settings::default());
    machine.idle(2_000);
    machine.send(Action::Confirm, 0x69, None);
    machine.idle(11_000);
    assert!(!machine.session.supply(), "off");
    machine.observation.inputs.container = false;
    machine.step(None);
    assert!(machine.session.supply(), "awake");
    assert!(is_off(&machine.demand), "but off");
}

#[test]
fn a_coffee_is_counted_once() {
    let mut machine = Machine::ready();
    records(&mut machine);
    machine.observation.flow.pulses = 0;
    machine.send(Action::Start, 0x02, Some(espresso()));
    while machine.view.function == 0x02 {
        machine.step(None);
        // About two pulses for a millilitre.
        let is_flowing = machine.demand.pump.is_some() && machine.now.is_multiple_of(STEP.strict_mul(5));
        machine.observation.flow.pulses = machine.observation.flow.pulses.strict_add(is_flowing.into());
    }
    let list = records(&mut machine);
    for record in [add(2_000, 1), add(2_026, 1), add(7_026, 1), set(1_001, 44)] {
        assert!(list.contains(&record), "{record:?} in {list:?}");
    }
    let water = |number| {
        list.iter().find_map(|record| {
            let Record::Add(parameter, count) = *record else { return None };
            (parameter == Parameter::new(number)).then_some(count)
        })
    };
    assert_eq!(water(1_000), water(1_003).map(|pulses| pulses.strict_mul(10)), "ten for each pulse");
}

#[test]
fn restored_settings_wait_for_the_user() {
    let mut machine = start(&Settings::default(), 0x72);
    assert_eq!(records(&mut machine), [Record::Restore], "written");
    machine.idle(1_000);
    assert_eq!((machine.view.step, machine.view.progress, machine.view.state), (3, 100, 0x32), "done");
    machine.send(Action::Confirm, 0x72, None);
    assert_eq!(machine.view.function, 0x67, "ready");
}

/// Start a descaling and run it until the pump has worked for a while at the
/// entry with the number `sub`.
fn descaling_at(sub: u8) -> Machine {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.run_until("the entry", |seen| seen.view.sub_state == sub && seen.demand.pump.is_some());
    machine.idle(1_000);
    machine
}

#[test]
fn the_brew_unit_goes_home_while_the_pump_tries_again() {
    let mut machine = descaling_at(3);
    assert!(machine.observation.inputs.pressed, "at its upper switch");
    dry(&mut machine);
    machine.step(None);
    assert_eq!((machine.view.step, is_off(&machine.demand)), (3, true), "it asks");
    machine.send(Action::Confirm, 0x6F, None);
    assert_eq!(machine.demand.brew.map(|order| order.task), Some(Stroke::Home), "home");
    assert_eq!(machine.demand.pump.map(|order| order.task.pattern), Some(Pattern::Retry), "with the pump");
    machine.run_until("the rest", |seen| seen.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Descale));
    assert!(machine.observation.inputs.home, "the rest flows with the brew unit at home");
}

#[test]
fn only_the_used_up_solution_asks_for_a_full_tank() {
    for reason in ["dry", "removed", "spent"] {
        let mut machine = descaling_at(30);
        machine.observation.inputs.is_water_low = true;
        machine.step(None);
        match reason {
            "dry" => {
                dry(&mut machine);
                machine.step(None);
            },
            "removed" => {
                machine.set_closed(false);
                machine.idle(1_000);
                machine.set_closed(true);
                machine.step(None);
            },
            _ => machine.give_up(Fault::TankEmpty),
        }
        assert_eq!((machine.view.step, machine.view.sub_state), (4, 0x1E), "{reason}: it asks for water");
        machine.send(Action::Confirm, 0x6F, None);
        assert_eq!(machine.view.step == 0x0B, reason != "spent", "{reason}: the rinse");
    }
}

#[test]
fn the_last_heat_up_of_the_descaling_needs_only_the_grounds_container() {
    let mut machine = start(&Settings::default(), 0x6F);
    while machine.view.sub_state != 0x31 {
        let is_asking = matches!(machine.view.step, 3..=6);
        machine.send(if is_asking { Action::Confirm } else { Action::Check }, 0x6F, None);
    }
    let heat = machine.demand;
    assert_eq!(heat.heat, Heat::HeatUp(Reading::at(Temperature::from_degrees(90))), "still water");
    machine.observation.inputs.tank = false;
    machine.idle(1_000);
    assert_eq!(machine.demand, heat, "it heats without the tank");
    machine.observation.inputs.container = false;
    machine.idle(1_000);
    assert!(is_off(&machine.demand), "but not without the container");
    machine.set_closed(true);
    machine.idle(100);
    assert_eq!(machine.demand, heat, "it goes on by itself");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
}

#[test]
fn an_interrupted_drying_heats_again_before_its_rest() {
    let mut machine = emptying();
    machine.run_until("the question", |seen| seen.view.step == 3);
    machine.send(Action::Confirm, 0x74, None);
    machine.run_until("the drying", |seen| seen.view.sub_state == 15);
    machine.idle(4_000);
    let drying = machine.demand;
    machine.set_closed(false);
    machine.idle(600_000);
    assert!(is_off(&machine.demand), "off");
    machine.set_boiler(Reading::at(Temperature::from_degrees(30)));
    machine.set_closed(true);
    machine.idle(1_000);
    assert!(is_off(&machine.demand), "it waits for the user");
    machine.send(Action::Confirm, 0x74, None);
    assert_eq!(machine.demand, drying, "the same heat and valves");
    machine.run_until("a hot boiler", |seen| seen.report.is_ready);
    machine.idle(5_900);
    assert_eq!(machine.view.sub_state, 15, "the rest of 10 s with a hot boiler");
    machine.idle(200);
    assert_ne!(machine.view.sub_state, 15, "it is over");
}

#[test]
fn a_program_takes_what_a_telegram_writes() {
    let known = Settings { grounds: 563, ..Settings::default() };
    let mut machine = Machine::new(&known);
    machine.idle(1_000);
    machine.press_key();
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(machine.view.alarms.contains(Alarm::GroundsFull), "full");
    // A counter that lags changes nothing.
    let lagging = Settings { auto_off: 29, grounds: 10, ..known };
    machine.session.configure(&lagging);
    machine.step(None);
    assert!(machine.view.alarms.contains(Alarm::GroundsFull), "still full");
    machine.session.correct(&known, &Settings { grounds: 0, ..known });
    machine.step(None);
    assert!(!machine.view.alarms.contains(Alarm::GroundsFull), "empty");
    records(&mut machine);
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(records(&mut machine).contains(&set(1_001, 44)), "the next coffee counts from there");
    for is_descaling in [true, false] {
        machine.session.configure(&Settings { is_descaling, ..known });
        machine.press_key();
        machine.run_until("standby", |seen| seen.view.function == 0x69);
        machine.idle(1_000);
        machine.press_key();
        assert_eq!(machine.view.function, if is_descaling { 0x6F } else { 0x6A }, "unfinished: {is_descaling}");
        machine.idle(1_000);
    }
}

#[test]
fn the_end_of_the_emptying_is_confirmed_without_the_tank() {
    let mut machine = emptying();
    while machine.view.step != 4 {
        let action = if machine.view.step == 3 { Action::Confirm } else { Action::Check };
        machine.send(action, 0x74, None);
    }
    machine.set_closed(false);
    machine.idle(1_000);
    machine.send(Action::Confirm, 0x74, None);
    assert_eq!(machine.view.function, 0x69, "standby");
}

#[test]
fn the_last_water_of_the_filling_ends_without_the_spout() {
    let mut machine = Machine::new(&Settings { is_new: true, ..Settings::default() });
    machine.fit(Accessory::Spout);
    machine.idle(1_000);
    machine.send(Action::Confirm, 0x6C, None);
    let last = Amount::Volume(Millilitres::new(20));
    machine.run_until("the last water", |seen| seen.demand.pump.is_some_and(|order| order.task.amount == last));
    machine.fit(Accessory::None);
    machine.step(None);
    assert!(is_off(&machine.demand), "nothing flows without the spout");
    machine.idle(5_500);
    assert_eq!((machine.view.function, machine.view.step), (0x6C, 0x0E), "it ends with its time");
    machine.run_until("the machine is on", |seen| seen.view.function == 0x6A);
}

#[test]
fn a_cold_boiler_does_not_count_as_dried() {
    let mut machine = emptying();
    machine.run_until("the question", |seen| seen.view.step == 3);
    machine.send(Action::Confirm, 0x74, None);
    machine.run_until("the heat", |seen| seen.view.sub_state == 13);
    machine.is_stuck = true;
    machine.set_boiler(Reading::new(400));
    machine.idle(120_000);
    assert_eq!(machine.view.sub_state, 13, "it waits for the boiler");
}

#[test]
fn the_solution_waits_for_a_verified_marker() {
    let mut machine = start(&Settings::default(), 0x6F);
    let known = machine.session.settings();
    assert!(known.is_descaling);
    for storage in [Storage::Pending, Storage::Failed, Storage::ReadOnly] {
        machine.session.configure(&Settings { storage, ..known });
        machine.idle(4_000);
        assert!(is_off(&machine.demand));
        assert!(!machine.view.defers_storage);
    }
    machine.session.configure(&Settings { is_descaling: false, ..known });
    machine.idle(4_000);
    assert!(is_off(&machine.demand));
    machine.session.configure(&known);
    machine.run_until("verified", |seen| seen.demand.pump.is_some());
}

#[test]
fn an_unwritten_marker_cannot_be_skipped_by_restarting() {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.session.configure(&Settings { storage: Storage::Failed, ..machine.session.settings() });
    machine.send(Action::Start, 0x6F, None);
    machine.send(Action::Confirm, 0x6F, None);
    machine.idle(5_000);
    assert!(is_off(&machine.demand));
    assert_eq!((machine.view.step, machine.view.sub_state), (4, 0x1E), "only fresh water may flow");
    let mut count = 0_u32;
    while machine.view.function == 0x6F {
        let is_asking = matches!(machine.view.step, 3..=6);
        machine.send(if is_asking { Action::Confirm } else { Action::Check }, 0x6F, None);
        count = count.strict_add(1);
        let is_solution = machine.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Trickle);
        assert!(!is_solution && count < 1_000_000, "no solution, and an end");
    }
    machine.idle(1_000);
    machine.press_key();
    machine.run_until("ready", |seen| seen.view.function == 0x67);
}

#[test]
fn a_marker_on_its_way_is_awaited() {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.session.configure(&Settings { storage: Storage::Pending, ..machine.session.settings() });
    machine.send(Action::Start, 0x6F, None);
    machine.send(Action::Confirm, 0x6F, None);
    machine.idle(1_000);
    assert_eq!(machine.view.step, 3, "the solution is not lost");
}

#[test]
fn a_write_timeout_returns_to_standby_without_pumping() {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.session.configure(&Settings { storage: Storage::Pending, ..machine.session.settings() });
    for _ in 0_u32..61_000_u32.strict_div(STEP) {
        machine.step(None);
        assert!(is_off(&machine.demand));
    }
    assert_eq!(machine.view.function, 0x69);
}

#[test]
fn a_finished_reset_waits_for_the_user_in_spite_of_later_changes() {
    let mut machine = start(&Settings::default(), 0x72);
    machine.idle(1_000);
    let stored = machine.session.settings();
    for storage in [Storage::Pending, Storage::Stored, Storage::Pending] {
        machine.session.configure(&Settings { storage, ..stored });
        machine.idle(50_000);
        assert_eq!((machine.view.function, machine.view.step, machine.view.progress), (0x72, 3, 100), "{storage:?}");
        assert_eq!(machine.view.question, Some(Question::Confirm), "it asks");
    }
    machine.send(Action::Confirm, 0x72, None);
    assert_eq!(machine.view.function, 0x67, "ready");
}

#[test]
fn a_reset_never_confirms_an_unwritten_change() {
    for storage in [Storage::Pending, Storage::ReadOnly, Storage::Failed] {
        let mut machine = start(&Settings::default(), 0x72);
        machine.session.configure(&Settings { storage, ..machine.session.settings() });
        machine.idle(2_000);
        machine.send(Action::Confirm, 0x72, None);
        assert_eq!((machine.view.function, machine.view.progress), (0x72, 0));
        machine.send(Action::Stop, 0x72, None);
        assert_eq!(machine.view.function, 0x67);
    }
}

#[test]
fn diagnostics_stay_in_standby_even_before_the_first_filling() {
    for is_new in [false, true] {
        let settings = Settings { is_new, ..Settings::default() };
        let mut machine = Machine::new(&settings);
        machine.is_watching = true;
        machine.idle(1_000);
        machine.send(Action::Start, 0x6A, None);
        machine.press_key();
        machine.idle(1_000);
        assert_eq!(machine.view.function, 0x69);
        assert!(is_off(&machine.demand));
        machine.send(Action::Confirm, 0x69, None);
        assert!(machine.session.supply(), "the control board goes to sleep first");
        machine.idle(10_000);
        assert!(!machine.session.supply(), "deep standby");
        machine.set_closed(false);
        machine.idle(100);
        assert!(machine.session.supply(), "the user opens the machine");
        machine.set_closed(true);
        machine.idle(100);
        assert_eq!((machine.view.function, machine.view.step), (0x69, 3), "awake again");
    }
}

#[test]
fn the_emptying_needs_an_empty_tank() {
    let mut machine = start(&Settings::default(), 0x74);
    machine.run_until("the question", |seen| seen.view.step == 3);
    machine.send(Action::Confirm, 0x74, None);
    machine.idle(1_000);
    assert_eq!((machine.view.step, is_off(&machine.demand)), (3, true), "the pump would only move water");
    machine.observation.inputs.is_water_low = true;
    machine.send(Action::Confirm, 0x74, None);
    machine.run_until("the pump", |seen| seen.demand.pump.is_some());
    machine.set_closed(false);
    machine.idle(1_000);
    machine.set_closed(true);
    machine.observation.inputs.is_water_low = false;
    machine.send(Action::Confirm, 0x74, None);
    assert!(is_off(&machine.demand), "the same after a pause with a full tank");
}

#[test]
fn an_emptying_that_is_broken_off_needs_a_filling() {
    for sub in [7, 10, 13, 15] {
        let mut machine = emptying();
        machine.run_until("the question", |seen| seen.view.step == 3);
        machine.send(Action::Confirm, 0x74, None);
        machine.run_until("the step", |seen| seen.view.sub_state == sub && !is_off(&seen.demand));
        assert!(records(&mut machine).contains(&Record::SetBits(Parameter::new(3), 1)), "{sub}: marked before");
        machine.press_key();
        machine.run_until("standby", |seen| {
            assert!(seen.demand.pump.is_none() && seen.demand.heat == Heat::Off, "{sub}: nothing to rinse with");
            seen.view.function == 0x69
        });
        machine.idle(1_000);
        machine.press_key();
        assert_eq!((machine.view.function, machine.demand.heat), (0x6C, Heat::Off), "{sub}: no heat without water");
    }
}

#[test]
fn a_failed_eeprom_does_not_stop_the_emptying() {
    let mut machine = emptying();
    machine.run_until("the question", |seen| seen.view.step == 3);
    let known = machine.session.settings();
    machine.session.configure(&Settings { storage: Storage::Failed, ..known });
    machine.send(Action::Confirm, 0x74, None);
    machine.idle(59_000);
    assert!(machine.demand.pump.is_none(), "it waits for the marker");
    machine.idle(2_000);
    assert!(machine.demand.pump.is_some(), "frost is worse");
}

#[test]
fn a_descaling_without_solution_goes_on_with_the_rinse() {
    for is_closed in [true, false] {
        let mut machine = Machine::new(&Settings { is_descaling: true, ..Settings::default() });
        machine.fit(Accessory::Spout);
        machine.observation.inputs.is_water_low = true;
        machine.set_closed(is_closed);
        machine.idle(1_000);
        machine.press_key();
        machine.idle(1_000);
        machine.set_closed(true);
        machine.idle(100);
        let state = (machine.view.function, machine.view.step, machine.view.sub_state);
        assert_eq!(state, (0x6F, 4, 0x1E), "the question for fresh water, closed: {is_closed}");
        machine.send(Action::Confirm, 0x6F, None);
        assert_eq!(machine.view.step, 4, "the tank is empty");
        machine.observation.inputs.is_water_low = false;
        machine.send(Action::Confirm, 0x6F, None);
        machine.run_until("water", |seen| seen.demand.pump.is_some());
        let pump = machine.demand.pump.map(|order| (order.task.pattern, order.task.amount));
        assert_eq!(pump, Some((Pattern::Full, Amount::Volume(Millilitres::new(50)))), "fresh water is no solution");
    }
}

#[test]
fn an_interrupted_rinse_does_not_need_the_solution_again() {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.run_until("fresh water", |seen| seen.view.step == 4);
    machine.send(Action::Confirm, 0x6F, None);
    machine.run_until("the rinse", |seen| seen.view.sub_state == 40);
    machine.press_key();
    machine.run_until("standby", |seen| seen.view.function == 0x69);
    machine.idle(1_000);
    machine.press_key();
    assert_eq!((machine.view.function, machine.view.step), (0x6F, 4), "the question for fresh water");
    machine.send(Action::Confirm, 0x6F, None);
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    assert_eq!(machine.demand.pump.map(|order| order.task.pattern), Some(Pattern::Full), "the whole rinse");
}

#[test]
fn a_descaling_with_little_solution_keeps_the_reminder() {
    for (sub, is_enough) in [(3, false), (24, true)] {
        let mut machine = start(&Settings { scale: 900_000, ..Settings::default() }, 0x6F);
        machine.run_until("the entry", |seen| seen.view.sub_state == sub && seen.demand.pump.is_some());
        machine.give_up(Fault::TankEmpty);
        while machine.view.function == 0x6F {
            let is_asking = matches!(machine.view.step, 3..=6);
            machine.send(if is_asking { Action::Confirm } else { Action::Check }, 0x6F, None);
        }
        assert_eq!(machine.view.alarms.contains(Alarm::Descale), !is_enough, "{sub}: the reminder");
        let list = records(&mut machine);
        assert!(list.contains(&set(7_005, 0)), "{sub}: the circuit is rinsed");
        assert_eq!(list.contains(&add(1_002, 1)), is_enough, "{sub}: counted");
    }
}

#[test]
fn solution_in_the_circuit_is_rinsed_out_with_a_failed_eeprom() {
    let settings = Settings { is_descaling: true, storage: Storage::Failed, ..Settings::default() };
    let mut machine = Machine::new(&settings);
    machine.fit(Accessory::Spout);
    machine.idle(1_000);
    machine.press_key();
    machine.idle(100);
    assert_eq!((machine.view.function, machine.view.step), (0x6F, 3), "it asks");
    machine.send(Action::Confirm, 0x6F, None);
    machine.run_until("the solution flows out", |seen| seen.demand.pump.is_some());
}

#[test]
fn a_cleaned_brew_unit_is_measured_again() {
    for is_out in [false, true] {
        let mut machine = start(&Settings::default(), 0x79);
        machine.run_until("the question", |seen| seen.view.step == 3);
        machine.set_closed(!is_out);
        machine.idle(1_000);
        machine.set_closed(true);
        machine.send(Action::Confirm, 0x79, None);
        let is_forgotten = records(&mut machine).contains(&Record::Strokes(None));
        assert_eq!(is_forgotten, is_out, "it may be another one");
    }
}

#[test]
fn a_descaling_that_ends_early_does_not_count_after_standby() {
    let mut machine = start(&Settings { scale: 900_000, ..Settings::default() }, 0x6F);
    machine.run_until("the first solution", |seen| seen.demand.pump.is_some());
    machine.idle(500);
    machine.press_key();
    machine.run_until("standby", |seen| seen.view.function == 0x69);
    machine.observation.inputs.is_water_low = true;
    machine.idle(1_000);
    machine.press_key();
    machine.idle(100);
    assert_eq!((machine.view.function, machine.view.step), (0x6F, 4), "the question for fresh water");
    machine.observation.inputs.is_water_low = false;
    while machine.view.function == 0x6F {
        let is_asking = matches!(machine.view.step, 3..=6);
        machine.send(if is_asking { Action::Confirm } else { Action::Check }, 0x6F, None);
    }
    assert!(machine.view.alarms.contains(Alarm::Descale), "the reminder stays");
}

#[test]
fn a_blown_out_machine_never_gets_ready() {
    let mut machine = emptying();
    machine.run_until("the question", |seen| seen.view.step == 3);
    machine.send(Action::Confirm, 0x74, None);
    machine.run_until("the heat", |seen| seen.view.sub_state == 13);
    machine.leftover = 95;
    machine.send(Action::Start, 0x74, None);
    machine.run_until("the end", |seen| seen.view.function != 0x74);
    assert_eq!((machine.view.function, machine.demand.heat), (0x69, Heat::Off), "standby");
}

#[test]
fn a_continued_descaling_counts_only_its_solution() {
    for (is_empty, is_enough) in [(true, false), (false, true)] {
        let mut machine = start(&Settings { scale: 900_000, ..Settings::default() }, 0x6F);
        machine.run_until("the first solution", |seen| seen.demand.pump.is_some());
        machine.idle(500);
        machine.press_key();
        machine.run_until("standby", |seen| seen.view.function == 0x69);
        machine.idle(1_000);
        machine.press_key();
        machine.send(Action::Confirm, 0x6F, None);
        machine.run_until("the rest", |seen| seen.demand.pump.is_some());
        if !is_empty {
            machine.run_until("enough", |seen| seen.report.dispensed >= Millilitres::new(456));
        }
        machine.give_up(Fault::TankEmpty);
        while machine.view.function == 0x6F {
            let is_asking = matches!(machine.view.step, 3..=6);
            machine.send(if is_asking { Action::Confirm } else { Action::Check }, 0x6F, None);
        }
        assert_eq!(machine.view.alarms.contains(Alarm::Descale), !is_enough, "empty: {is_empty}");
    }
}

#[test]
fn a_short_pause_does_not_skip_the_heat_up() {
    let mut machine = start(&Settings::default(), 0x6F);
    machine.run_until("fresh water", |seen| seen.view.step == 4);
    machine.set_boiler(Reading::at(Temperature::from_degrees(25)));
    machine.send(Action::Confirm, 0x6F, None);
    let heat = Heat::HeatUp(Reading::at(Temperature::from_degrees(80)));
    assert_eq!(machine.demand.heat, heat, "it heats up");
    machine.set_closed(false);
    machine.idle(1_000);
    machine.set_closed(true);
    machine.send(Action::Confirm, 0x6F, None);
    assert_eq!(machine.demand.heat, heat, "still");
}
