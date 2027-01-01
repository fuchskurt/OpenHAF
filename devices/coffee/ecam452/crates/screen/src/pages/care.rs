//! Programs for the care, and the alarms.

use super::{BODY, Button, GAP, button, head, machine, place, tile, turner};
use crate::{
    action::{Action, Page},
    client::Client,
    line::Line,
    scene::{Align, Area, Colour, Scene, Style},
    screen::Look,
    symbol::Sign,
    words,
};
use ecam_messages::{
    request::Act,
    state::{Function, State},
};
use ecam_model::view::Alarm;

/// Alarms of a page.
const ALARMS: u16 = 3;
/// Width of the text of an alarm.
const UNKEYED: u16 = 400;
/// The same beside a key.
const KEYED: u16 = 274;

/// Programs in the order of their tiles.
const PROGRAMS: [Function; 6] =
    [Function::Rinse, Function::Cleaning, Function::Descaling, Function::Filter, Function::Emptying, Function::Removal];

/// Draw all alarms with what the user has to do.
pub fn alarms(look: &Look, client: &Client, scene: &mut Scene) {
    head("Hinweise", scene);
    let Some(state) = client.state() else { return };
    let all = words::alarms(state.alarms);
    let count: u16 = all.clone().count().saturating_cast();
    let sheets = count.div_ceil(ALARMS).max(1);
    let sheet = look.sheet.min(sheets.saturating_sub(1));
    let first = sheet.saturating_mul(ALARMS);
    for (number, (alarm, short, long)) in (0..ALARMS).zip(all.skip(first.into())) {
        let area = BODY.lines(0, 248).row(number, ALARMS, GAP);
        scene.panel(area, Colour::TILE);
        scene.sign(area.left(56), Sign::Warning, Colour::GOLD);
        let key = confirmation(alarm, state);
        let text = Area { width: if key.is_some() { KEYED } else { UNKEYED }, ..area.without(56) };
        if let Some((action, name)) = key {
            let own = area.right(126);
            let colour = scene.touch(own, action, Colour::GO);
            scene.panel(own, colour);
            scene.text(own, Style::SMALL.at(Align::Middle), name);
        }
        let title = Line::new().text(short);
        let is_named = alarm == Alarm::Service && state.fault != 0;
        let name = if is_named { title.text(": ").text(words::fault(state.fault)) } else { title };
        scene.text(text.lines(4, 30), Style::SMALL.with(Colour::GOLD), name.as_str());
        let advice = if is_named && state.fault == words::TANK { words::TORN } else { long };
        scene.paragraph(text.lines(30, 76), Style::SMALL, advice);
    }
    if count == 0 {
        scene.text(BODY, Style::TEXT.at(Align::Middle).with(Colour::FAINT), "Keine Hinweise");
    }
    _ = turner(sheet, sheets, scene);
}

/// Draw what the user has to do before a program starts.
pub fn ask(function: Function, client: &Client, scene: &mut Scene) {
    head(words::function(function), scene);
    scene.picture(BODY.lines(4, 76), machine::program(function), Colour::GOLD);
    let is_ready = client.state().is_some_and(|state| state.function == Function::Ready);
    let text = if is_ready { words::before(function) } else { "Die Maschine zuerst einschalten" };
    scene.paragraph(BODY.narrowed(GAP).lines(80, 190), Style::TEXT.at(Align::Middle), text);
    let start = if !is_ready {
        Button { action: Action::Run(Function::SwitchOn), colour: Colour::GO, text: "Einschalten" }
    } else if function == Function::Restore {
        Button { action: Action::Run(function), colour: Colour::STOP, text: "Alles l\u{f6}schen" }
    } else {
        Button { action: Action::Run(function), colour: Colour::GO, text: "Start" }
    };
    let has_filter = client.store().switches().is_some_and(|own| own.has_filter);
    let other = if function == Function::Filter && has_filter {
        Button { action: Action::Unfit, colour: Colour::TILE, text: "Filter entfernt" }
    } else {
        Button { action: Action::Back, colour: Colour::TILE, text: "Zur\u{fc}ck" }
    };
    let buttons = BODY.lines(200, BODY.height);
    button(buttons.column(0, 2, GAP), other, scene);
    button(buttons.column(1, 2, GAP), start, scene);
}

/// Get what the user can tell about an alarm, and the text of its key.
fn confirmation(alarm: Alarm, state: &State) -> Option<(Action, &'static str)> {
    let is_torn = alarm == Alarm::Service && state.fault == words::TANK;
    if state.function != Function::Ready || is_torn {
        None
    } else if alarm == Alarm::BeansEmpty {
        Some((Action::Filled, "Aufgef\u{fc}llt"))
    } else {
        let is_known = [Alarm::BrewUnit, Alarm::Service, Alarm::WaterCircuit].contains(&alarm);
        is_known.then_some((Action::Act(Act::Confirm), "Erledigt"))
    }
}

/// Draw the programs.
pub fn programs(scene: &mut Scene) {
    head("Pflege", scene);
    for (number, function) in (0..).zip(PROGRAMS) {
        let action = Action::Go(Page::Ask(function));
        tile(place(number), machine::program(function), Colour::GOLD, words::function(function), action, scene);
    }
}
