//! Pages of the machine, which come by themselves.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

#[cfg(not(feature = "surface"))]
use super::handle;
use super::{ABOVE, COLUMN, KEY, KEYS, key, round};
#[cfg(not(feature = "surface"))]
use crate::pages::drinks;
use crate::{
    action::Action,
    client::Client,
    draw::{
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
        symbol::Sign,
    },
    films::{hand::Hand, milk},
    screen::{Look, Served},
    words::{self, Words},
};
#[cfg(feature = "surface")]
use crate::{films::film, films::hand::room};
use ecam_messages::{
    drink::{Drink, Extra, Page as Deck},
    request::{Act, Greeting},
    state::{Function, State, Step},
};
use ecam_model::{
    time::Millis,
    view::{Alarm, Question},
};

/// Get the hand movements before a program starts.
pub const fn before(function: Function) -> Option<Hand> {
    match function {
        Function::Cleaning => Some(Hand::CleanMilk),
        Function::Descaling => Some(Hand::Descaler),
        Function::Emptying => Some(Hand::Circuit),
        Function::Filter => Some(Hand::Filter),
        Function::Removal => Some(Hand::BrewUnit),
        Function::Rinse => Some(Hand::Cup),
        Function::Blocked
        | Function::Drink
        | Function::Filling
        | Function::Missing
        | Function::NoWater
        | Function::Ready
        | Function::Restore
        | Function::Standby
        | Function::Start
        | Function::SwitchOff
        | Function::SwitchOn => None,
    }
}

/// Get the area of the words, beside a film or without one.
pub const fn column(has_film: bool) -> Area { if has_film { COLUMN } else { Area::ALL.narrowed(18) } }

/// Draw that the touch panel does not answer.
pub fn deaf(scene: &mut Scene) {
    let text = Words(
        "Das Display reagiert nicht auf Berührungen. Netzstecker kurz ziehen",
        "The display does not react to touches. Pull the plug for a moment",
    );
    message(text, scene);
}

/// Draw that the power board has another version of the messages.
pub fn foreign(greeting: Greeting, version: [u8; 3], scene: &mut Scene) {
    message(Words("Firmware aktualisieren", "Update the firmware"), scene);
    let name = Words("   Leistungsplatine ", "   Power board ").tell(scene.language());
    let own = Line::new().text("Display ").version(version);
    let versions = own.text(name).version(greeting.firmware);
    let style = Style::new(Type::Side).at(Align::Middle).with(Colour::FAINT);
    scene.text(Area::ALL.narrowed(18).lines(240, 270), style, versions.as_str());
}

/// Draw a hand movement. Returns whether it is there.
#[cfg(feature = "surface")]
pub fn hands(own: Option<Hand>, look: &Look, now: Millis, scene: &mut Scene) -> bool {
    own.is_some_and(|hand| room::draw(hand, now.since(look.begun), scene))
}

/// Without the surface there is no hand movement.
#[cfg(not(feature = "surface"))]
pub const fn hands(_own: Option<Hand>, _look: &Look, _now: Millis, _scene: &Scene) -> bool { false }

/// Draw a text in the middle.
fn message(text: Words, scene: &mut Scene) {
    let area = Area::ALL.narrowed(40).lines(80, 236);
    scene.sign(Area::ALL.lines(44, 80), Sign::Warning, Colour::AMBER);
    let style = Style::new(Type::State).at(Align::Middle);
    scene.paragraph(area, style, Flow::Middle, text.tell(scene.language()));
}

/// Get the hand movement for what the program asks.
fn asked(question: Question, text: Words, state: &State) -> Option<Hand> {
    Some(match question {
        _ if state.alarms.contains(Alarm::WaterCircuit) => Hand::TankIn,
        Question::BrewUnit => Hand::BrewUnit,
        Question::Coffee if state.alarms.contains(Alarm::Waiting) => Hand::Beans,
        Question::Coffee => Hand::Powder,
        Question::Confirm => match state.function {
            Function::Cleaning => Hand::CleanMilk,
            Function::Blocked | Function::Missing | Function::Removal => Hand::BrewUnit,
            Function::Descaling
            | Function::Drink
            | Function::Emptying
            | Function::Filling
            | Function::Filter
            | Function::NoWater
            | Function::Ready
            | Function::Restore
            | Function::Rinse
            | Function::Standby
            | Function::Start
            | Function::SwitchOff
            | Function::SwitchOn => return None,
        },
        Question::Done => return None,
        Question::EmptyTank => Hand::TankOut,
        Question::FillTank => Hand::Tank,
        Question::PlaceCup => Hand::Cup,
        Question::TakeCup => Hand::CupAway,
        Question::Refit | Question::Refresh if !state.switches.has_tank => Hand::TankIn,
        Question::Refit | Question::Refresh if !state.switches.has_container => Hand::GroundsIn,
        Question::Refit if text == words::SPOUT => Hand::SpoutIn,
        Question::Refit => Hand::MilkIn,
        Question::Refresh if state.switches.is_water_low || !state.alarms.contains(Alarm::GroundsFull) => Hand::Tank,
        Question::Refresh => Hand::Grounds,
    })
}

/// Get the colour for what runs: light blue for a cold drink.
fn accent(state: &State) -> Colour {
    let drink = state.drink.filter(|_| state.function == Function::Drink);
    if drink.is_some_and(|own| own.page() == Deck::Cold) { Colour::ICE } else { Colour::AMBER }
}

/// Draw what the program waits for.
pub fn question(look: &Look, now: Millis, state: &State, client: &Client, scene: &mut Scene) {
    let Some(own) = state.question else { return };
    let (text, answer) = words::question(own, state, client.has_filter());
    let has_film = hands(asked(own, text, state), look, now, scene);
    let area = column(has_film);
    let below = title(state, area, scene);
    let leave_key = leave(state).filter(|_| own != Question::Done);
    let is_stacked = has_film && answer.is_some() && leave_key.is_some();
    let rest = area.lines(below, if is_stacked { ABOVE.y } else { 240 });
    scene.paragraph(rest, Style::new(Type::State).with(Colour::AMBER), Flow::Top, text.tell(scene.language()));
    if let Some(name) = answer {
        key(KEYS.left(KEY), Metal::Main, name, Action::Act(Act::Confirm), scene);
    }
    if let Some((metal, words, action)) = leave_key {
        let place = if is_stacked {
            ABOVE
        } else if answer.is_some() {
            KEYS.right(KEY)
        } else {
            KEYS.left(KEY)
        };
        key(place, metal, words, action, scene);
    }
}

/// Get the key that ends a program, `None` if it cannot be left.
const fn leave(state: &State) -> Option<(Metal, Words, Action)> {
    let off = Some((Metal::Side, Words("Ausschalten", "Switch off"), Action::Run(Function::SwitchOff)));
    match state.function {
        Function::Cleaning
        | Function::Drink
        | Function::Filter
        | Function::NoWater
        | Function::Removal
        | Function::Rinse => Some((Metal::Stop, Words("Stopp", "Stop"), Action::Act(Act::Stop))),
        Function::Descaling | Function::Emptying => off,
        Function::SwitchOn if matches!(state.question, Some(Question::Refresh)) => off,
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

/// Draw the running program.
#[cfg_attr(not(feature = "surface"), expect(unused_variables, reason = "only the surface needs all of them"))]
pub fn running(look: &Look, now: Millis, state: &State, scene: &mut Scene) {
    #[cfg(feature = "surface")]
    let has_film = film::draw(look, now, state, scene);
    #[cfg(not(feature = "surface"))]
    let has_film = false;
    let area = column(has_film);
    let below = title(state, area, scene);
    let colour = accent(state);
    let style = Style::new(Type::State).with(colour);
    let is_ready = look.served.is_ready();
    let text = if is_ready {
        Words("Ist fertig", "Is ready")
    } else if state.step == Step::Heat && look.is_nearly_warm() {
        Words("Wird vorbereitet", "Getting ready")
    } else {
        words::step(state)
    };
    scene.paragraph(
        area.lines(below, 124.max(below.saturating_add(28))),
        style,
        Flow::Top,
        text.tell(scene.language()),
    );
    if let Some(share) = amounts(look, state, scene) {
        scene.bar(COLUMN.left(KEY).lines(226, 234), share, colour);
    }
    let is_offered = state.function == Function::Drink && state.step == Step::More;
    // The machine only finishes, and nothing can be stopped.
    let Some((metal, words, action)) = leave(state).filter(|_| is_offered || !is_ready) else { return };
    if is_offered {
        // This key also ends what follows. It has no room for the red light.
        let (kind, name) = if is_ready { (Metal::Main, Words("Fertig", "Done")) } else { (Metal::Side, words) };
        key(KEYS.left(104), kind, name, action, scene);
        round([130, KEYS.y], Sign::Plus, Action::Act(Act::More), scene);
    } else {
        key(KEYS.left(KEY), metal, words, action, scene);
    }
}

/// Draw the amount of what flows now, or the share of the program. Returns the
/// share of 1000 that it has of its whole, if that is known.
fn amounts(look: &Look, state: &State, scene: &mut Scene) -> Option<u32> {
    let language = scene.language();
    let (coffee, served, water) = look.flowed(state);
    let whole = Look::recipe(state);
    let of = Words("von ", "of ").tell(language);
    // More than the recipe has no whole.
    let share = |now: u32, most: u32| now.saturating_mul(1_000).checked_div(most).filter(|&own| own <= 1_000);
    let ml = |now: u32, most: u32| {
        (Line::new().number(now), "ml", share(now, most), Line::new().text(of).number(most).text(" ml"))
    };
    let drink = state.drink.filter(|_| state.function == Function::Drink);
    let (line, unit, part, all) = match (drink, state.step) {
        // A boiler that is hotter than its target cools down.
        (_, Step::Heat) if state.measures.target > 0 && !look.is_nearly_warm() => {
            let [now, most] = [state.measures.boiler, state.measures.target].map(|own| u32::from(own).wrapping_div(10));
            let line = Line::new().text(of).number(most).text(" °C");
            (Line::new().number(now), "°C", share(now, most).or(Some(1_000)), line)
        },
        (Some(own), Step::Milk) if let Some(all) = milk::volume(own, whole[1]) => {
            // It ends with the whole amount.
            ml(served.saturating_mul(all).checked_div(whole[1]).unwrap_or_default(), all)
        },
        (Some(_), Step::Milk) => (
            Line::new().tenths(served, language),
            "s",
            share(served, whole[1]),
            Line::new().text(of).tenths(whole[1], language).text(" s"),
        ),
        (Some(_), Step::Water) => ml(water, whole[2]),
        (Some(own), Step::More | Step::Finish) if own.extra() == Extra::Water => {
            (Line::new().number(coffee.saturating_add(water)), "ml", None, Line::new())
        },
        (Some(own), _)
            if look.served == Served::Milk
                && let Some(all) = milk::volume(own, served) =>
        {
            (Line::new().number(all), "ml", None, Line::new())
        },
        (Some(own), _) if own.has_coffee() && (coffee > 0 || state.step == Step::Brew) => ml(coffee, whole[0]),
        (Some(own), Step::More | Step::Finish) if own.extra() == Extra::Milk => milk::volume(own, served).map_or_else(
            || (Line::new().tenths(served, language), "s", None, Line::new()),
            |all| (Line::new().number(all), "ml", None, Line::new()),
        ),
        (None, _) if state.progress > 0 => {
            let percent = u32::from(state.progress);
            (Line::new().number(percent), "%", share(percent, 100), Line::new())
        },
        _ => return None,
    };
    let width = scene.text(COLUMN.lines(120, 190), Style::new(Type::Amount), line.as_str());
    let faint = Style::new(Type::Unit).with(Colour::FAINT);
    scene.text(COLUMN.lines(148, 184).without(width.saturating_add(8)).left(60), faint, unit);
    let small = Style::new(Type::Side).with(Colour::FAINT);
    if look.served.is_ready() {
        let text = if state.step == Step::More || look.served == Served::Milk || !drink.is_some_and(Drink::has_coffee) {
            Words("Guten Genuss", "Enjoy")
        } else {
            Words("Kaffeesatz wird ausgeworfen", "Throwing out the grounds")
        };
        scene.paragraph(COLUMN.lines(196, 250), small, Flow::Top, text.tell(language));
        return None;
    }
    // A program of the care has only its share.
    if part.is_some() {
        scene.text(COLUMN.lines(196, 220), small, all.as_str());
    }
    part.map(|own| look.share(state).map_or(own, |fine| fine.min(1_000)))
}

/// Draw that the power board does not answer.
pub fn silent(is_starting: bool, scene: &mut Scene) {
    message(
        if is_starting {
            Words("Verbindung wird aufgebaut", "Connecting")
        } else {
            Words("Die Leistungsplatine antwortet nicht", "The power board does not answer")
        },
        scene,
    );
}

/// Draw the standby without a time.
#[cfg(not(feature = "surface"))]
pub fn standby(now: Millis, client: &Client, scene: &mut Scene) {
    handle(scene);
    let style = Style::new(Type::State).at(Align::Middle).with(Colour::FAINT);
    let text = words::TURN_ON.tell(scene.language());
    scene.paragraph(Area::ALL.narrowed(60).lines(100, 220), style, Flow::Middle, text);
    if let Some(state) = client.state() {
        drinks::alarm(now, state, drinks::FOOT, scene);
    }
}

/// Write what the machine does. Returns the line below it.
fn title(state: &State, area: Area, scene: &mut Scene) -> u16 {
    let drink: Option<Drink> = state.drink.filter(|_| state.function == Function::Drink);
    let language = scene.language();
    let name = drink.map_or_else(
        || Line::new().text(words::function(state.function).tell(language)),
        |own| words::full(own, language),
    );
    scene.paragraph(area.lines(16, 82), Style::new(Type::Title), Flow::Top, name.as_str()).saturating_add(4)
}
