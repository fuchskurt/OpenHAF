//! Pages of the machine, which come by themselves.

use super::{BODY, Button, GAP, button, drinks};
use crate::{
    action::{Action, Page},
    line::Line,
    scene::{Align, Area, Colour, Scene, Style},
    symbol::{Picture, Sign},
    words,
};
use ecam_messages::{
    drink::{Drink, Extra},
    request::{Act, Greeting, VERSION},
    state::{Function, State, Step},
};
use ecam_model::{
    time::Millis,
    view::{Alarm, Question},
};

/// Button that turns the machine off.
const OFF: Button<'_> =
    Button { action: Action::Run(Function::SwitchOff), colour: Colour::STOP, text: "Ausschalten" };

/// Draw that the touch panel does not answer.
pub fn deaf(scene: &mut Scene) {
    message(Picture::Link, "Das Display reagiert nicht auf Ber\u{fc}hrungen. Netzstecker kurz ziehen", scene);
}

/// Draw that the power board has another version of the messages.
pub fn foreign(greeting: Greeting, scene: &mut Scene) {
    let text = if greeting.version < VERSION { "Leistungsplatine aktualisieren" } else { "Display aktualisieren" };
    message(Picture::Info, text, scene);
    let versions = Line::new()
        .text("Display ")
        .text(env!("CARGO_PKG_VERSION"))
        .text("   Leistungsplatine ")
        .version(greeting.firmware);
    scene.text(BODY.lines(220, 244), Style::SMALL.at(Align::Middle).with(Colour::FAINT), versions.as_str());
}

/// Draw a text with a symbol above it.
fn message(picture: Picture, text: &str, scene: &mut Scene) {
    scene.picture(Area::ALL.lines(70, 130), picture, Colour::GOLD);
    scene.paragraph(Area::ALL.narrowed(24).lines(140, 240), Style::TEXT.at(Align::Middle), text);
}

/// Draw what the program waits for.
pub fn question(state: &State, scene: &mut Scene) {
    let Some(asked) = state.question else { return };
    title(state, scene);
    let (text, answer) = words::question(asked, state);
    let picture = match asked {
        _ if state.alarms.contains(Alarm::WaterCircuit) => Picture::Tank,
        Question::BrewUnit => Picture::BrewUnit,
        Question::Coffee if state.alarms.contains(Alarm::Waiting) => Picture::Beans,
        Question::Confirm => program(state.function),
        Question::Done => Picture::Done,
        Question::EmptyTank | Question::FillTank => Picture::Tank,
        Question::Coffee | Question::PlaceCup | Question::TakeCup => Picture::Coffee,
        Question::Refit | Question::Refresh if !state.switches.has_tank => Picture::Tank,
        Question::Refit | Question::Refresh if !state.switches.has_container => Picture::Container,
        Question::Refit if text == words::SPOUT => Picture::Water,
        Question::Refit => Picture::Milk,
        Question::Refresh if state.switches.is_water_low || !state.alarms.contains(Alarm::GroundsFull) => Picture::Tank,
        Question::Refresh => Picture::Container,
    };
    scene.picture(BODY.lines(4, 76), picture, Colour::GOLD);
    scene.paragraph(BODY.narrowed(GAP).lines(80, 184), Style::TEXT.at(Align::Middle), text);
    let buttons = BODY.lines(196, BODY.height);
    let leave = leave(state).filter(|_| asked != Question::Done);
    let count = u16::from(answer.is_some()).saturating_add(leave.is_some().into());
    if let Some(own) = leave {
        button(buttons.column(0, count, GAP), own, scene);
    }
    if let Some(name) = answer {
        let own = Button { action: Action::Act(Act::Confirm), colour: Colour::GO, text: name };
        button(buttons.column(count.saturating_sub(1), count, GAP), own, scene);
    }
}

/// Get the button that ends a program, `None` if it cannot be left.
const fn leave(state: &State) -> Option<Button<'static>> {
    match state.function {
        Function::Cleaning
        | Function::Drink
        | Function::Filter
        | Function::NoWater
        | Function::Removal
        | Function::Rinse => Some(Button { action: Action::Act(Act::Stop), colour: Colour::STOP, text: "Stopp" }),
        Function::Descaling | Function::Emptying => Some(OFF),
        Function::SwitchOn if matches!(state.question, Some(Question::Refresh)) => Some(OFF),
        Function::Blocked
        | Function::Filling
        | Function::Missing
        | Function::Ready
        | Function::Restore
        | Function::Standby
        | Function::Start
        | Function::SwitchOff
        | Function::SwitchOn => None,
    }
}

/// Get the symbol of a program.
pub const fn program(function: Function) -> Picture {
    match function {
        Function::Blocked | Function::Missing | Function::Removal => Picture::BrewUnit,
        Function::Cleaning => Picture::Milk,
        Function::Descaling => Picture::Descale,
        Function::Drink => Picture::Coffee,
        Function::Emptying | Function::Filling | Function::NoWater => Picture::Tank,
        Function::Filter => Picture::Filter,
        Function::Ready | Function::Standby | Function::Start | Function::SwitchOff | Function::SwitchOn => {
            Picture::Power
        },
        Function::Restore => Picture::Gear,
        Function::Rinse => Picture::Rinse,
    }
}

/// Draw the running program.
pub fn running(state: &State, scene: &mut Scene) {
    title(state, scene);
    scene.text(BODY.lines(0, 32), Style::TEXT.at(Align::Middle).with(Colour::GOLD), words::step(state.step));
    let bar = BODY.narrowed(GAP).lines(44, 64);
    scene.panel(bar, Colour::TILE);
    let width = u32::from(bar.width).saturating_mul(state.progress.min(100).into()).checked_div(100).unwrap_or(0);
    if width >= 20 {
        scene.panel(bar.left(width.saturating_cast()), Colour::GOLD);
    }
    let content = BODY.lines(76, 184);
    match state.drink {
        Some(drink) if state.function == Function::Drink => amounts(state, drink, content, scene),
        _ => scene.picture(content, program(state.function), Colour::TEXT),
    }
    let buttons = BODY.lines(196, BODY.height);
    let Some(own) = leave(state) else { return };
    if state.step == Step::More {
        let more = Button { action: Action::Act(Act::More), colour: Colour::GO, text: "Mehr" };
        button(buttons.column(0, 2, GAP), more, scene);
        button(buttons.column(1, 2, GAP), Button { text: "Fertig", colour: Colour::TILE, ..own }, scene);
    } else {
        button(buttons, own, scene);
    }
}

/// Draw the amounts of a drink.
fn amounts(state: &State, drink: Drink, area: Area, scene: &mut Scene) {
    let measures = &state.measures;
    let coffee = drink.has_coffee().then(|| (Line::new().number(measures.coffee.into()), "ml Kaffee"));
    let extra = match drink.extra() {
        Extra::Milk => Some((Line::new().tenths(measures.milk.into()), "s Milch")),
        Extra::None => None,
        Extra::Water => Some((Line::new().number(measures.water.into()), "ml Wasser")),
    };
    let count = u16::from(coffee.is_some()).saturating_add(extra.is_some().into());
    for (number, (amount, unit)) in (0..).zip(coffee.into_iter().chain(extra)) {
        let own = area.column(number, count, GAP);
        scene.text(own.lines(8, 66), Style::AMOUNT.at(Align::Middle), amount.as_str());
        scene.text(own.lines(70, 100), Style::TEXT.at(Align::Middle).with(Colour::FAINT), unit);
    }
}

/// Draw that the power board does not answer.
pub fn silent(is_starting: bool, scene: &mut Scene) {
    if is_starting {
        message(Picture::Power, "Verbindung wird aufgebaut", scene);
    } else {
        message(Picture::Link, "Die Leistungsplatine antwortet nicht", scene);
    }
}

/// Draw the standby.
pub fn standby(now: Millis, state: &State, scene: &mut Scene) {
    let menu = Area::ALL.lines(0, 48).right(72);
    let colour = scene.touch(menu, Action::Go(Page::Menu), Colour::TEXT);
    scene.sign(menu, Sign::Menu, colour);
    let area = Area::new([130, 64], [220, 200]);
    let back = scene.touch(area, Action::Run(Function::SwitchOn), Colour::TILE);
    scene.panel(area, back);
    scene.picture(area.lines(40, 110), Picture::Power, Colour::GOLD);
    scene.text(area.lines(126, 160), Style::TEXT.at(Align::Middle), "Einschalten");
    drinks::alarm(now, state, Area::ALL.narrowed(72).lines(284, 320), scene);
}

/// Write what the machine does.
fn title(state: &State, scene: &mut Scene) {
    let name = match state.drink {
        Some(drink) if state.function == Function::Drink => drink.name(),
        _ => words::function(state.function),
    };
    scene.text(Area::ALL.lines(0, 44), Style::TEXT.at(Align::Middle), name);
}
