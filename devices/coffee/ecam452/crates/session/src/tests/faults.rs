//! Faults, their alarms and the ways out.

use super::{BREW_PATH, Machine, OUTLET_PATH, STEP, espresso, is_off, is_still};
use crate::ledger::parameter;
use ecam_model::{
    command::{Action, Command, Recipe},
    demand::{Amount, Heat, Pattern, Stroke},
    fault::Fault,
    observation::Accessory,
    record::{Parameter, Record},
    report::{Evaporation, Progress},
    settings::Settings,
    thermistor::Reading,
    units::{Milligrams, Millilitres, Temperature},
    view::Alarm,
};

#[test]
fn missing_beans_ask_for_beans() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
    machine.loaded = 5;
    machine.run_until("waiting", |seen| seen.view.step == 6);
    assert!(machine.view.alarms.contains(Alarm::Waiting), "beans");
    machine.send(Action::Confirm, 0x02, None);
    assert!(!machine.view.alarms.contains(Alarm::Waiting), "beans are there");
    machine.run_until("coffee", |seen| seen.view.coffee >= Millilitres::new(40));
}

#[test]
fn too_much_coffee_is_not_brewed() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
    machine.loaded = 95;
    while machine.view.function == 0x02 {
        machine.step(None);
        assert!(machine.demand.pump.is_none(), "no water");
    }
    assert!(machine.view.alarms.contains(Alarm::TooMuchCoffee), "the user sees it");
    machine.idle(15_000);
    assert!(!machine.view.alarms.contains(Alarm::TooMuchCoffee), "for 15 s");
}

#[test]
fn an_alarm_about_the_coffee_lasts_15_s_after_the_beverage() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
    machine.loaded = 95;
    machine.run_until("the alarm", |seen| seen.view.alarms.contains(Alarm::TooMuchCoffee));
    machine.set_closed(false);
    machine.idle(20_000);
    machine.set_closed(true);
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    let mut next = machine.clone();
    machine.idle(14_900);
    assert!(machine.view.alarms.contains(Alarm::TooMuchCoffee), "for 15 s");
    machine.idle(200);
    assert!(!machine.view.alarms.contains(Alarm::TooMuchCoffee), "not longer");
    next.send(Action::Start, 0x02, Some(espresso()));
    assert!(!next.view.alarms.contains(Alarm::TooMuchCoffee), "the next beverage ends it");
    while next.view.function == 0x02 {
        next.step(None);
        // About two pulses for a millilitre.
        let is_flowing = next.demand.pump.is_some() && next.now.is_multiple_of(STEP.strict_mul(5));
        next.observation.flow.pulses = next.observation.flow.pulses.strict_add(is_flowing.into());
    }
    assert!(next.records.contains(&Record::Add(Parameter::new(2_000), 1)), "and is counted");
}

#[test]
fn coffee_that_is_too_fine_stops_the_pump() {
    let mut machine = Machine::ready();
    let dose = Some(Milligrams::new(13_000));
    machine.send(Action::Start, 0x02, Some(Recipe { coffee: Millilitres::new(200), dose, ..espresso() }));
    machine.run_until("coffee", |seen| seen.view.coffee >= Millilitres::new(30));
    machine.is_clogged = true;
    machine.idle(4_000);
    assert!(machine.demand.pump.is_none(), "stopped");
    assert!(machine.view.alarms.contains(Alarm::TooFine), "too fine");
}

#[test]
fn a_pot_that_is_too_fine_is_found_beyond_the_pause_of_its_pattern() {
    for (time, is_found) in [(4_000, false), (10_000, true)] {
        let mut machine = Machine::ready();
        let dose = Some(Milligrams::new(14_000));
        machine.send(Action::Start, 0x06, Some(Recipe { coffee: Millilitres::new(200), dose, ..espresso() }));
        machine.run_until("coffee", |seen| seen.view.coffee >= Millilitres::new(30));
        machine.is_clogged = true;
        machine.idle(time);
        machine.is_clogged = false;
        machine.idle(100);
        assert_eq!(machine.demand.pump.is_none(), is_found, "after {time} ms");
        assert_eq!(machine.view.alarms.contains(Alarm::TooFine), is_found, "after {time} ms");
    }
}

#[test]
fn no_water_waits_for_the_user_and_the_spout() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    machine.give_up(Fault::NoFlow);
    machine.run_until("the question", |seen| seen.view.function != 0x02);
    assert_eq!((machine.view.function, machine.view.step), (0x75, 3), "it asks");
    assert!(machine.view.alarms.contains(Alarm::WaterCircuit), "no water");
    machine.send(Action::Confirm, 0x75, None);
    assert!(is_off(&machine.demand), "no spout");
    assert_eq!(machine.view.function, 0x75, "it still asks");
    machine.fit(Accessory::Spout);
    machine.send(Action::Confirm, 0x75, None);
    machine.idle(STEP);
    assert_eq!(machine.demand.valves, OUTLET_PATH, "water from the spout");
    assert!(machine.demand.pump.is_some(), "the pump tries again");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(!machine.view.alarms.contains(Alarm::WaterCircuit), "solved");
}

#[test]
fn pressure_too_early_is_tried_three_times() {
    for is_solved in [false, true] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, 0x02, Some(espresso()));
        machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
        machine.give_up(Fault::BrewBlocked);
        assert_eq!((machine.view.function, machine.view.step), (0x70, 2), "it shows the fault");
        assert!(machine.view.alarms.contains(Alarm::BrewUnit), "the brew unit");
        let mut presses = 0_u8;
        while machine.view.function == 0x70 {
            assert!(machine.demand.pump.is_none() && machine.demand.heat == Heat::Off, "only movements");
            if machine.demand.brew.is_some_and(|order| order.task == Stroke::Press) {
                presses = presses.strict_add(1);
                if is_solved && presses == 2 {
                    machine.run_until("up", |seen| seen.demand.brew.is_none_or(|order| order.task != Stroke::Press));
                } else {
                    machine.give_up(Fault::BrewBlocked);
                }
            } else {
                machine.step(None);
            }
        }
        assert_eq!((presses, machine.view.function), (if is_solved { 2 } else { 3 }, 0x67), "then ready");
        assert_eq!(machine.view.alarms.contains(Alarm::BrewUnit), !is_solved, "the fault stays or goes");
        assert!(machine.view.alarms.contains(Alarm::GroundsFull), "the user has to look");
        assert!(machine.records.contains(&Record::Set(Parameter::new(1_001), 563)), "a full container");
    }
}

#[test]
fn a_brew_unit_that_cannot_go_home_is_left_alone() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x79, None);
    machine.run_until("the question", |seen| seen.view.step == 3);
    machine.is_linked = false;
    machine.idle(3_000);
    assert!(machine.demand.brew.is_some_and(|order| order.task == Stroke::Home), "it goes home");
    machine.is_linked = true;
    machine.give_up(Fault::BrewStall);
    machine.idle(60_000);
    assert_eq!((machine.view.function, is_off(&machine.demand)), (0x67, true), "no further attempt, no heat");
    assert!(machine.view.alarms.contains(Alarm::BrewUnit), "the user sees it");
    machine.send(Action::Confirm, 0, None);
    machine.idle(1_000);
    assert!(!is_off(&machine.demand), "the user has seen it");
}

#[test]
fn a_missing_brew_unit_is_parked_and_fitted_by_the_user() {
    for fault in [Fault::BrewMissing, Fault::BrewStall, Fault::BrewSwitches, Fault::BrewTimeout, Fault::BrewTries] {
        for can_park in [true, false] {
            let mut machine = Machine::ready();
            machine.send(Action::Start, 0x02, Some(espresso()));
            machine.idle(100);
            machine.give_up(fault);
            assert_eq!((machine.view.function, machine.view.step), (0x73, 2), "the brew unit is missing");
            assert!(machine.view.alarms.contains(Alarm::BrewUnitMissing), "the user sees it");
            assert!(machine.demand.brew.is_some_and(|order| order.task == Stroke::Park), "at once");
            if !can_park {
                machine.give_up(fault);
            }
            machine.run_until("waiting", |seen| seen.view.step == 1);
            machine.send(Action::Confirm, 0x73, None);
            machine.idle(60_000);
            assert_eq!((machine.view.function, machine.view.step), (0x73, 1), "the tank has to be taken out");
            machine.observation.inputs.tank = false;
            machine.idle(5_000);
            assert_eq!((machine.view.function, machine.view.step), (0x73, 1), "the user fits it");
            machine.observation.inputs.tank = true;
            machine.idle(1_000);
            assert_eq!(machine.view.function, 0x69, "standby");
            assert!(!machine.view.alarms.contains(Alarm::BrewUnitMissing), "fitted");
            assert!(is_off(&machine.demand), "nothing moves by itself");
            let is_forgotten = machine.records.contains(&Record::Strokes(None));
            assert_eq!(is_forgotten, fault == Fault::BrewMissing, "{fault:?}: it may be another unit");
            machine.press_key();
            machine.run_until("the measurement", |seen| {
                assert_ne!(seen.view.function, 0x67, "{fault:?}: not without a brew unit");
                seen.demand.brew.is_some_and(|order| order.task == Stroke::Measure)
            });
        }
    }
}

#[test]
fn a_fault_in_the_descaling_never_leads_to_a_beverage() {
    let mut machine = Machine::ready();
    machine.fit(Accessory::Spout);
    machine.send(Action::Start, 0x6F, None);
    machine.run_until("the solution", |seen| seen.demand.pump.is_some());
    machine.fail(Fault::LoadTime);
    machine.idle(1_000);
    assert_eq!(machine.view.function, 0x69, "standby");
    assert!(machine.view.alarms.contains(Alarm::Service), "the user sees the reason");
    machine.report.fault = None;
    for _ in 0_u8..2 {
        machine.send(Action::Start, 0x02, Some(espresso()));
        machine.idle(1_000);
        assert!(is_off(&machine.demand) && machine.view.function == 0x69, "no coffee from the solution");
    }
    machine.press_key();
    assert_eq!((machine.view.function, machine.view.step), (0x6F, 3), "the descaling goes on");
}

#[test]
fn coffee_that_closes_in_the_first_water_is_too_fine() {
    for (volume, is_fine) in [(20, true), (2, false)] {
        let mut machine = Machine::ready();
        machine.report.heater.evaporation = Evaporation::Steam;
        machine.send(Action::Start, 0x02, Some(espresso()));
        machine.run_until("the first water", |seen| {
            let is_first = seen.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Full);
            is_first && seen.report.dispensed >= Millilitres::new(volume)
        });
        machine.give_up(Fault::NoFlow);
        assert_eq!(machine.view.alarms.contains(Alarm::TooFine), is_fine, "{volume} ml");
        machine.run_until("the end", |seen| matches!(seen.view.function, 0x67 | 0x75));
        assert_eq!(machine.view.function, if is_fine { 0x67 } else { 0x75 }, "{volume} ml");
    }
}

#[test]
fn a_program_begins_anew_with_the_fitted_brew_unit() {
    for (code, first) in [(0x6D, Stroke::Home), (0x79, Stroke::Home), (0x6B, Stroke::Home)] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, code, None);
        machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Measure));
        machine.give_up(Fault::BrewMissing);
        machine.run_until("waiting", |seen| (seen.view.function, seen.view.step) == (0x73, 1));
        machine.set_closed(false);
        machine.idle(1_000);
        machine.set_closed(true);
        machine.idle(20);
        assert_eq!(machine.view.function, code, "again");
        assert_eq!(machine.demand.brew.map(|order| order.task), Some(first), "from its start");
    }
}

#[test]
fn a_silent_control_board_does_not_begin_a_program_anew() {
    for code in [0x6D, 0x6B] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, code, None);
        machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Measure));
        machine.give_up(Fault::BrewMissing);
        machine.run_until("waiting", |seen| (seen.view.function, seen.view.step) == (0x73, 1));
        machine.is_linked = false;
        for _ in 0_u32..1_500 {
            machine.step(None);
            assert!(is_off(&machine.demand), "{code:#X}: nobody has fitted the brew unit");
        }
        assert_eq!(machine.view.function, 0x69, "{code:#X}: standby");
    }
}

#[test]
fn a_repair_does_not_forget_that_the_machine_turns_off() {
    for fault in [Fault::BrewBlocked, Fault::NoFlow] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, 0x02, Some(espresso()));
        machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
        machine.press_key();
        assert_eq!(machine.view.function, 0x6B, "it turns off");
        if fault == Fault::NoFlow {
            machine.run_until("water", |seen| seen.demand.pump.is_some());
        } else {
            machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
        }
        machine.give_up(fault);
        machine.run_until("standby", |seen| {
            assert_ne!(seen.view.function, 0x67, "{fault:?}: it does not stay on");
            seen.view.function == 0x69
        });
    }
}

#[test]
fn a_silent_control_board_does_not_keep_the_machine_on() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    machine.set_closed(false);
    machine.idle(100);
    machine.press_key();
    machine.is_linked = false;
    machine.idle(3_000);
    machine.is_linked = true;
    machine.idle(100);
    assert_eq!((machine.view.function, is_off(&machine.demand)), (0x69, true), "standby");
    machine.set_closed(true);
    machine.send(Action::Confirm, 0x69, None);
    machine.idle(200);
    assert_eq!(machine.view.function, 0x6B, "the rinse follows");
}

#[test]
fn a_fault_of_the_guard_does_not_keep_the_machine_on() {
    for fault in [Fault::LoadTime, Fault::NoRise] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, 0x02, Some(espresso()));
        machine.run_until("water", |seen| seen.demand.pump.is_some());
        machine.press_key();
        machine.fail(fault);
        machine.idle(100);
        assert_eq!((machine.view.function, is_off(&machine.demand)), (0x69, true), "{fault:?}: standby");
    }
}

/// Get a machine whose coffee of 200 ml waits for water after 50 ml.
fn thirsty() -> Machine {
    let mut machine = Machine::ready();
    machine.observation.inputs.is_low_sure = true;
    machine.send(Action::Start, 0x02, Some(Recipe { coffee: Millilitres::new(200), ..espresso() }));
    machine.run_until("a part of the coffee", |seen| seen.view.coffee >= Millilitres::new(50));
    machine.observation.inputs.is_water_low = true;
    machine.give_up(Fault::TankEmpty);
    machine
}

#[test]
fn a_coffee_waits_for_water_and_goes_on_with_the_rest() {
    let mut machine = thirsty();
    machine.idle(20_000);
    machine.send(Action::Confirm, 0x02, None);
    machine.idle(1_000);
    assert!(machine.view.function == 0x02 && is_still(&machine.demand), "it waits: {:?}", machine.demand);
    assert!(machine.view.alarms.contains(Alarm::WaterLow), "the user sees why");
    machine.set_closed(false);
    machine.observation.inputs.is_low_sure = false;
    machine.idle(1_000);
    machine.set_closed(true);
    machine.observation.inputs.is_water_low = false;
    machine.idle(1_000);
    assert!(is_still(&machine.demand), "the level is not sure yet");
    machine.observation.inputs.is_low_sure = true;
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    assert_eq!(machine.demand.pump.map(|order| order.task.amount), Some(Amount::Resume), "the rest");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(machine.view.coffee >= Millilitres::new(199), "the whole coffee: {:?}", machine.view.coffee);
    assert_eq!(machine.loaded, 0, "ejected");
}

#[test]
fn two_cups_are_complete_although_the_tank_was_empty_before_the_first() {
    let mut machine = Machine::ready();
    machine.observation.inputs.is_low_sure = true;
    machine.send(Action::Start, 0x02, Some(Recipe { cups: 2, ..espresso() }));
    machine.run_until("the first water", |seen| seen.demand.pump.is_some());
    machine.observation.inputs.is_water_low = true;
    machine.give_up(Fault::TankEmpty);
    machine.idle(5_000);
    assert!(machine.view.function == 0x02 && is_still(&machine.demand), "it waits: {:?}", machine.demand);
    machine.observation.inputs.is_water_low = false;
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    assert_eq!(machine.demand.pump.map(|order| order.task.amount), Some(Amount::Resume), "the rest");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(machine.view.coffee >= Millilitres::new(79), "both cups: {:?}", machine.view.coffee);
}

#[test]
fn the_water_of_a_long_coffee_waits_for_the_refill() {
    for coffee_first in [false, true] {
        let mut machine = Machine::ready();
        machine.observation.inputs.is_low_sure = true;
        let recipe = Recipe { coffee_first, water: Millilitres::new(120), ..espresso() };
        machine.send(Action::Start, 0x29, Some(recipe));
        machine.run_until("the water", |seen| {
            seen.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Rinse)
                && seen.view.water >= Millilitres::new(30)
        });
        machine.observation.inputs.is_water_low = true;
        machine.give_up(Fault::TankEmpty);
        machine.idle(5_000);
        assert!(machine.view.function == 0x29 && is_still(&machine.demand), "it waits: {:?}", machine.demand);
        machine.observation.inputs.is_water_low = false;
        machine.run_until("water", |seen| seen.demand.pump.is_some());
        machine.run_until("ready", |seen| seen.view.function == 0x67);
        assert!(machine.view.water >= Millilitres::new(119), "all of it: {:?}", machine.view.water);
        assert!(machine.view.coffee >= Millilitres::new(39), "with the coffee: {:?}", machine.view.coffee);
    }
}

#[test]
fn a_tank_that_is_empty_after_the_milk_does_not_waste_the_coffee() {
    let mut machine = Machine::ready();
    machine.observation.inputs.is_low_sure = true;
    machine.fit(Accessory::HotMilk);
    machine.send(Action::Start, 0x10, Some(Recipe { milk: 200, ..espresso() }));
    machine.run_until("the milk", |seen| seen.view.milk >= 100);
    machine.observation.inputs.is_water_low = true;
    machine.give_up(Fault::TankEmpty);
    machine
        .run_until("the first water", |seen| seen.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Full));
    machine.give_up(Fault::TankEmpty);
    machine.idle(5_000);
    assert!(machine.view.function == 0x10 && is_still(&machine.demand), "it waits: {:?}", machine.demand);
    machine.observation.inputs.is_water_low = false;
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(machine.view.coffee >= Millilitres::new(39), "the coffee follows: {:?}", machine.view.coffee);
}

#[test]
fn a_cleaning_without_water_is_not_done() {
    for has_water in [true, false] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::HotMilk);
        machine.send(Action::Start, 0x0F, Some(Recipe { milk: 100, ..Recipe::default() }));
        machine.run_until("ready", |seen| seen.view.function == 0x67);
        assert!(machine.view.alarms.contains(Alarm::MilkDirty), "milk has flowed");
        machine.idle(1_000);
        machine.fit(Accessory::HotMilkCleaning);
        machine
            .run_until("the wash", |seen| seen.demand.pump.is_some_and(|order| order.task.pattern == Pattern::Clean));
        if !has_water {
            machine.give_up(Fault::TankEmpty);
        }
        machine.run_until("ready", |seen| seen.view.function == 0x67);
        assert_eq!(machine.view.alarms.contains(Alarm::MilkDirty), !has_water, "enough water: {has_water}");
    }
}

#[test]
fn a_question_about_the_cup_does_not_keep_the_boiler_hot() {
    for is_confirmed in [false, true] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, 0x02, Some(Recipe { pre_rinse: true, ..espresso() }));
        // Cold water has cooled the brew unit, so that it asks.
        if machine.view.step != 5 {
            machine.run_until("ready", |seen| seen.view.function == 0x67);
            machine.send(Action::Start, 0x33, Some(Recipe { coffee: Millilitres::new(100), ..espresso() }));
            machine.run_until("ready", |seen| seen.view.function == 0x67);
            machine.send(Action::Start, 0x02, Some(Recipe { pre_rinse: true, ..espresso() }));
        }
        assert_eq!(machine.view.step, 5, "it asks for a cup");
        if is_confirmed {
            machine.send(Action::Confirm, 0x02, None);
            machine.run_until("the second question", |seen| seen.view.step == 7);
        }
        machine.idle(830_000);
        assert_eq!(machine.view.function, 0x02, "it still waits");
        machine.idle(60_000);
        assert_eq!((machine.view.function, is_off(&machine.demand)), (0x69, true), "it turns itself off");
    }
}

#[test]
fn a_coffee_does_not_wait_for_its_last_drops() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("nearly all", |seen| seen.view.coffee >= Millilitres::new(35));
    machine.observation.inputs.is_water_low = true;
    machine.give_up(Fault::TankEmpty);
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert_eq!(machine.loaded, 0, "ejected");
}

#[test]
fn a_silent_control_board_ends_a_coffee_that_waits_for_water() {
    let mut machine = thirsty();
    machine.is_linked = false;
    machine.idle(9_000);
    assert_eq!(machine.loaded, 0, "ejected");
    assert!(machine.records.contains(&Record::Set(Parameter::new(1_001), 44)), "and counted: {:?}", machine.records);
}

#[test]
fn a_blocked_brew_unit_is_parked_when_the_machine_turns_off() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
    machine.press_key();
    let mut last = None;
    while machine.view.function != 0x69 {
        if machine.demand.brew.is_some_and(|order| order.task == Stroke::Press) {
            machine.give_up(Fault::BrewBlocked);
        } else {
            machine.step(None);
        }
        last = machine.demand.brew.map(|order| order.task).or(last);
    }
    assert_eq!(last, Some(Stroke::Park), "where the user can take it out");
}

#[test]
fn a_coffee_without_water_can_be_ended() {
    let start = thirsty();
    let mut stopped = start.clone();
    stopped.send(Action::Stop, 0x02, None);
    stopped.run_until("ready", |seen| seen.view.function == 0x67);
    let mut key = start.clone();
    key.press_key();
    key.run_until("standby", |seen| seen.view.function == 0x69);
    let mut forgotten = start;
    forgotten.idle(839_000);
    assert_eq!(forgotten.view.function, 0x02, "it still waits");
    forgotten.idle(60_000);
    assert_eq!(forgotten.view.function, 0x69, "it turns itself off");
    for machine in [stopped, key, forgotten] {
        assert_eq!(machine.loaded, 0, "the coffee is ejected");
    }
}

#[test]
fn a_permanent_fault_allows_nothing() {
    let mut machine = Machine::ready();
    machine.fail(Fault::HeaterStuck);
    machine.step(None);
    assert!(machine.view.alarms.contains(Alarm::Service), "service");
    assert!(machine.view.alarms.contains(Alarm::BoilerSensor), "the boiler");
    for action in [Action::Confirm, Action::Start, Action::Start] {
        machine.send(action, 0x02, Some(espresso()));
        machine.idle(1_000);
        assert!(is_off(&machine.demand), "{action:?} starts nothing");
    }
    machine.press_key();
    machine.idle(1_000);
    assert_eq!(machine.view.function, 0x69, "it can only be turned off");
    assert!(!machine.view.alarms.contains(Alarm::Service), "no service in standby");
}

#[test]
fn a_load_that_ran_too_long_needs_an_acknowledgement() {
    let mut machine = Machine::ready();
    machine.fail(Fault::LoadTime);
    machine.idle(100);
    assert!(machine.view.alarms.contains(Alarm::Service), "the user sees it");
    let count = machine.session.acknowledged();
    machine.send(Action::Check, 0x02, Some(espresso()));
    assert_eq!(machine.session.acknowledged(), count, "a check is no acknowledgement");
    machine.send(Action::Start, 0x02, Some(espresso()));
    assert_ne!(machine.session.acknowledged(), count, "acknowledged");
    assert_eq!(machine.view.function, 0x67, "the first press only clears");
    machine.idle(100);
    machine.send(Action::Start, 0x02, Some(espresso()));
    assert_eq!(machine.view.function, 0x02, "the second one starts");
}

#[test]
fn a_fault_that_comes_back_is_shown_again() {
    let mut machine = Machine::ready();
    machine.fail(Fault::LoadTime);
    machine.idle(100);
    machine.send(Action::Confirm, 0, None);
    machine.fail(Fault::LoadTime);
    machine.idle(1_000);
    assert!(machine.view.alarms.contains(Alarm::Service), "again");
    assert!(is_off(&machine.demand), "off");
}

#[test]
fn only_a_checked_start_is_refused() {
    for (action, errors, is_started) in [
        (Action::Start, 0, true),
        (Action::StartChecked, 0, true),
        (Action::StartChecked, 0x02, false),
        (Action::StartChecked, 0x04, false),
        (Action::StartChecked, 0x10, true),
        (Action::Check, 0x04, false),
    ] {
        let mut machine = Machine::ready();
        let recipe = Some(espresso());
        machine.step(Some(Command { action, code: 0x02, errors, recipe, ..Command::default() }));
        assert_eq!(machine.view.function == 0x02, is_started, "{action:?} with {errors}");
    }
}

#[test]
fn brewed_coffee_fills_the_container() {
    let settings = Settings { grounds: 475, ..Settings::default() };
    let mut machine = Machine::new(&settings);
    machine.idle(1_000);
    machine.press_key();
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(!machine.view.alarms.contains(Alarm::GroundsFull), "519 of 562");
    machine.send(Action::Start, 0x02, Some(Recipe { dose: Some(Milligrams::new(10_200)), ..espresso() }));
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    assert!(machine.view.alarms.contains(Alarm::GroundsFull), "562");
}

#[test]
fn the_counters_of_the_settings_raise_their_alarms() {
    for (hardness, scale, is_due) in
        [(0, 5_000_000, false), (0, 5_000_001, true), (3, 800_000, false), (3, 800_001, true), (9, 800_001, true)]
    {
        let mut machine =
            Machine::new(&Settings { filter: 100_001, has_filter: true, hardness, scale, ..Settings::default() });
        machine.idle(1_000);
        let mut bare = Machine::new(&Settings { filter: 100_001, ..Settings::default() });
        bare.idle(1_000);
        assert!(!bare.view.alarms.contains(Alarm::Filter), "no filter at all");
        assert_eq!(machine.view.alarms.contains(Alarm::Descale), is_due, "hardness {hardness}, counter {scale}");
        assert!(machine.view.alarms.contains(Alarm::Filter), "the filter is used up");
    }
}

#[test]
fn contradicting_water_levels_need_service() {
    let mut machine = Machine::ready();
    machine.observation.inputs.is_water_low = true;
    machine.step(None);
    assert!(machine.view.alarms.contains(Alarm::WaterLow), "low");
    assert!(!machine.view.alarms.contains(Alarm::Service), "that happens");
    machine.observation.inputs.pb12 = false;
    machine.step(None);
    assert!(machine.view.alarms.contains(Alarm::Service), "full and low at once");
}

#[test]
fn loose_coffee_is_pressed_once_more_and_the_rest_of_the_water_follows() {
    for (code, times) in [(0x02_u8, 0_u8), (0x05, 1), (0x06, 1), (0x33, 1)] {
        let mut machine = Machine::ready();
        machine.send(Action::Start, code, Some(espresso()));
        let is_brewing = |seen: &Machine| {
            seen.view.coffee >= Millilitres::new(20)
                && seen.demand.pump.is_some_and(|order| order.task.pattern != Pattern::Cool)
        };
        machine.run_until("half of the coffee", is_brewing);
        let mut count = 0;
        for _ in 0_u8..2 {
            machine.observation.inputs.pressed = false;
            let Some(order) = machine.demand.pump else { break };
            machine.report.pump = Progress::Failed(order.job, Fault::NoFlow);
            machine.step(None);
            if machine.demand.brew.is_none_or(|movement| movement.task != Stroke::Press) {
                break;
            }
            count = u8::strict_add(count, 1);
            let before = machine.view.coffee;
            machine.run_until("more water", |seen| seen.demand.pump.is_some());
            assert_eq!(machine.view.coffee, before, "{code:#X}: nothing is lost or counted twice");
            let rest = machine.demand.pump.map(|other| other.task.amount);
            assert_eq!(rest, Some(Amount::Resume), "{code:#X}: the rest of the water");
        }
        assert_eq!(count, times, "{code:#X}");
    }
}

#[test]
fn the_next_part_follows_a_tank_that_is_empty_near_the_end_of_a_part() {
    let long = Recipe { water: Millilitres::new(120), ..espresso() };
    for (code, recipe, coffee, water) in [
        (0x02, Recipe { cups: 2, ..espresso() }, 74, 0),
        (0x29, Recipe { coffee_first: false, ..long }, 34, 119),
        (0x29, Recipe { coffee_first: true, ..long }, 39, 114),
    ] {
        let mut machine = Machine::ready();
        machine.observation.inputs.is_low_sure = true;
        machine.send(Action::Start, code, Some(recipe));
        machine.run_until("nearly a part", |seen| {
            seen.demand.pump.is_some()
                && (seen.view.coffee >= Millilitres::new(35) || seen.view.water >= Millilitres::new(115))
        });
        machine.observation.inputs.is_water_low = true;
        machine.give_up(Fault::TankEmpty);
        machine.idle(1_000);
        machine.observation.inputs.is_water_low = false;
        machine.run_until("ready", |seen| seen.view.function == 0x67);
        let view = machine.view;
        assert!(view.coffee >= Millilitres::new(coffee), "{code:#X}: the coffee: {:?}", view.coffee);
        assert!(view.water >= Millilitres::new(water), "{code:#X}: the water: {:?}", view.water);
        assert_eq!(machine.loaded, 0, "ejected");
    }
}

#[test]
fn a_machine_that_was_off_after_a_stopped_cleaning_of_the_brew_unit_rinses() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x79, None);
    machine.run_until("the question", |seen| seen.view.step == 3);
    machine.set_closed(false);
    machine.idle(100);
    machine.send(Action::Stop, 0x79, None);
    machine.idle(100);
    machine.press_key();
    assert_eq!(machine.view.function, 0x69, "standby");
    machine.set_closed(true);
    machine.idle(1_000);
    machine.set_boiler(Reading::at(Temperature::from_degrees(20)));
    machine.press_key();
    machine.run_until("the rinse", |seen| {
        assert_ne!(seen.view.function, 0x67, "not without a rinse");
        seen.demand.pump.is_some()
    });
}

#[test]
fn a_fault_during_the_repair_does_not_turn_a_machine_on_that_switches_off() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x6B, None);
    machine.run_until("a movement", |seen| seen.demand.brew.is_some());
    machine.give_up(Fault::BrewBlocked);
    machine.run_until("the repair", |seen| seen.view.function == 0x70);
    machine.fail(Fault::LoadTime);
    machine.idle(100);
    assert_eq!(machine.view.function, 0x69, "off");
}

/// Get a machine that makes steam at the outlet.
fn steaming() -> Machine {
    let mut machine = Machine::ready();
    machine.fit(Accessory::Spout);
    machine.idle(1_000);
    machine.send(Action::Start, 0x26, Some(Recipe { milk: 200, ..Recipe::default() }));
    machine.run_until("steam", |seen| seen.view.milk >= 100);
    machine
}

#[test]
fn a_broken_sensor_after_the_steam_does_not_keep_the_machine_on() {
    let mut machine = steaming();
    machine.run_until("the end of the steam", |seen| {
        seen.demand.heat == Heat::Off && seen.demand.valves == BREW_PATH && is_still(&seen.demand)
    });
    machine.press_key();
    assert_eq!(machine.view.function, 0x6B, "it turns off");
    machine.fail(Fault::BoilerSensor);
    machine.idle(100);
    assert_eq!(machine.view.function, 0x69, "off");
}

#[test]
fn stopped_steam_ends_without_tank_and_accessory() {
    let mut machine = steaming();
    machine.send(Action::Stop, 0x26, None);
    machine.idle(100);
    machine.set_closed(false);
    machine.idle(100);
    machine.fit(Accessory::None);
    machine.idle(100);
    machine.set_closed(true);
    machine.idle(10_000);
    assert_eq!(machine.view.function, 0x67, "ready");
}

#[test]
fn coffee_that_is_ejected_twice_is_counted_once() {
    let mut machine = Machine::ready();
    machine.leftover = 44;
    machine.send(Action::Start, 0x6D, None);
    machine.run_until("the pressed coffee", |seen| seen.report.thickness == Some(44));
    machine.run_until("the way home", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Home));
    machine.idle(500);
    machine.send(Action::Stop, 0x6D, None);
    machine.run_until("ready", |seen| seen.view.function == 0x67);
    let is_count = |record: &&Record| matches!(**record, Record::Set(parameter::GROUNDS, _));
    let count = machine.records.iter().rfind(is_count);
    assert_eq!(count, Some(&Record::Set(parameter::GROUNDS, 44)), "one coffee");
}

#[test]
fn another_program_does_not_begin_the_descaling_or_the_emptying_anew() {
    for code in [0x6F, 0x74] {
        let mut machine = Machine::ready();
        machine.fit(Accessory::Spout);
        machine.idle(1_000);
        machine.send(Action::Start, code, None);
        machine.run_until("water", |seen| seen.demand.pump.is_some());
        let pump = machine.demand.pump;
        machine.send(Action::Start, 0x02, Some(espresso()));
        assert_eq!((machine.view.function, machine.demand.pump), (code, pump), "{code:#X} goes on");
        machine.send(Action::Start, code, None);
        assert_ne!(machine.demand.pump, pump, "{code:#X}: its own start counts");
    }
}

#[test]
fn coffee_that_closes_during_more_is_too_fine() {
    let mut machine = Machine::ready();
    machine.send(Action::Start, 0x02, Some(espresso()));
    machine.run_until("the end of the water", |seen| seen.view.step == 4);
    machine.send(Action::More, 0x02, None);
    machine.idle(1_000);
    machine.give_up(Fault::NoFlow);
    assert!(machine.view.alarms.contains(Alarm::TooFine), "the circuit is fine");
    machine.run_until("ready", |seen| seen.view.function == 0x67);
}
