//! Programs for the care, and the alarms.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{ABOVE, KEYS, head, key, list, machine, menu, place, title};
use crate::{
    action::{Action, Chore, Page},
    client::Client,
    draw::{
        face::{Disc, Icon},
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
        symbol::Sign,
    },
    films::hand::Hand,
    input::roll::Reach,
    screen::Look,
    words::{self, Words},
};
use ecam_messages::{
    request::Act,
    state::{Function, State},
};
use ecam_model::{
    time::Millis,
    view::{Alarm, Alarms},
};

/// Height of an alarm.
const ALARM: u16 = 86;
/// Width of the text of an alarm.
const UNKEYED: u16 = 388;
/// The same beside a key.
const KEYED: u16 = 262;

/// Programs in the order of their tiles, each with the alarm that asks for it.
const PROGRAMS: [(Function, Disc, Option<Alarm>); 6] = [
    (Function::Rinse, Disc::Rinse, None),
    (Function::Cleaning, Disc::Milk, Some(Alarm::MilkDirty)),
    (Function::Descaling, Disc::Descale, Some(Alarm::Descale)),
    (Function::Filter, Disc::Filter, Some(Alarm::Filter)),
    (Function::Emptying, Disc::Empty, None),
    (Function::Removal, Disc::Unit, Some(Alarm::BrewUnit)),
];

/// Draw all alarms with what the user has to do.
pub fn alarms(look: &Look, client: &Client, scene: &mut Scene) {
    let Some(state) = client.state() else { return };
    let language = scene.language();
    scene.within(list::VIEW);
    for (number, (alarm, short, long)) in (0..).zip(words::alarms(state.alarms)) {
        let Some(area) = list::line(number, ALARM, look.at, scene) else { continue };
        if !icon(alarm).is_some_and(|own| scene.icon(area.left(40), own, Colour::AMBER)) {
            scene.sign(area.left(40), Sign::Warning, Colour::AMBER);
        }
        let confirmed = confirmation(alarm, state);
        let text = Area { width: if confirmed.is_some() { KEYED } else { UNKEYED }, ..area.without(50) };
        if let Some((action, name)) = confirmed {
            key(area.right(126).lines(25, 85), Metal::Side, name, action, scene);
        }
        let heading = Line::new().text(short.tell(language));
        let is_named = alarm == Alarm::Service && state.fault != 0;
        let name = if is_named { heading.text(": ").text(words::fault(state.fault).tell(language)) } else { heading };
        scene.text(
            area.without(50).left(UNKEYED).lines(2, 28),
            Style::new(Type::State).with(Colour::AMBER),
            name.as_str(),
        );
        let advice = if is_named && state.fault == words::TANK { words::TORN } else { long };
        scene.paragraph(text.lines(28, 82), Style::new(Type::Side), Flow::Top, advice.tell(language));
        list::rule(area, scene);
    }
    if words::alarms(state.alarms).next().is_none() {
        let text = Words("Keine Hinweise", "No messages").tell(language);
        scene.text(list::VIEW, Style::new(Type::State).at(Align::Middle).with(Colour::FAINT), text);
    }
    list::finish(reach(client), look.at, scene);
    title(Words("Hinweise", "Messages"), scene);
}

/// Get the room of the alarms.
pub fn reach(client: &Client) -> Reach {
    let count = client.state().map_or(0, |state| words::alarms(state.alarms).count());
    list::reach(count.saturating_cast(), ALARM)
}

/// Draw what the user has to do before a program starts.
pub fn ask(look: &Look, now: Millis, function: Function, client: &Client, scene: &mut Scene) {
    let is_ready = client.state().is_some_and(|state| state.function == Function::Ready);
    let has_film = is_ready && machine::hands(machine::before(function), look, now, scene);
    let top = heading(words::function(function), has_film, scene);
    let has_filter = client.has_filter();
    let text = if !is_ready {
        words::TURN_ON
    } else if function == Function::Descaling && has_filter {
        words::UNFILTERED
    } else {
        words::before(function)
    };
    let is_stacked = has_film && function == Function::Filter && has_filter;
    let area = machine::column(has_film).lines(top, if is_stacked { ABOVE.y } else { 244 });
    scene.paragraph(area, Style::new(Type::State).with(Colour::AMBER), Flow::Top, text.tell(scene.language()));
    if !is_ready {
        return;
    }
    let (metal, start) = if function == Function::Restore {
        (Metal::Stop, Words("Alles löschen", "Erase all"))
    } else {
        (Metal::Main, Words("Start", "Start"))
    };
    key(KEYS.left(if function == Function::Restore { 226 } else { 162 }), metal, start, Action::Run(function), scene);
    if function == Function::Filter && has_filter {
        key(
            if is_stacked { ABOVE } else { KEYS.right(208) },
            Metal::Side,
            Words("Filter entfernt", "Filter removed"),
            Action::Unfit,
            scene,
        );
    }
}

/// Draw what the user does at the machine without a program.
pub fn chore(look: &Look, now: Millis, chore: Chore, client: &Client, scene: &mut Scene) {
    let Some(state) = client.state() else { return };
    let (alarm, hand) = match chore {
        Chore::Grounds if !state.switches.has_container => (Alarm::DrawerMissing, Hand::GroundsIn),
        Chore::Grounds => (Alarm::GroundsFull, Hand::Grounds),
        Chore::Tank if !state.switches.has_tank => (Alarm::TankMissing, Hand::TankIn),
        Chore::Tank => (Alarm::WaterLow, Hand::Tank),
    };
    let Some((name, text)) = words::alarm(alarm) else { return };
    let has_film = machine::hands(Some(hand), look, now, scene);
    let top = heading(name, has_film, scene);
    let style = Style::new(Type::State).with(Colour::AMBER);
    scene.paragraph(machine::column(has_film).lines(top, 244), style, Flow::Top, text.tell(scene.language()));
}

/// Draw the title of what has to be done. Returns the line below it.
fn heading(name: Words, has_film: bool, scene: &mut Scene) -> u16 {
    if !has_film {
        title(name, scene);
        return 60;
    }
    // The title has two lines beside the film.
    head("", scene);
    let area = Area::ALL.without(20).left(200).lines(14, 76);
    scene.paragraph(area, Style::new(Type::Title), Flow::Top, name.tell(scene.language())).saturating_add(8)
}

/// Get what the user can tell about an alarm, and the words of its key.
fn confirmation(alarm: Alarm, state: &State) -> Option<(Action, Words)> {
    let is_torn = alarm == Alarm::Service && state.fault == words::TANK;
    if state.function != Function::Ready || is_torn {
        None
    } else if alarm == Alarm::BeansEmpty {
        Some((Action::Filled, Words("Aufgefüllt", "Refilled")))
    } else {
        let is_known = [Alarm::BrewUnit, Alarm::Service, Alarm::WaterCircuit].contains(&alarm);
        is_known.then_some((Action::Act(Act::Confirm), Words("Erledigt", "Done")))
    }
}

/// Get the symbol of an alarm, `None` for the one of a warning.
const fn icon(alarm: Alarm) -> Option<Icon> {
    match alarm {
        Alarm::BeansEmpty | Alarm::TooFine | Alarm::TooMuchCoffee | Alarm::Waiting => Some(Icon::Bean),
        Alarm::BrewUnit | Alarm::BrewUnitMissing => Some(Icon::Unit),
        Alarm::Descale => Some(Icon::Descale),
        Alarm::Filter => Some(Icon::Filter),
        Alarm::DrawerMissing | Alarm::GroundsFull => Some(Icon::Grounds),
        Alarm::MilkDirty => Some(Icon::Milk),
        Alarm::Module => Some(Icon::Module),
        Alarm::TankMissing | Alarm::WaterCircuit | Alarm::WaterLow => Some(Icon::Water),
        Alarm::BoilerSensor | Alarm::Service | Alarm::Storage | Alarm::Usual => None,
    }
}

/// Draw the programs. One that is due has the colour of an alarm and a badge.
pub fn programs(client: &Client, scene: &mut Scene) {
    title(words::CARE, scene);
    let alarms = client.state().map_or_else(Alarms::default, |state| state.alarms);
    for (number, (function, symbol, alarm)) in (0..).zip(PROGRAMS) {
        let area = place(number);
        let is_due = alarm.is_some_and(|own| alarms.contains(own));
        let usual = if is_due { Colour::AMBER } else { Colour::TEXT };
        menu::disc(area, symbol, words::program(function), usual, Action::Go(Page::Ask(function)), scene);
        if is_due {
            let badge = area.lines(2, 28).right(70);
            scene.metal(badge, Metal::Badge, false);
            let style = Style::new(Type::Side).at(Align::Middle).with(Metal::Badge.ink());
            scene.text(badge, style, Words("fällig", "due").tell(scene.language()));
        }
    }
}
