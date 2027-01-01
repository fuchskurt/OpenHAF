//! Standby with the time and the tiles of Home Assistant.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{KEYS, drinks, key, title};
use crate::{
    action::{Action, Page},
    client::Client,
    font::Type,
    line::Line,
    scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
    symbol::Sign,
    words::{self, Words},
};
use ecam_messages::setting::Language;
use ecam_model::time::Millis;
use ecam_pictures::part::{Family, Part};
use ecam_talk::{
    request::Clock,
    tile::{COUNT, Place, Symbol, Tile, Touch},
};

/// Space between two tiles.
const GAP: u16 = 8;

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
pub fn draw(now: Millis, client: &Client, scene: &mut Scene) {
    let menu = Area::ALL.lines(0, 52).right(64);
    let colour = scene.small(menu, menu, Action::Go(Page::Menu), Colour::FAINT);
    scene.sign(menu, Sign::Menu, colour);
    let clock = client.time(now);
    if client.has_tiles(now) {
        if let Some(own) = clock {
            let line = Area::ALL.narrowed(18).lines(6, 48);
            let width = scene.text(line.left(120), Style::new(Type::Name), hours(own).as_str());
            let side = line.without(width.saturating_add(18)).left(290);
            scene.text(side, Style::new(Type::Side).with(Colour::FAINT), date(own, scene).as_str());
        }
        for (number, spot) in (0_u16..).zip((0..COUNT).filter_map(Place::new)) {
            let Some(tile) = client.tile(spot) else { continue };
            // nonzero: a constant.
            let row = Area::ALL.narrowed(14).lines(52, 290).row(number.wrapping_shr(1), 3, GAP);
            draw_tile(row.column(number & 1, 2, GAP), spot, tile, scene);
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
    if let Some(state) = client.state() {
        drinks::alarm(now, state, drinks::FOOT, scene);
    }
}

/// Draw a tile.
fn draw_tile(area: Area, spot: Place, tile: &Tile, scene: &mut Scene) {
    let metal = if tile.is_on { Metal::TileOn } else { Metal::Tile };
    match tile.touch {
        Touch::Ask => scene.key(area, metal, Action::Go(Page::Switch(spot))),
        Touch::Show => scene.metal(area, metal, false),
        Touch::Switch => scene.key(area, metal, Action::Press(spot)),
    }
    let (ink, side) = if tile.is_old {
        (Colour::PALE, Colour::PALE)
    } else if tile.is_on {
        (Colour::AMBER, Colour::TEXT)
    } else {
        (Colour::FAINT, Colour::TEXT)
    };
    scene.stamp(area.left(56), symbol(tile.symbol), ink);
    let text = area.without(58).left(area.width.saturating_sub(70));
    scene.text(text.lines(10, 38), Style::new(Type::Key).with(side), value(tile, scene).as_str());
    scene.text(text.lines(40, 64), Style::new(Type::Tile).with(Colour::FAINT), tile.name.as_str());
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
        Cover => "cover",
        Door => "door",
        Energy => "energy",
        Fan => "fan",
        Humidity => "humidity",
        Light => "light",
        Motion => "motion",
        Other => "other",
        Person => "person",
        Scene => "scene",
        Socket => "socket",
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
