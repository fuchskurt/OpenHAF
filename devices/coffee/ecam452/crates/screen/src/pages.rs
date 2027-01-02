//! Pages of the display.

mod beans;
mod care;
mod changes;
pub mod drinks;
#[cfg(feature = "surface")] mod home;
#[cfg(feature = "surface")] mod idle;
mod information;
mod letters;
mod list;
mod machine;
mod menu;
mod panel;
mod profiles;
mod recipe;
mod settings;
pub mod update;

use crate::{
    action::{Action, Filter, Page},
    client::{Client, Panel, Peer},
    draw::{
        font::Type,
        scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
        symbol::Sign,
    },
    input::roll::Reach,
    screen::Look,
    words::{self, Words},
};
use ecam_messages::{drink::Page as Deck, state::Function};
use ecam_model::time::Millis;
#[cfg(feature = "surface")]
use ecam_pictures::layer::{Glow, Tint};

/// Space between two areas.
const GAP: u16 = 8;
/// Part of the display below the head.
#[cfg(feature = "surface")]
const BODY: Area = Area::ALL.narrowed(18).lines(52, 312);
/// Line of light at the upper edge in the standby.
const HANDLE: Area = Area::new([204, 5], [72, 4]);
/// Keys at the bottom.
const KEYS: Area = Area::ALL.narrowed(18).lines(250, 310);
/// Line of light at the left edge, from which the page before comes.
const SIDE: Area = Area::new([5, 124], [4, 72]);
/// Key above another one, beside a film.
const ABOVE: Area = Area { height: 60, width: KEY, x: 18, y: 186 };
/// Words beside a picture.
const COLUMN: Area = Area::ALL.without(18).left(200);
/// Width of a key beside a picture.
const KEY: u16 = 162;
/// Time in ms after the last touch in which the drink in the middle moves.
#[cfg(feature = "surface")]
pub const IDLE: u32 = idle::LASTS;
/// Time in ms for which the display waits for the power board after a start.
const STARTING: u32 = 15_000;

/// Draw the page that fits to the machine and to what the user has chosen.
pub fn draw(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    if client.panel() == Panel::Broken {
        machine::deaf(scene);
        return;
    }
    let peer = client.peer();
    if let (true, Peer::Foreign(greeting)) = (client.is_linked(now), peer) {
        machine::foreign(greeting, client.version(), scene);
        return;
    }
    let Some(state) = client.state().filter(|_| client.is_linked(now)) else {
        if !update::running(look, now, client, scene) {
            machine::silent(now < look.linked.after(STARTING), scene);
        }
        return;
    };
    let is_waiting = matches!(state.function, Function::Ready | Function::Standby) && state.question.is_none();
    if is_waiting && update::running(look, now, client, scene) {
        return;
    }
    match state.function {
        _ if state.question.is_some() => machine::question(look, now, state, client, scene),
        Function::Ready => user(look, now, client, scene),
        Function::Standby if look.page != Page::Drinks => user(look, now, client, scene),
        Function::Standby => standby(look, now, client, scene),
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
        | Function::SwitchOn => machine::running(look, now, state, scene),
    }
    if let Some((failure, _)) = look.failure {
        let text = words::failure(failure).tell(scene.language());
        notice(text, scene);
    }
}

/// Get the background of a page.
#[cfg(feature = "surface")]
pub fn glow(look: &Look, client: &Client) -> Glow {
    let state = client.state();
    let function = state.map(|own| own.function);
    let (middle, tint) = if function == Some(Function::Drink) {
        let drink = state.and_then(|own| own.drink);
        (345, drink.map_or(Tint::Hot, |own| tint(Filter::Deck(own.page()))))
    } else if function == Some(Function::Standby) {
        (240, if look.page == Page::Drinks { Tint::Standby } else { Tint::Care })
    } else if function != Some(Function::Ready) {
        (345, Tint::Care)
    } else if look.page == Page::Home {
        (240, Tint::Standby)
    } else if let Page::Amounts(drink) | Page::Recipe(drink) | Page::Teas(drink) = look.page {
        (112, tint(Filter::Deck(drink.page())))
    } else {
        (240, if look.page == Page::Drinks { tint(look.filter) } else { Tint::Care })
    };
    Glow { middle, tint }
}

/// Draw the head of a page with its `title`, and a way back.
fn head(title: &str, scene: &mut Scene) {
    let colour = scene.touch(Area::ALL.lines(0, 58).left(380), Action::Back, Colour::TEXT);
    scene.rod(SIDE, if colour == Colour::TEXT { Colour::FAINT } else { colour });
    scene.text(Area::ALL.lines(6, 58).without(20).left(370), Style::new(Type::Title).with(colour), title);
}

/// Draw the head of a page with words.
fn title(words: Words, scene: &mut Scene) { head(words.tell(scene.language()), scene); }

/// Draw a message in front of a page.
fn notice(text: &str, scene: &mut Scene) {
    let area = Area::new([24, 112], [432, 96]);
    #[cfg(feature = "surface")]
    scene.metal(area, Metal::TileOn, false);
    #[cfg(not(feature = "surface"))]
    for (own, colour) in [(area, Colour::AMBER), (area.narrowed(2).lines(2, 94), Colour::TILE)] {
        scene.panel(own, colour);
    }
    scene.sign(area.left(64), Sign::Warning, Colour::AMBER);
    scene.paragraph(area.without(64).left(352).lines(6, 90), Style::new(Type::State), Flow::Middle, text);
}

/// Draw the line of light at the upper edge, from which the quick settings
/// come. A touch of the head opens them, too.
fn handle(scene: &mut Scene) {
    let colour = scene.touch(Area::ALL.lines(0, 52), Action::Go(Page::Panel), Colour::FAINT);
    scene.rod(HANDLE, colour);
}

/// Draw a key with words.
fn key(area: Area, metal: Metal, words: Words, action: Action, scene: &mut Scene) {
    scene.key(area, metal, action);
    // The red light has its own room.
    let free =
        if metal == Metal::Stop { area.without(46).left(area.width.saturating_sub(62)) } else { area.narrowed(12) };
    let style = Style::new(Type::Key).at(Align::Middle).with(metal.ink());
    let text = words.tell(scene.language());
    scene.paragraph(free.lines(2, area.height.saturating_sub(2)), style, Flow::Middle, text);
}

/// Draw a small key with a symbol.
fn round([x, y]: [u16; 2], sign: Sign, action: Action, scene: &mut Scene) {
    let area = Area::new([x, y], [60, 60]);
    scene.key(area, Metal::Round, action);
    scene.sign(area, sign, Colour::TEXT);
}

/// Get the area of the tile `number` of six.
const fn place(number: u16) -> Area {
    // nonzero: a constant.
    let (row, column) = (number.wrapping_div(3), number.wrapping_rem(3));
    Area::ALL.narrowed(8).lines(44, 296).row(row, 2, 0).column(column, 3, GAP)
}

/// Whether the page that the user has chosen is shown, and nothing of the
/// machine or of an update.
pub fn is_shown(look: &Look, client: &Client) -> bool {
    look.ended.is_none()
        && client.state().is_some_and(|state| {
            state.question.is_none() && matches!(state.function, Function::Ready | Function::Standby)
        })
}

/// Get the room of the page, in which a finger moves it.
pub fn reach(look: &Look, now: Millis, client: &Client) -> Reach {
    let is_off = client.state().is_none_or(|state| state.function == Function::Standby);
    #[cfg(feature = "surface")]
    if look.page == Page::Home {
        return home::reach(now, client);
    }
    if look.page == Page::Drinks && is_off {
        room(now, client)
    } else if look.page == Page::Drinks {
        drinks::reach(look, client)
    } else if look.page == Page::Alarms {
        care::reach(client)
    } else if look.page == Page::Information {
        information::REACH
    } else if look.page == Page::Settings {
        settings::reach()
    } else if look.page == Page::Changes {
        changes::reach(client)
    } else {
        Reach::NONE
    }
}

/// Get the room of the standby.
#[cfg(feature = "surface")]
fn room(now: Millis, client: &Client) -> Reach { home::reach(now, client) }

/// The plain standby has no tiles.
#[cfg(not(feature = "surface"))]
const fn room(_now: Millis, _client: &Client) -> Reach { Reach::NONE }

/// Draw the standby.
#[cfg(feature = "surface")]
fn standby(look: &Look, now: Millis, client: &Client, scene: &mut Scene) { home::draw(look, now, client, scene); }

/// Draw the standby.
#[cfg(not(feature = "surface"))]
fn standby(_look: &Look, now: Millis, client: &Client, scene: &mut Scene) { machine::standby(now, client, scene); }

/// Get the background for some drinks.
#[cfg(feature = "surface")]
const fn tint(filter: Filter) -> Tint {
    match filter {
        Filter::All => Tint::Care,
        Filter::Deck(Deck::Cold) => Tint::Cold,
        Filter::Deck(Deck::Hot) => Tint::Hot,
        Filter::Deck(Deck::ToGo) => Tint::ToGo,
        Filter::Favourites => Tint::Favourites,
    }
}

/// Get the colour for some drinks.
const fn colour(filter: Filter) -> Colour {
    match filter {
        Filter::All => Colour::TEXT,
        Filter::Deck(Deck::Cold) => Colour::ICE,
        Filter::Deck(Deck::Hot) => Colour::AMBER,
        Filter::Deck(Deck::ToGo) => Colour::SILVER,
        Filter::Favourites => Colour::GOLD,
    }
}

/// Draw the page that the user has chosen.
fn user(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    match look.page {
        Page::Alarms => care::alarms(look, client, scene),
        Page::Amounts(drink) => recipe::amounts(look, drink, scene),
        Page::Ask(function) => care::ask(look, now, function, client, scene),
        Page::Beans => beans::choice(client, scene),
        Page::Blend(place) => beans::blend(look, place, client, scene),
        Page::Care => care::programs(client, scene),
        Page::Changes => changes::draw(look, client, scene),
        Page::Chore(chore) => care::chore(look, now, chore, client, scene),
        Page::Discard(place) => beans::discard(place, client, scene),
        Page::Drinks => drinks::draw(look, now, client, scene),
        #[cfg(feature = "surface")]
        Page::Home => home::draw(look, now, client, scene),
        Page::Information => information::draw(look, now, client, scene),
        Page::Letters(_) => letters::draw(look, scene),
        Page::Menu => menu::draw(client, scene),
        Page::Panel => panel::draw(client, scene),
        Page::Profiles => profiles::draw(client, scene),
        Page::Recipe(drink) => recipe::draw(look, drink, client, scene),
        Page::Revert(key) => changes::revert(key, scene),
        Page::Settings => settings::draw(look, client, scene),
        #[cfg(feature = "surface")]
        Page::Sounds => settings::sounds(scene),
        #[cfg(feature = "surface")]
        Page::Switch(spot) => home::ask(spot, client, scene),
        Page::Teas(drink) => recipe::teas(look, drink, scene),
        #[cfg(feature = "surface")]
        Page::Test(place) => beans::test(look, place, client, scene),
        Page::Topic(topic) => settings::topic(topic, client, scene),
    }
}
