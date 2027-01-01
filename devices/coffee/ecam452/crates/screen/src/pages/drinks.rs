//! Tiles of the drinks.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]

use super::{GAP, HEAD, place, tile, turner};
use crate::{
    action::{Action, Page},
    client::Client,
    line::Line,
    scene::{Align, Area, Colour, Scene, Style},
    screen::{Look, choices},
    symbol::Sign,
    words,
};
use ecam_messages::{drink::Drink, recipe::Profile, setting::Favourites, state::State};
use ecam_model::time::Millis;

/// Tiles of a page.
const TILES: u16 = 6;
/// Time in ms for which each alarm is shown.
const TURN: u64 = 3_000;

/// Draw the drinks of a key.
pub fn draw(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    let profile = choices(client).profile;
    let favourites = client.store().user(profile).map_or_else(Favourites::default, |own| own.favourites);
    let area = Area::ALL.lines(0, HEAD);
    scene.text(area.narrowed(16).left(200), Style::TEXT, words::deck(look.deck));
    let menu = area.right(72);
    let colour = scene.touch(menu, Action::Go(Page::Menu), Colour::TEXT);
    scene.sign(menu, Sign::Menu, colour);
    let user = area.without(220).left(180);
    let faint = scene.touch(user, Action::Go(Page::Profiles), Colour::FAINT);
    scene.text(user, Style::SMALL.at(Align::Right).with(faint), name(client, profile).as_str());

    let is_shown = |drink: &Drink| look.deck.map_or_else(|| favourites.contains(*drink), |deck| drink.page() == deck);
    let count: u16 = Drink::all().filter(is_shown).count().saturating_cast();
    let sheets = count.div_ceil(TILES).max(1);
    let sheet = look.sheet.min(sheets.saturating_sub(1));
    let Some(state) = client.state() else { return };
    let first = sheet.saturating_mul(TILES);
    for (number, drink) in (0..TILES).zip(Drink::all().filter(is_shown).skip(first.into())) {
        let own = place(number);
        let usual = if drink.fits(state.accessory) { Colour::GOLD } else { Colour::FAINT };
        tile(own, words::picture(drink), usual, drink.name(), Action::Go(Page::Recipe(drink)), scene);
        if look.deck.is_some() && favourites.contains(drink) {
            scene.sign(own.lines(4, 32).right(32), Sign::Star, Colour::GOLD);
        }
    }
    if count == 0 {
        let text = "Noch keine Favoriten. Der Stern auf der Seite eines Getränks fügt es hinzu.";
        scene.paragraph(Area::ALL.narrowed(40).lines(90, 230), Style::TEXT.at(Align::Middle).with(Colour::FAINT), text);
    }
    let middle = turner(sheet, sheets, scene);
    if !alarm(now, state, middle, scene) && sheets > 1 {
        dots(middle, sheet, sheets, scene);
    }
}

/// Draw one alarm after the other. Returns whether there is one.
pub fn alarm(now: Millis, state: &State, area: Area, scene: &mut Scene) -> bool {
    let mut all = words::alarms(state.alarms);
    let Some(turn) = now.get().wrapping_div(TURN).checked_rem(all.clone().count().saturating_cast()) else {
        return false;
    };
    let Some((_, text, _)) = all.nth(turn.saturating_cast()) else { return false };
    let colour = scene.touch(area.taller(6), Action::Go(Page::Alarms), Colour::GOLD);
    let width = Style::SMALL.face.width(text).saturating_add(32);
    // nonzero: a constant.
    let own = area.narrowed(area.width.saturating_sub(width).wrapping_div(2));
    scene.sign(own.left(24), Sign::Warning, colour);
    scene.text(own.without(32), Style::SMALL.with(colour), text);
    true
}

/// Draw which part of the page is shown.
fn dots(area: Area, sheet: u16, count: u16, scene: &mut Scene) {
    let width = count.saturating_mul(20);
    // nonzero: a constant.
    let row = area.narrowed(area.width.saturating_sub(width).wrapping_div(2)).lines(10, 14);
    for number in 0..count {
        let colour = if number == sheet { Colour::GOLD } else { Colour::PRESSED };
        scene.fill(row.column(number, count, GAP), colour);
    }
}

/// Get the name of a `profile`.
pub fn name(client: &Client, profile: Profile) -> Line {
    let own = client.store().user(profile).unwrap_or_default().name;
    if own.as_str().is_empty() {
        Line::new().text("Profil ").number(u32::from(profile.get()).saturating_add(1))
    } else {
        Line::new().text(own.as_str())
    }
}
