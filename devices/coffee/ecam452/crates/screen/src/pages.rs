//! Pages of the display.

mod beans;
mod care;
mod drinks;
mod information;
mod letters;
mod list;
mod machine;
mod menu;
mod profiles;
mod recipe;
mod settings;

use crate::{
    action::{Action, Page},
    client::{Client, Panel, Peer},
    scene::{Align, Area, Colour, Scene, Style},
    screen::Look,
    symbol::{Picture, Sign},
    words,
};
use ecam_messages::state::Function;
use ecam_model::time::Millis;

/// Space between two areas.
const GAP: u16 = 8;
/// Height of the head of a page.
const HEAD: u16 = 40;
/// Part of the display below the head.
const BODY: Area = Area::ALL.narrowed(GAP).lines(HEAD.strict_add(4), 312);
/// Time in ms for which the display waits for the power board after a start.
const STARTING: u32 = 15_000;

/// Look of a button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Button<'text> {
    /// What it does.
    action: Action,
    /// Colour.
    colour: Colour,
    /// Text.
    text:   &'text str,
}

/// Draw the page that fits to the machine and to what the user has chosen.
pub fn draw(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    if client.panel() == Panel::Broken {
        machine::deaf(scene);
        return;
    }
    let peer = client.peer();
    if let (true, Peer::Foreign(greeting)) = (client.is_linked(now), peer) {
        machine::foreign(greeting, scene);
        return;
    }
    let Some(state) = client.state().filter(|_| client.is_linked(now)) else {
        machine::silent(now < look.linked.after(STARTING), scene);
        return;
    };
    let page = look.page;
    match state.function {
        _ if state.question.is_some() => machine::question(state, scene),
        Function::Ready => user(look, now, client, scene),
        Function::Standby if !matches!(page, Page::Drinks | Page::Recipe(_)) => user(look, now, client, scene),
        Function::Standby => machine::standby(now, state, scene),
        Function::Blocked
        | Function::Cleaning
        | Function::Descaling
        | Function::Drink
        | Function::Emptying
        | Function::Filling
        | Function::Filter
        | Function::Missing
        | Function::NoWater
        | Function::Removal
        | Function::Restore
        | Function::Rinse
        | Function::Start
        | Function::SwitchOff
        | Function::SwitchOn => machine::running(state, scene),
    }
    if let Some((failure, _)) = look.failure {
        notice(words::failure(failure), scene);
    }
}

/// Draw the head of a page with its `title`, and a way back.
fn head(title: &str, scene: &mut Scene) {
    let area = Area::ALL.lines(0, HEAD);
    let back = area.left(64);
    let colour = scene.touch(back, Action::Back, Colour::TEXT);
    scene.sign(back, Sign::Back, colour);
    scene.text(area.without(64).narrowed(GAP), Style::TEXT, title);
}

/// Draw a message in front of a page.
fn notice(text: &str, scene: &mut Scene) {
    let area = Area::new([24, 112], [432, 96]);
    scene.panel(area, Colour::GOLD);
    scene.panel(area.narrowed(3).lines(3, 93), Colour::TILE);
    scene.sign(area.left(64), Sign::Warning, Colour::GOLD);
    scene.paragraph(area.without(64).left(352), Style::TEXT, text);
}

/// Draw a button with a text.
fn button(area: Area, own: Button<'_>, scene: &mut Scene) {
    let colour = scene.touch(area, own.action, own.colour);
    scene.panel(area, colour);
    scene.paragraph(area.narrowed(GAP), Style::TEXT.at(Align::Middle), own.text);
}

/// Draw a tile with a symbol and a name.
fn tile(area: Area, picture: Picture, colour: Colour, name: &str, action: Action, scene: &mut Scene) {
    let back = scene.touch(area, action, Colour::TILE);
    scene.panel(area, back);
    scene.picture(area.lines(GAP, 64), picture, colour);
    scene.paragraph(area.lines(66, area.height).narrowed(4), Style::SMALL.at(Align::Middle), name);
}

/// Get the area of the tile `number` of six.
const fn place(number: u16) -> Area {
    // nonzero: a constant.
    BODY.lines(0, 248).row(number.wrapping_div(3), 2, GAP).column(number.wrapping_rem(3), 3, GAP)
}

/// Draw the line at the bottom that turns the page, and get its middle.
fn turner(sheet: u16, count: u16, scene: &mut Scene) -> Area {
    let area = Area::ALL.lines(296, 320);
    let side = 72;
    for (own, sign, action, is_there) in [
        (area.left(side), Sign::Back, Action::Previous, sheet > 0),
        (area.right(side), Sign::Next, Action::Next, sheet.saturating_add(1) < count),
    ] {
        if is_there {
            let colour = scene.touch(own.taller(6), action, Colour::TEXT);
            scene.sign(own, sign, colour);
        }
    }
    area.narrowed(side)
}

/// Draw the page that the user has chosen.
fn user(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    match look.page {
        Page::Alarms => care::alarms(look, client, scene),
        Page::Ask(function) => care::ask(function, client, scene),
        Page::Beans => beans::choice(client, scene),
        Page::Blend(place) => beans::blend(place, client, scene),
        Page::Care => care::programs(scene),
        Page::Drinks => drinks::draw(look, now, client, scene),
        Page::Information => information::draw(look, client, scene),
        Page::Letters(_) => letters::draw(look, scene),
        Page::Menu => menu::draw(client, scene),
        Page::Profiles => profiles::draw(client, scene),
        Page::Recipe(drink) => recipe::draw(look, drink, client, scene),
        Page::Settings => settings::draw(look, client, scene),
    }
}
