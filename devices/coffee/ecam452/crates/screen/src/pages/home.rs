//! Standby with the time and the tiles of Home Assistant.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{KEYS, drinks, handle, key, title};
use crate::{
    action::{Action, Page},
    client::Client,
    draw::{
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
    },
    input::roll::{Axis, Reach},
    screen::Look,
    words::{self, Words},
};
use core::iter;
use ecam_messages::setting::Language;
use ecam_model::time::Millis;
use ecam_pictures::part::{Family, Part};
use ecam_talk::{
    request::Clock,
    tile::{COUNT, Place, Symbol, Tile, Touch},
};

/// Space between two tiles.
const GAP: u16 = 8;
/// Tiles of a page.
const PART: u8 = 6;
/// Tiles below the large time.
const BESIDE: u8 = 3;
/// Line of the dots beside an alarm.
const SIDE: Area = Area::ALL.right(72).lines(294, 318);

/// Space between two square tiles.
const SPACE: u16 = 12;
/// Side of a square tile.
const SQUARE: u16 = 132;

/// Draw the question before a tile switches something.
pub fn ask(spot: Place, client: &Client, scene: &mut Scene) {
    let Some(tile) = client.tile(spot) else { return };
    title(Words("Schalten", "Switch"), scene);
    let area = Area::ALL.narrowed(18);
    scene.text(area.lines(90, 130), Style::new(Type::Name), tile.name.as_str());
    scene.text(area.lines(134, 164), Style::new(Type::State).with(Colour::AMBER), value(tile, scene).as_str());
    key(KEYS.left(226), Metal::Main, Words("Schalten", "Switch"), Action::Press(spot), scene);
    key(KEYS.right(208), Metal::Side, Words("Zurück", "Back"), Action::Back, scene);
}

/// Draw the standby.
pub fn draw(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    handle(scene);
    let clock = client.time(now);
    if client.has_tiles(now) {
        for (part, first) in (0_i32..).zip(parts(client)) {
            let shift = part.saturating_mul(Area::ALL.width.into()).saturating_sub(look.at);
            if shift.unsigned_abs() >= Area::ALL.width.into() {
                continue;
            }
            scene.move_by([shift.saturating_cast(), 0]);
            if first == 0 {
                draw_first(clock, client, scene);
            } else {
                draw_part(first, clock, client, scene);
            }
            scene.move_by([0; 2]);
        }
    } else if let Some(own) = clock {
        scene.text(Area::ALL.narrowed(14).lines(66, 206), Style::new(Type::Clock), hours(own).as_str());
        scene.text(
            Area::ALL.narrowed(24).lines(208, 244),
            Style::new(Type::Unit).with(Colour::FAINT),
            date(own, scene).as_str(),
        );
    } else {
        let text = words::TURN_ON.tell(scene.language());
        let style = Style::new(Type::State).at(Align::Middle).with(Colour::FAINT);
        scene.paragraph(Area::ALL.narrowed(60).lines(100, 220), style, Flow::Middle, text);
    }
    let has_alarm = client.state().is_some_and(|state| drinks::alarm(now, state, drinks::FOOT, scene));
    let Reach { axis: _, most, step } = reach(now, client);
    let middle = look.at.saturating_add(i32::from(step).wrapping_shr(1));
    if let (Some(last), Some(own)) = (most.checked_div(step), middle.checked_div(step.into())) {
        let foot = if has_alarm { SIDE } else { drinks::FOOT };
        drinks::dots(foot, [last.saturating_add(1), own.saturating_cast()], Colour::TEXT, scene);
    }
}

/// Draw the first page: the large time with up to three square tiles.
fn draw_first(clock: Option<Clock>, client: &Client, scene: &mut Scene) {
    if let Some(own) = clock {
        scene.text(Area::ALL.lines(0, 112), Style::new(Type::Clock).at(Align::Middle), hours(own).as_str());
        let style = Style::new(Type::Side).at(Align::Middle).with(Colour::FAINT);
        scene.text(Area::ALL.lines(118, 148), style, date(own, scene).as_str());
    }
    let shown = || places(0).filter_map(|spot| Some((spot, client.tile(spot)?)));
    let count: u16 = shown().count().saturating_cast();
    let width = count.saturating_mul(SQUARE.saturating_add(SPACE)).saturating_sub(SPACE);
    // nonzero: a constant.
    let left = Area::ALL.width.saturating_sub(width).wrapping_div(2);
    for (number, (spot, tile)) in (0_u16..).zip(shown()) {
        let x = left.saturating_add(number.saturating_mul(SQUARE.saturating_add(SPACE)));
        draw_square(Area { height: SQUARE, width: SQUARE, x, y: 157 }, spot, tile, scene);
    }
}

/// Draw the small time and the six tiles from the `first` place on.
fn draw_part(first: u8, clock: Option<Clock>, client: &Client, scene: &mut Scene) {
    if let Some(own) = clock {
        let line = Area::ALL.narrowed(18).lines(6, 48);
        let width = scene.text(line.left(120), Style::new(Type::Name), hours(own).as_str());
        let side = line.without(width.saturating_add(18)).left(290);
        scene.text(side, Style::new(Type::Side).with(Colour::FAINT), date(own, scene).as_str());
    }
    for (number, spot) in (0_u16..).zip(places(first)) {
        let Some(tile) = client.tile(spot) else { continue };
        let row = Area::ALL.narrowed(14).lines(52, 290).row(number.wrapping_shr(1), 3, GAP);
        draw_tile(row.column(number & 1, 2, GAP), spot, tile, scene);
    }
}

/// Draw a square tile: the symbol above its state and its name.
fn draw_square(area: Area, spot: Place, tile: &Tile, scene: &mut Scene) {
    let [ink, side] = ground(area, spot, tile, scene);
    scene.stamp(area.lines(8, 42), symbol(tile.symbol), ink);
    let text = area.narrowed(5);
    let style = |kind| Style::new(kind).at(Align::Middle);
    scene.paragraph(text.lines(40, 76), style(Type::Key).with(side), Flow::Middle, value(tile, scene).as_str());
    let name = style(Type::Tile).with(Colour::FAINT);
    scene.paragraph(text.lines(77, 125), name, Flow::Middle, tile.name.as_str());
}

/// Draw a tile.
fn draw_tile(area: Area, spot: Place, tile: &Tile, scene: &mut Scene) {
    let [ink, side] = ground(area, spot, tile, scene);
    scene.stamp(area.left(56), symbol(tile.symbol), ink);
    let text = area.without(58).left(area.width.saturating_sub(70));
    scene.text(text.lines(10, 38), Style::new(Type::Key).with(side), value(tile, scene).as_str());
    scene.text(text.lines(40, 64), Style::new(Type::Tile).with(Colour::FAINT), tile.name.as_str());
}

/// Draw the metal of a tile with what its touch does. Returns the colours of
/// its symbol and of its state.
fn ground(area: Area, spot: Place, tile: &Tile, scene: &mut Scene) -> [Colour; 2] {
    let metal = if tile.is_on { Metal::TileOn } else { Metal::Tile };
    match tile.touch {
        Touch::Ask => scene.key(area, metal, Action::Go(Page::Switch(spot))),
        Touch::Show => scene.metal(area, metal, false),
        Touch::Switch => scene.key(area, metal, Action::Press(spot)),
    }
    if tile.is_old {
        [Colour::PALE, Colour::PALE]
    } else if tile.is_on {
        [Colour::AMBER, Colour::TEXT]
    } else {
        [Colour::FAINT, Colour::TEXT]
    }
}

/// Get a date in words.
fn date(clock: Clock, scene: &Scene) -> Line {
    let language = scene.language();
    let [day, month] = words::date(clock.weekday, clock.month).map(|own| own.tell(language));
    let between = if language == Language::German { ". " } else { " " };
    Line::new().text(day).text(", ").number(clock.day.into()).text(between).text(month)
}

/// Get a time in words.
fn hours(clock: Clock) -> Line {
    // nonzero: constants.
    let (hour, minute) = (clock.minutes.wrapping_div(60), clock.minutes.wrapping_rem(60));
    let between = if minute < 10 { ":0" } else { ":" };
    Line::new().number(hour.into()).text(between).number(minute.into())
}

/// Get the first places of the pages: that with the time, and the others that
/// have a tile.
fn parts(client: &Client) -> impl Iterator<Item = u8> {
    let others = (BESIDE..COUNT).step_by(PART.into());
    iter::once(0).chain(others.filter(|&first| places(first).any(|spot| client.tile(spot).is_some())))
}

/// Get the places of a page.
fn places(first: u8) -> impl Iterator<Item = Place> {
    let count = if first == 0 { BESIDE } else { PART };
    (first..first.saturating_add(count)).filter_map(Place::new)
}

/// Get the room of the pages with tiles.
pub fn reach(now: Millis, client: &Client) -> Reach {
    if !client.has_tiles(now) {
        return Reach::NONE;
    }
    let width = Area::ALL.width;
    let count: u16 = parts(client).count().saturating_cast();
    Reach { axis: Axis::Across, most: count.saturating_sub(1).saturating_mul(width), step: width }
}

/// Get the picture of a symbol.
const fn symbol(symbol: Symbol) -> Option<Part> {
    macro_rules! signs {
        ($($own:ident => $name:literal,)*) => {
            match symbol {
                $(Symbol::$own => const { Part::named(Family::Sign, $name) },)*
            }
        };
    }
    signs! {
        Cloud => "weather-cloud",
        Cover => "cover",
        Door => "door",
        Energy => "energy",
        Fan => "fan",
        Fog => "weather-fog",
        Humidity => "humidity",
        Light => "light",
        Motion => "motion",
        Other => "other",
        Partly => "weather-partly",
        Person => "person",
        Rain => "weather-rain",
        Scene => "scene",
        Snow => "weather-snow",
        Socket => "socket",
        Storm => "weather-storm",
        Sun => "brightness",
        Temperature => "temperature",
        Washer => "washer",
        Window => "window",
    }
}

/// Get the state of a tile with its unit.
fn value(tile: &Tile, scene: &Scene) -> Line {
    let language = scene.language();
    match tile.value.as_str() {
        "on" => Line::new().text(Words("an", "on").tell(language)),
        "off" => Line::new().text(Words("aus", "off").tell(language)),
        own => {
            let line = Line::new().text(own);
            let unit = tile.unit.as_str();
            if unit.is_empty() { line } else { line.text(" ").text(unit) }
        },
    }
}
