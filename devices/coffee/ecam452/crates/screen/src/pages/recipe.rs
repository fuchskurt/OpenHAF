//! Recipe of a drink.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]

use super::{BODY, Button, GAP, HEAD, button, head, list};
use crate::{
    action::{Action, Value},
    client::Client,
    line::Line,
    scene::{Align, Area, Colour, Scene, Style},
    screen::{Look, choices},
    symbol::Sign,
    words,
};
use ecam_messages::{
    drink::{Drink, Extra},
    recipe::{STEP, Size, Strength},
};

/// Draw the recipe of a `drink`.
pub fn draw(look: &Look, drink: Drink, client: &Client, scene: &mut Scene) {
    head(drink.name(), scene);
    let star = Area::ALL.lines(0, HEAD).right(72);
    let is_favourite = client.store().user(choices(client).profile).is_some_and(|user| user.favourites.contains(drink));
    let colour = scene.touch(star, Action::Favour, Colour::GOLD);
    scene.sign(star, if is_favourite { Sign::Star } else { Sign::StarEmpty }, colour);

    let sizes = BODY.lines(0, 42);
    for (number, size) in (0..).zip(Size::ALL) {
        let own = sizes.column(number, 3, GAP);
        let is_chosen = size == look.size;
        let back = scene.touch(own, Action::Size(size), if is_chosen { Colour::GOLD } else { Colour::TILE });
        scene.panel(own, back);
        let text = if is_chosen { Colour::BACK } else { Colour::TEXT };
        scene.text(own, Style::TEXT.at(Align::Middle).with(text), words::size(drink, size));
    }
    let Some(order) = look.order else { return };
    let recipe = order.recipe;
    let cups = drink.cups(look.size);
    let times = if cups > 1 { Line::new().number(cups.into()).text(" × ") } else { Line::new() };
    let coffee = times.number(recipe.coffee.into()).text(" ml");
    let steps = u32::from(recipe.extra).saturating_mul(STEP.into());
    let (extra, name) = match drink.extra() {
        Extra::Milk => (Line::new().tenths(steps).text(" s"), "Milch"),
        Extra::None | Extra::Water => (Line::new().number(steps).text(" ml"), "Wasser"),
    };
    let tea = Line::new().number(recipe.tea.degrees().into()).text(" °C");
    let rows = [
        (drink.has_coffee(), "Stärke", words::strength(recipe.strength), Value::Strength),
        (drink.has_coffee(), "Kaffee", coffee.as_str(), Value::Coffee),
        (drink.extra() != Extra::None, name, extra.as_str(), Value::Extra),
        (drink.has_temperature(), "Temperatur", tea.as_str(), Value::Tea),
    ];
    let area = BODY.lines(50, 194);
    for (number, (_, title, text, value)) in (0..).zip(rows.into_iter().filter(|&(is_there, ..)| is_there)) {
        list::change(area.row(number, 3, 6), title, text, value, scene);
    }
    let buttons = BODY.lines(202, BODY.height);
    let text = Style::SMALL.at(Align::Middle);
    let (keep, style) = if look.is_edited { ("Speichern", text) } else { ("Original", text) };
    let action = if look.is_edited { Action::Keep } else { Action::Original };
    let left = buttons.left(150);
    let back = scene.touch(left, action, Colour::TILE);
    scene.panel(left, back);
    scene.text(left, style, keep);
    let is_ground = drink.has_coffee() && recipe.strength == Strength::NoBeans;
    let start = if is_ground { "Pulver einfüllen und starten" } else { "Start" };
    button(buttons.without(158), Button { action: Action::Start, colour: Colour::GO, text: start }, scene);
}
