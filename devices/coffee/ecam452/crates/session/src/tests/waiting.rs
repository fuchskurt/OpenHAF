//! A machine that waits for its user.

use super::{Machine, espresso, is_off, is_still};
use ecam_model::{
    demand::{Amount, Auxiliary, Demand, Heat, Order, Pattern, Stroke, Water},
    observation::Accessory,
    settings::Settings,
    thermistor::Reading,
    units::{Millilitres, Temperature},
    view::{Alarm, Function, Question},
};

#[test]
fn an_unused_machine_turns_itself_off() {
    let mut machine = Machine::ready();
    machine.idle(800_000);
    assert_eq!(machine.view.function, Function::Ready, "not yet");
    machine.fit(Accessory::Spout);
    machine.idle(800_000);
    assert_eq!(machine.view.function, Function::Ready, "somebody was there");
    machine.idle(41_000);
    assert_eq!(machine.view.function, Function::SwitchOff, "after 14 minutes");
}

#[test]
fn a_used_machine_stays_on() {
    let mut machine = Machine::ready();
    machine.is_used = true;
    machine.idle(12_000_000);
    assert_eq!(machine.view.function, Function::Ready, "in use");
    machine.is_used = false;
    machine.idle(839_000);
    assert_eq!(machine.view.function, Function::Ready, "not yet");
    machine.idle(2_000);
    assert_eq!(machine.view.function, Function::SwitchOff, "14 minutes later");
}

#[test]
fn a_silent_control_board_starts_nothing() {
    let mut machine = Machine::ready();
    machine.is_linked = false;
    machine.idle(1_000);
    machine.start(0x02, Some(espresso()));
    assert_eq!(machine.view.function, Function::Ready, "refused");
    let mut off = Machine::new(&Settings::default());
    off.idle(1_000);
    off.is_linked = false;
    off.idle(1_000);
    off.press_key();
    assert_eq!(off.view.function, Function::Standby, "refused, too");
}

#[test]
fn a_ready_boiler_is_off_only_while_the_grounds_container_is_missing() {
    let hold = Demand { heat: Heat::Hold(Reading::at(Temperature::from_degrees(90))), ..Demand::default() };
    for is_tank in [true, false] {
        let mut machine = Machine::ready();
        machine.idle(100);
        machine.observation.inputs.tank = !is_tank;
        machine.observation.inputs.container = is_tank;
        let expected = if is_tank { hold } else { Demand::default() };
        machine.step(None);
        assert_eq!(machine.demand, expected, "at once");
        assert_eq!(machine.view.alarms.contains(Alarm::TankMissing), is_tank, "the user sees it");
        assert_eq!(machine.view.alarms.contains(Alarm::DrawerMissing), !is_tank, "or the other one");
        machine.idle(60_000);
        assert_eq!(machine.demand, expected, "and later");
        machine.set_closed(true);
        machine.idle(300);
        assert!(!is_off(&machine.demand), "it holds the temperature again");
    }
}

#[test]
fn a_brew_unit_that_is_not_home_goes_there_before_the_boiler_heats() {
    let mut machine = Machine::ready();
    machine.start(0x79, None);
    machine.run_until("the question", Machine::is_asking);
    machine.is_linked = false;
    machine.idle(3_000);
    machine.is_linked = true;
    let home = machine.demand.brew;
    assert!(home.is_some_and(|order| order.task == Stroke::Home), "home");
    assert_eq!(machine.demand, Demand { brew: home, ..Demand::default() }, "without heat");
    machine.set_closed(false);
    machine.idle(5_000);
    machine.set_closed(true);
    machine.idle(100);
    assert!(machine.demand.brew.is_some_and(|order| Some(order) != home), "it goes on when the tank is back");
    machine.idle(3_000);
    assert_eq!((machine.demand.brew, is_off(&machine.demand)), (None, false), "then the boiler heats");
}

#[test]
fn an_open_machine_goes_to_standby_and_rinses_later() {
    let mut machine = Machine::ready();
    machine.set_closed(false);
    machine.idle(100);
    machine.press_key();
    machine.idle(100);
    assert_eq!(machine.view.function, Function::Standby, "standby");
    assert!(is_off(&machine.demand), "no movement");
    machine.set_closed(true);
    machine.idle(200);
    assert_eq!(machine.view.function, Function::SwitchOff, "it switches off as usual");
    machine.run_until("standby", |seen| seen.view.function == Function::Standby);
    machine.set_closed(false);
    machine.idle(100);
    machine.set_closed(true);
    machine.idle(10_000);
    assert_eq!(machine.view.function, Function::Standby, "once is enough");
}

/// Get an open machine in standby that still has to rinse.
fn owing() -> Machine {
    let mut machine = Machine::ready();
    machine.set_closed(false);
    machine.idle(100);
    machine.press_key();
    machine.idle(100);
    machine
}

#[test]
fn a_machine_that_opens_before_its_rinse_stays_off() {
    let mut machine = owing();
    machine.set_closed(true);
    machine.idle(50);
    machine.set_closed(false);
    machine.step(None);
    for _ in 0_u32..100 {
        machine.step(None);
        assert_eq!(machine.view.function, Function::Standby, "nobody has turned it on");
    }
    machine.set_closed(true);
    machine.idle(200);
    assert_eq!(machine.view.function, Function::SwitchOff, "the rinse follows");
}

#[test]
fn the_power_key_turns_on_a_machine_that_still_has_to_rinse() {
    for is_closed_first in [false, true] {
        let mut machine = owing();
        machine.idle(11_000);
        assert_eq!(machine.session.supply(), Auxiliary::Off, "asleep");
        machine.observation.inputs.key = true;
        machine.idle(100);
        machine.set_closed(is_closed_first);
        machine.idle(50);
        machine.observation.inputs.key = false;
        machine.observation.inputs.is_clicked = true;
        machine.step(None);
        machine.observation.inputs.is_clicked = false;
        machine.set_closed(true);
        machine.idle(1_000);
        assert_eq!(machine.view.function, Function::SwitchOn, "on, closed first: {is_closed_first}");
    }
}

#[test]
fn a_rinse_that_a_silent_display_board_has_ended_follows_later() {
    let mut machine = Machine::ready();
    machine.start(0x6D, None);
    machine.run_until("the movement", |seen| seen.demand.brew.is_some());
    machine.press_key();
    machine.set_closed(false);
    machine.is_linked = false;
    machine.idle(20_000);
    assert_eq!(machine.view.function, Function::Standby, "standby");
    machine.set_closed(true);
    machine.idle(20_000);
    assert!(is_off(&machine.demand), "nothing moves without the display board");
    machine.is_linked = true;
    machine.idle(200);
    assert_eq!(machine.view.function, Function::SwitchOff, "the rinse follows");
}

#[test]
fn switching_on_waits_for_the_tank() {
    let mut machine = Machine::new(&Settings::default());
    machine.idle(1_000);
    machine.set_closed(false);
    machine.press_key();
    machine.idle(60_000);
    assert_eq!((machine.code(), machine.is_asking()), (0x6A, true), "it waits");
    assert!(machine.view.alarms.contains(Alarm::TankMissing), "the user sees why");
    machine.set_closed(true);
    machine.idle(100);
    assert!(machine.demand.brew.is_some(), "it goes on by itself");
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
}

#[test]
fn an_open_machine_begins_to_switch_on_again() {
    let mut machine = Machine::new(&Settings::default());
    machine.idle(1_000);
    machine.press_key();
    machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Measure));
    machine.set_boiler(Reading::at(Temperature::from_degrees(95)));
    machine.set_closed(false);
    machine.idle(1_000);
    machine.set_closed(true);
    machine.idle(20);
    assert_eq!(machine.demand.brew.map(|order| order.task), Some(Stroke::Home), "from the start");
    machine.run_until("the water", |seen| seen.demand.pump.is_some());
    machine.idle(1_000);
    machine.set_closed(false);
    machine.idle(1_000);
    machine.set_closed(true);
    machine.idle(20);
    assert_eq!(machine.demand.brew.map(|order| order.task), Some(Stroke::Home), "the water is left out");
    machine.run_until("ready", |seen| seen.view.function == Function::Ready);
}

#[test]
fn a_question_has_the_time_of_the_settings() {
    let mut machine = Machine::ready();
    machine.start(0x02, Some(espresso()));
    machine.run_until("pressing", |seen| seen.demand.brew.is_some_and(|order| order.task == Stroke::Press));
    machine.loaded = 5;
    machine.run_until("waiting", |seen| seen.view.question == Some(Question::Coffee));
    machine.idle(839_000);
    assert_eq!(machine.view.function, Function::Drink, "not yet");
    machine.idle(2_000);
    assert_eq!(machine.view.function, Function::SwitchOff, "then off");
}

/// Let `machine` turn off, and get the lowest temperature of the boiler with
/// water of the rinse and whether the boiler has heated.
fn turn_off(machine: &mut Machine, is_broken: bool) -> (Option<Temperature>, bool) {
    let mut coldest = None;
    let mut has_heated = false;
    machine.run_until("switching off", |seen| seen.view.function == Function::SwitchOff);
    while machine.view.function != Function::Standby {
        if is_broken {
            machine.set_boiler(Reading::at(Temperature::from_degrees(30)));
        }
        machine.step(None);
        has_heated |= machine.demand.heat != Heat::Off;
        let is_rinse = |order: Order<Water>| matches!(order.task.amount, Amount::Volume(volume) if volume.get() >= 25);
        if machine.demand.pump.is_some_and(is_rinse) {
            let shown = machine.report.boiler;
            coldest = coldest.map_or(shown, |least| shown.min(Some(least)));
        }
    }
    (coldest, has_heated)
}

#[test]
fn an_open_machine_that_turns_off_stops_heating_and_heats_before_its_rinse() {
    let mut machine = Machine::ready();
    machine.start(0x02, Some(espresso()));
    machine.run_until("half of the coffee", |seen| seen.view.coffee >= Millilitres::new(20));
    let mut hot = machine.clone();
    machine.set_closed(false);
    machine.idle(1_000);
    assert!(matches!(machine.demand.heat, Heat::Hold(_)), "the coffee may go on");
    let valves = machine.demand.valves;
    machine.press_key();
    assert_eq!(machine.demand, Demand { valves, ..Demand::default() }, "no coffee follows");
    machine.idle(60_000);
    assert_eq!(machine.demand.heat, Heat::Off, "it stays off");
    machine.set_boiler(Reading::at(Temperature::from_degrees(30)));
    machine.set_closed(true);
    let mut broken = machine.clone();
    let (coldest, has_heated) = turn_off(&mut machine, false);
    assert!(has_heated && coldest >= Some(Temperature::from_degrees(50)), "warm water: {coldest:?}");
    let (cold, _) = turn_off(&mut broken, true);
    assert_eq!(cold, broken.report.boiler, "a boiler that stays cold does not keep the machine on");
    hot.run_until("ready", |seen| seen.view.function == Function::Ready);
    for (degrees, is_cold) in [(90, false), (50, false), (41, false), (39, true)] {
        let mut rested = hot.clone();
        rested.press_key();
        rested.set_boiler(Reading::at(Temperature::from_degrees(degrees)));
        let (water, needs_heat) = turn_off(&mut rested, false);
        assert!(water.is_some(), "{degrees} °C: it rinses");
        assert_eq!(needs_heat, is_cold, "{degrees} °C: it heats only without enough heat");
    }
}

#[test]
fn a_beverage_without_its_tank_ends_when_it_is_back() {
    let mut machine = Machine::ready();
    machine.start(0x02, Some(espresso()));
    machine.run_until("water", |seen| seen.demand.pump.is_some());
    machine.set_closed(false);
    machine.idle(839_000);
    assert_eq!((machine.code(), machine.view.question), (0x02, Some(Question::Refit)), "it waits");
    machine.idle(2_000);
    assert_eq!(machine.view.function, Function::SwitchOff, "the machine shall turn off");
    assert!(is_still(&machine.demand), "not while it is open");
    machine.set_closed(true);
    machine.idle(20);
    machine.run_until("standby", |seen| {
        assert!(seen.demand.pump.is_none_or(|order| order.task.pattern == Pattern::Full), "no more coffee");
        seen.view.function == Function::Standby
    });
    assert_eq!(machine.loaded, 0, "the coffee is ejected");
}

#[test]
fn a_key_that_is_held_does_nothing() {
    let mut machine = Machine::ready();
    machine.observation.inputs.key = true;
    machine.idle(60_000);
    assert_eq!(machine.view.function, Function::Ready, "only the release counts");
}

#[test]
fn no_mains_keep_the_machine_from_starting() {
    let mut machine = Machine::new(&Settings::default());
    machine.observation.mains.half_wave = None;
    machine.idle(60_000);
    assert_eq!(machine.view.function, Function::Start, "no mains");
    machine.observation.mains.half_wave = Some(10_000);
    machine.idle(300);
    assert_eq!(machine.view.function, Function::Standby, "mains");
}

#[test]
fn a_command_during_a_press_of_the_key_counts_once() {
    let mut machine = Machine::new(&Settings::default());
    machine.idle(1_000);
    machine.observation.inputs.key = true;
    machine.idle(100);
    machine.start(0x6A, None);
    machine.idle(1_000);
    machine.observation.inputs.key = false;
    machine.idle(1_000);
    assert_eq!(machine.view.function, Function::SwitchOn, "the release does not turn it off again");
}

#[test]
fn a_repeated_command_to_turn_off_changes_nothing() {
    let mut machine = Machine::ready();
    machine.press_key();
    for _ in 0_u32..3 {
        machine.start(0x6B, None);
        assert_eq!(machine.view.function, Function::SwitchOff, "still turning off");
    }
    machine.run_until("standby", |seen| seen.view.function == Function::Standby);
}
