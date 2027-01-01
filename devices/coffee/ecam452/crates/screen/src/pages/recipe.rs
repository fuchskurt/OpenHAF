//! Recipe of a drink.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{KEYS, drinks, head, key};
use crate::{
    action::{Action, Value, Way},
    client::Client,
    font::Type,
    line::Line,
    scene::{Align, Area, Colour, Metal, Scene, Style},
    screen::Look,
    symbol::Sign,
    words::{self, Words},
};
use ecam_messages::{
    drink::{Drink, Extra},
    recipe::{COFFEE, MILK, Recipe, STEP, Size, Strength, WATER},
};
#[cfg(feature = "surface")]
use {
    crate::vessel,
    ecam_pictures::layer::{Layer, Paint},
};

/// Values at the right.
const RIGHT: Area = Area::ALL.without(216).left(248);

/// Amount or temperature with its slider.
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
            let top = 188_i16.saturating_sub_unsigned(vessel::foot(size));
            let paint = Paint::Own(u8::MAX);
            scene.picture(Layer { alpha: u8::MAX, frame: 0, paint, part, place: [left, top], window: None });
        }
    }
    head(words::full(drink, language).as_str(), scene);
    let star = Area::ALL.lines(0, 52).right(64);
    let colour = scene.small(star, star, Action::Favour, Colour::AMBER);
    scene.sign(star, if drinks::favourites(client).contains(drink) { Sign::Star } else { Sign::StarEmpty }, colour);
    sizes(look, drink, scene);
    let Some(order) = look.order else { return };
    let recipe = order.recipe;
    if drink.has_coffee() {
        beans(recipe.strength, scene);
    }
    let rows = values(drink, look.size, recipe, scene);
    for (number, row) in (0..).zip(rows.into_iter().flatten()) {
        slider(RIGHT.lines(104, 242).row(number, 2, 2), &row, scene);
    }
    let bottom = KEYS;
    let (keep, action) = if look.is_edited {
        (Words("Speichern", "Save"), Action::Keep)
    } else {
        (Words("Original", "Original"), Action::Original)
    };
    key(bottom.without(234), Metal::Side, keep, action, scene);
    let is_ground = drink.has_coffee() && recipe.strength == Strength::NoBeans;
    let start = if is_ground {
        Words("Pulver einfüllen und Start", "Fill in coffee and start")
    } else {
        Words("Start", "Start")
    };
    key(bottom.left(226), Metal::Main, start, Action::Start, scene);
}

/// Draw the strength as beans. A touch of one half is one step.
fn beans(strength: Strength, scene: &mut Scene) {
    let area = Area::ALL.without(14).left(196).lines(190, 244);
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
    let area = RIGHT.lines(48, 104);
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
fn values(drink: Drink, size: Size, recipe: Recipe, scene: &Scene) -> [Option<Row>; 3] {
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
            text:  Line::new().tenths(steps, language),
            unit:  "s",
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
    let degrees = recipe.tea.degrees();
    let tea = drink.has_temperature().then(|| Row {
        name:  Words("Temperatur", "Temperature"),
        share: share(degrees, 70, 100),
        text:  Line::new().number(degrees.into()),
        unit:  "°C",
        value: Value::Tea,
    });
    [coffee, extra, tea]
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
