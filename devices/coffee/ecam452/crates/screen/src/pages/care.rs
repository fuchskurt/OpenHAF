//! Programs for the care, and the alarms.

use super::{BODY, Button, GAP, button, head, machine, place, tile, turner};
use crate::{
    action::{Action, Page},
    client::Client,
    line::Line,
    scene::{Align, Colour, Scene, Style},
    screen::Look,
    symbol::Sign,
    words,
};
use ecam_messages::state::Function;
use ecam_model::view::Alarm;

/// Alarms of a page.
const ALARMS: u16 = 3;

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
        let text = area.without(56);
        let title = Line::new().text(short);
        let name = if alarm == Alarm::Service { title.text(": ").text(words::fault(state.fault)) } else { title };
        scene.text(text.lines(4, 30), Style::SMALL.with(Colour::GOLD), name.as_str());
        scene.paragraph(text.lines(30, 76), Style::SMALL, long);
    }
    if count == 0 {
        scene.text(BODY, Style::TEXT.at(Align::Middle).with(Colour::FAINT), "Keine Hinweise");
    }
    _ = turner(sheet, sheets, scene);
}

/// Draw what the user has to do before a program starts.
pub fn ask(function: Function, scene: &mut Scene) {
    head(words::function(function), scene);
    scene.picture(BODY.lines(4, 76), machine::program(function), Colour::GOLD);
    scene.paragraph(BODY.narrowed(GAP).lines(80, 190), Style::TEXT.at(Align::Middle), words::before(function));
    let (colour, text) =
        if function == Function::Restore { (Colour::STOP, "Alles l\u{f6}schen") } else { (Colour::GO, "Start") };
    let buttons = BODY.lines(200, BODY.height);
    button(
        buttons.column(0, 2, GAP),
        Button { action: Action::Back, colour: Colour::TILE, text: "Zur\u{fc}ck" },
        scene,
    );
    button(buttons.column(1, 2, GAP), Button { action: Action::Run(function), colour, text }, scene);
}

/// Draw the programs.
pub fn programs(scene: &mut Scene) {
    head("Pflege", scene);
    for (number, function) in (0..).zip(PROGRAMS) {
        let action = Action::Go(Page::Ask(function));
        tile(place(number), machine::program(function), Colour::GOLD, words::function(function), action, scene);
    }
}
