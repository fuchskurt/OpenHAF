//! Recipe of a drink.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{KEYS, drinks, head, key, list, round, title};
use crate::{
    action::{Action, Page, Value, Way},
    client::Client,
    draw::{
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Metal, Scene, Style},
        symbol::Sign,
    },
    films::milk,
    screen::Look,
    words::{self, Words},
};
use ecam_messages::{
    drink::{Drink, Extra},
    recipe::{COFFEE, MILK, Order, Recipe, STEP, Size, Strength, Tea, WATER},
};
#[cfg(feature = "surface")]
use {
    crate::films::vessel,
    ecam_pictures::layer::{Layer, Paint},
};

/// Values at the right.
const RIGHT: Area = Area::ALL.without(216).left(248);

/// Sliders of the amounts.
const WIDE: Area = Area::ALL.narrowed(18);

/// Amount with its slider.
struct Row {
    /// Name.
    name:  Words,
    /// Share of the slider of 1000.
    share: u32,
    /// Amount.
    text:  Line,
    /// Unit.
    unit:  &'static str,
    /// What a touch changes.
    value: Value,
}

/// Draw the recipe of a `drink`.
pub fn draw(look: &Look, drink: Drink, client: &Client, scene: &mut Scene) {
    let language = scene.language();
    #[cfg(feature = "surface")]
    {
        let size = vessel::fitting(drink);
        if let Some(part) = vessel::part(drink, size) {
            let left = 112_i16.saturating_sub_unsigned(vessel::middle(size));
            let top = 206_i16.saturating_sub_unsigned(vessel::foot(size));
            let paint = Paint::Own(u8::MAX);
            scene.picture(Layer { alpha: u8::MAX, frame: 0, paint, part, place: [left, top], window: None });
        }
    }
    head(words::full(drink, language).as_str(), scene);
    let star = Area::ALL.lines(6, 58).right(72).left(64);
    let colour = scene.small(Area::ALL.lines(0, 58).right(76), star, Action::Favour, Colour::AMBER);
    scene.sign(star, if drinks::favourites(client).contains(drink) { Sign::Star } else { Sign::StarEmpty }, colour);
    sizes(look, drink, scene);
    let Some(order) = look.order else { return };
    if drink.has_coffee() {
        beans(RIGHT.lines(150, 206), order.recipe.strength, scene);
    }
    if drink.has_temperature() {
        let area = RIGHT.lines(146, 206);
        scene.key(area, Metal::Side, Action::Go(Page::Teas(drink)));
        let free = area.narrowed(20);
        scene.text(free, Style::new(Type::Key), words::tea(order.recipe.tea).tell(language));
        let style = Style::new(Type::State).at(Align::Right).with(Colour::AMBER);
        scene.text(free, style, warmth(order.recipe.tea).as_str());
    }
    round([402, 250], Sign::Pencil, Action::Go(Page::Amounts(drink)), scene);
    keys(look, order, KEYS.left(374), scene);
}

/// Draw the amounts of a `drink` in the chosen size with their sliders.
pub fn amounts(look: &Look, drink: Drink, scene: &mut Scene) {
    let language = scene.language();
    head(words::full(drink, language).as_str(), scene);
    let size = words::size(drink, look.size).tell(language);
    scene.text(WIDE.lines(56, 84), Style::new(Type::State).with(Colour::AMBER), size);
    let Some(order) = look.order else { return };
    if drink.has_coffee() {
        beans(WIDE.right(200).lines(50, 92), order.recipe.strength, scene);
    }
    let rows = values(drink, look.size, order.recipe, scene);
    for (number, row) in (0..).zip(rows.into_iter().flatten()) {
        slider(WIDE.lines(94, 238).row(number, 2, 4), &row, scene);
    }
    keys(look, order, KEYS, scene);
}

/// Draw the key to start, and the one to keep a change.
fn keys(look: &Look, order: Order, area: Area, scene: &mut Scene) {
    let is_ground = order.key.drink.has_coffee() && order.recipe.strength == Strength::NoBeans;
    let start = if is_ground {
        Words("Pulver einfüllen und Start", "Fill in coffee and start")
    } else {
        Words("Start", "Start")
    };
    if look.is_edited {
        key(area.column(1, 2, 8), Metal::Side, Words("Speichern", "Save"), Action::Keep, scene);
    }
    let place = if look.is_edited { area.column(0, 2, 8) } else { area };
    key(place, Metal::Main, start, Action::Start, scene);
}

/// Draw the strength as beans. A touch of one half is one step.
fn beans(area: Area, strength: Strength, scene: &mut Scene) {
    for (half, way) in [(0, Way::Less), (1, Way::More)] {
        scene.touch(area.column(half, 2, 0), Action::Change(Value::Strength, way), Colour::TEXT);
    }
    let count = match strength {
        Strength::Double | Strength::NoBeans => {
            let text = words::strength(strength).tell(scene.language());
            for (own, sign) in [(area.left(40), Sign::Minus), (area.right(40), Sign::Plus)] {
                scene.sign(own, sign, Colour::PALE);
            }
            scene.text(area.narrowed(42), Style::new(Type::State).at(Align::Middle).with(Colour::AMBER), text);
            return;
        },
        Strength::VeryMild => 1,
        Strength::Mild => 2,
        Strength::Normal => 3,
        Strength::Strong => 4,
        Strength::VeryStrong => 5,
    };
    for number in 0..5_u16 {
        let (sign, colour) = if number < count { (Sign::Bean, Colour::AMBER) } else { (Sign::BeanEmpty, Colour::PALE) };
        scene.sign(area.narrowed(8).column(number, 5, 0), sign, colour);
    }
}

/// Draw the choice of the size.
fn sizes(look: &Look, drink: Drink, scene: &mut Scene) {
    let area = RIGHT.lines(70, 126);
    scene.metal(area, Metal::Choice, false);
    for (number, size) in (0..).zip(Size::ALL) {
        let own = area.narrowed(3).lines(3, 53).column(number, 3, 0);
        let is_chosen = size == look.size;
        if is_chosen {
            scene.key(own, Metal::Chosen, Action::Size(size));
        }
        let usual = if is_chosen { Colour::INK } else { Colour::TEXT };
        let colour = scene.touch(own, Action::Size(size), usual);
        let text = words::size(drink, size).tell(scene.language());
        scene.text(own.narrowed(1), Style::new(Type::Side).at(Align::Middle).with(colour), text);
    }
}

/// Get what the sliders show.
fn values(drink: Drink, size: Size, recipe: Recipe, scene: &Scene) -> [Option<Row>; 2] {
    let language = scene.language();
    let share = |own: u8, least: u8, most: u8| {
        let whole = u32::from(most.saturating_sub(least));
        u32::from(own.saturating_sub(least)).saturating_mul(1_000).checked_div(whole).unwrap_or_default()
    };
    let cups = drink.cups(size);
    let times = if cups > 1 { Line::new().number(cups.into()).text(" × ") } else { Line::new() };
    let coffee = drink.has_coffee().then(|| Row {
        name:  Words("Kaffee", "Coffee"),
        share: share(recipe.coffee, *COFFEE.start(), *COFFEE.end()),
        text:  times.number(recipe.coffee.into()),
        unit:  "ml",
        value: Value::Coffee,
    });
    let steps = u32::from(recipe.extra).saturating_mul(STEP.into());
    let extra = match drink.extra() {
        Extra::Milk => Some(Row {
            name:  Words("Milch", "Milk"),
            share: share(recipe.extra, *MILK.start(), *MILK.end()),
            text:  milk::volume(drink, steps)
                .map_or_else(|| Line::new().tenths(steps, language), |own| Line::new().number(own)),
            unit:  if milk::volume(drink, steps).is_some() { "ml" } else { "s" },
            value: Value::Extra,
        }),
        Extra::None => None,
        Extra::Water => Some(Row {
            name:  Words("Wasser", "Water"),
            share: share(recipe.extra, *WATER.start(), *WATER.end()),
            text:  Line::new().number(steps),
            unit:  "ml",
            value: Value::Extra,
        }),
    };
    [coffee, extra]
}

/// Draw a slider. A touch of one half is one step, and a finger that moves
/// takes the slider along.
fn slider(area: Area, row: &Row, scene: &mut Scene) {
    for (half, way) in [(0, Way::Less), (1, Way::More)] {
        scene.touch(area.column(half, 2, 0), Action::Change(row.value, way), Colour::TEXT);
    }
    let line = area.lines(4, 42);
    let faint = Style::new(Type::Side).with(Colour::FAINT);
    scene.text(line.left(120), faint, row.name.tell(scene.language()));
    let width = scene.text(line, faint.at(Align::Right), row.unit);
    let free = line.left(line.width.saturating_sub(width).saturating_sub(6));
    scene.text(free.without(90), Style::new(Type::Name).at(Align::Right), row.text.as_str());
    rail(area.lines(44, 66), row.share, scene);
}

/// Draw the groove of a slider with its knob.
pub fn rail(area: Area, share: u32, scene: &mut Scene) {
    // nonzero: a constant.
    let top = area.height.saturating_sub(8).wrapping_div(2);
    scene.bar(area.lines(top, top.saturating_add(8)), share, Colour::AMBER);
    let way = u32::from(area.width).saturating_mul(share.min(1_000)).checked_div(1_000).unwrap_or_default();
    scene.knob([area.x.saturating_add(way.saturating_cast()), area.y.saturating_add(top).saturating_add(4)]);
}

/// Draw the kinds of tea for a `drink`.
pub fn teas(look: &Look, drink: Drink, scene: &mut Scene) {
    let language = scene.language();
    title(Words("Teesorte", "Kind of tea"), scene);
    let Some(order) = look.order.filter(|own| own.key.drink == drink) else { return };
    for (place, tea) in (0_u16..).zip(Tea::ALL) {
        let own = WIDE.lines(56, 312).row(place.wrapping_shr(1), 4, 0).column(place & 1, 2, 20);
        let is_chosen = tea == order.recipe.tea;
        list::choice(own, None, words::tea(tea).tell(language), is_chosen, Action::Tea(tea), scene);
        let style = Style::new(Type::Side).at(Align::Right).with(Colour::FAINT);
        scene.text(own.right(70), style, warmth(tea).as_str());
        list::rule(own, scene);
    }
}

/// Get the temperature of the water for a `tea`.
fn warmth(tea: Tea) -> Line { Line::new().number(tea.degrees().into()).text(" °C") }
