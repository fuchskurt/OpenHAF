//! Care, drinks, consumption, boards and measurements, one view beside the
//! other.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{drinks, key, title};
use crate::{
    action::{Action, Chore, Page},
    client::{Client, Peer},
    draw::{
        face::{Disc, Icon},
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
        symbol::Sign,
    },
    input::roll::{Axis, Reach},
    screen::Look,
    words::{self, Words},
};
use ecam_display::trial::Program;
use ecam_messages::{
    recipe::Profile,
    setting::{Language, TANK},
    state::{Function, State},
};
use ecam_model::{settings::Contents, time::Millis, view::Alarm};
use ecam_talk::news::{Item, Stage};
#[cfg(feature = "surface")]
use {
    crate::{draw::scene::centred, films::vessel, screen::FILLING},
    ecam_messages::drink::Drink,
    ecam_pictures::{
        layer::{Layer, Paint},
        part::Size,
    },
};

/// Room of the views.
pub const REACH: Reach = Reach { axis: Axis::Across, most: 2_400, step: Area::ALL.width };

/// Part of the display with a view.
const VIEW: Area = Area::ALL.narrowed(18).lines(52, 292);

/// Part of the display with the rings, which are wider.
const GAUGES: Area = Area::ALL.narrowed(12).lines(52, 292);

/// Value of a part that is missing.
const MISSING: Words = Words("fehlt", "missing");

/// View of the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    /// Boards and pictures with their versions.
    Boards,
    /// What the care needs soon.
    Care,
    /// Cleanings so far.
    Cleaning,
    /// Water, energy and coffee.
    Consumption,
    /// Cups.
    Drinks,
    /// Measurements.
    Measurements,
}

impl View {
    /// All of them in their order.
    const ALL: [Self; 6] =
        [Self::Care, Self::Drinks, Self::Consumption, Self::Cleaning, Self::Boards, Self::Measurements];

    /// Get its name.
    const fn words(self) -> Words {
        match self {
            Self::Boards => Words("Platinen", "Boards"),
            Self::Care => words::CARE,
            Self::Cleaning => Words("Reinigungen", "Cleanings"),
            Self::Consumption => Words("Verbrauch", "Consumption"),
            Self::Drinks => Words("Getränke", "Drinks"),
            Self::Measurements => Words("Messwerte", "Measurements"),
        }
    }
}

/// Something that the care watches.
struct Gauge {
    /// Page that it opens.
    goal:   Page,
    /// Whether the user has to do something.
    is_due: bool,
    /// Name.
    name:   Words,
    /// What the value means.
    note:   Line,
    /// Share of 1000 that is left, which its ring shows. `None` if nobody knows
    /// it.
    share:  Option<u32>,
    /// Symbol.
    symbol: Disc,
    /// Value.
    value:  Line,
}

/// Draw the information.
pub fn draw(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    title(words::INFORMATION, scene);
    let width = i32::from(Area::ALL.width);
    let middle = look.at.saturating_add(width.wrapping_shr(1)).checked_div(width).unwrap_or_default();
    for (number, view) in (0_i32..).zip(View::ALL) {
        if number == middle {
            let style = Style::new(Type::State).at(Align::Right).with(Colour::AMBER);
            scene.text(Area::ALL.without(230).left(232).lines(0, 52), style, view.words().tell(scene.language()));
        }
        let shift = number.saturating_mul(width).saturating_sub(look.at);
        if shift.saturating_abs() >= width {
            continue;
        }
        scene.move_by([shift.saturating_cast(), 0]);
        if let Some(state) = client.state() {
            match view {
                View::Boards => boards(client, state, scene),
                View::Care => care(filled(look, now), client, state, scene),
                View::Cleaning => cleaning(client, scene),
                View::Consumption => consumption(client, state, scene),
                View::Drinks => cups(client, scene),
                View::Measurements => measurements(client, state, scene),
            }
        }
    }
    scene.move_by([0; 2]);
    drinks::dots(drinks::FOOT, [View::ALL.len().saturating_cast(), middle.saturating_cast()], Colour::AMBER, scene);
}

/// Get the share of 1000 that the rings have of their whole value: they fill
/// when the page comes, and come to rest softly.
#[cfg(feature = "surface")]
fn filled(look: &Look, now: Millis) -> u32 {
    let rest = u64::from(FILLING.saturating_sub(now.since(look.begun).min(FILLING)));
    let whole = u64::from(FILLING);
    let left = rest.saturating_pow(3).saturating_mul(1_000).checked_div(whole.saturating_pow(3)).unwrap_or_default();
    1_000_u64.saturating_sub(left).saturating_cast()
}

/// Plain pages have no movement.
#[cfg(not(feature = "surface"))]
const fn filled(_look: &Look, _now: Millis) -> u32 { 1_000 }

/// Draw what the care needs soon. `filled` is the share of 1000 that the rings
/// have of their value.
fn care(filled: u32, client: &Client, state: &State, scene: &mut Scene) {
    let language = scene.language();
    for (number, gauge) in (0_u16..).zip([
        lime(client, state, language),
        filter(client, state, language),
        grounds(client, state, language),
        tank(client, state, language),
    ]) {
        // nonzero: a constant.
        let cell = GAUGES.row(number.wrapping_div(2), 2, 0).column(number.wrapping_rem(2), 2, 0);
        let usual = if gauge.is_due { Colour::AMBER } else { Colour::TEXT };
        let colour = scene.touch(cell, Action::Go(gauge.goal), usual);
        let share = gauge.share.map(|own| own.min(1_000).saturating_mul(filled).wrapping_div(1_000));
        let has_ring = scene.gauge(cell.left(110), gauge.symbol, share, colour != usual);
        let text = if has_ring { cell.without(118).left(105) } else { cell.narrowed(6) };
        scene.text(text.lines(12, 46), Style::new(Type::Name).with(colour), gauge.value.as_str());
        scene.text(text.lines(46, 68), Style::new(Type::Tile), gauge.name.tell(language));
        if !has_ring {
            scene.bar(text.lines(70, 76), share.unwrap_or_default(), Colour::AMBER);
        }
        let note = Style::new(Type::Fine).with(if gauge.is_due { Colour::AMBER } else { Colour::FAINT });
        scene.paragraph(text.lines(if has_ring { 68 } else { 80 }, 118), note, Flow::Top, gauge.note.as_str());
    }
}

/// Get the water until the next descaling.
fn lime(client: &Client, state: &State, language: Language) -> Gauge {
    let drinks = client.store().get(1_007).unwrap_or_default();
    let is_due = state.alarms.contains(Alarm::Descale);
    let note = if drinks > 0 {
        Line::new()
            .text(Words("fällig seit ", "due for ").tell(language))
            .number(drinks)
            .text(if drinks == 1 { Words(" Getränk", " drink") } else { Words(" Getränken", " drinks") }.tell(language))
    } else {
        let text =
            if is_due { Words("jetzt fällig", "due now") } else { Words("bis zur nächsten", "until the next one") };
        Line::new().text(text.tell(language))
    };
    let (value, share) = left(client.store().get(22));
    Gauge {
        goal: Page::Ask(Function::Descaling),
        is_due,
        name: Words("Entkalkung", "Descaling"),
        note,
        share,
        symbol: Disc::Descale,
        value,
    }
}

/// Get the water filter.
fn filter(client: &Client, state: &State, language: Language) -> Gauge {
    let is_due = state.alarms.contains(Alarm::Filter);
    let (note, (value, share)) = if client.has_filter() {
        let note = if is_due { Words("jetzt wechseln", "change it now") } else { Words("übrig", "left") };
        (note, left(client.store().get(30)))
    } else {
        (Words("keiner eingesetzt", "none in use"), (none(), Some(0)))
    };
    Gauge {
        goal: Page::Ask(Function::Filter),
        is_due,
        name: Words("Wasserfilter", "Water filter"),
        note: Line::new().text(note.tell(language)),
        share,
        symbol: Disc::Filter,
        value,
    }
}

/// Get the grounds container.
fn grounds(client: &Client, state: &State, language: Language) -> Gauge {
    let is_missing = !state.switches.has_container;
    let is_full = state.alarms.contains(Alarm::GroundsFull);
    let note = match client.store().get(21) {
        _ if is_missing => Line::new().text(Words("Behälter einsetzen", "insert the container").tell(language)),
        _ if is_full => Line::new().text(Words("jetzt leeren", "empty it now").tell(language)),
        Some(1) => Line::new().text(Words("Platz für 1 Portion", "room for 1 portion").tell(language)),
        Some(rest) => Line::new()
            .text(Words("Platz für ", "room for ").tell(language))
            .number(rest)
            .text(Words(" Portionen", " portions").tell(language)),
        None => Line::new(),
    };
    let (value, share) =
        if is_missing { (Line::new().text(MISSING.tell(language)), Some(0)) } else { left(client.store().get(20)) };
    Gauge {
        goal: Page::Chore(Chore::Grounds),
        is_due: is_missing || is_full,
        name: Words("Satzbehälter", "Grounds"),
        note,
        share,
        symbol: Disc::Grounds,
        value,
    }
}

/// Get the water tank. Between its two levels the water is only known after the
/// tank was full.
fn tank(client: &Client, state: &State, language: Language) -> Gauge {
    let switches = state.switches;
    let text = |words: Words| Line::new().text(words.tell(language));
    let (value, note, share) = if !switches.has_tank {
        (text(MISSING), Words("Tank einsetzen", "insert the tank"), Some(0))
    } else if switches.is_water_low {
        (text(Words("niedrig", "low")), Words("jetzt füllen", "fill it now"), Some(0))
    } else if switches.is_tank_full {
        (text(Words("voll", "full")), Words::NONE, Some(1_000))
    } else if state.measures.left > 0 {
        let learned = client.store().get(TANK).map(|own| Contents::from_parameter(own.saturating_cast()));
        let usable = |own: u16| u32::from(own.saturating_sub(Contents::RESERVE.get()));
        let (rest, whole) = (usable(state.measures.left), usable(learned.unwrap_or_default().mean().get()));
        let share = rest.saturating_mul(1_000).checked_div(whole);
        let amount = Line::new().tenths(rest.wrapping_div(100), language).text(" l");
        (amount, Words("bis zum Nachfüllen", "until the refill"), share)
    } else {
        (text(Words("genug", "enough")), Words("Menge nach dem Füllen", "amount after a refill"), None)
    };
    Gauge {
        goal: Page::Chore(Chore::Tank),
        is_due: !switches.has_tank || switches.is_water_low,
        name: Words("Wassertank", "Water tank"),
        note: text(note),
        share,
        symbol: Disc::Tank,
        value,
    }
}

/// Get what a `used` value in percent leaves, with its share of 1000.
fn left(used: Option<u32>) -> (Line, Option<u32>) {
    let rest = used.map(|own| 100_u32.saturating_sub(own));
    (rest.map_or_else(none, |own| Line::new().number(own).text(" %")), rest.map(|own| own.saturating_mul(10)))
}

/// Draw the cups that were made.
fn cups(client: &Client, scene: &mut Scene) {
    let language = scene.language();
    let mut top = 30;
    for (number, drink) in (0_u16..).zip([3, 8, 17, 16]) {
        if picture(VIEW.column(number, 4, 0), drink, scene) {
            top = 112;
        }
    }
    for (number, (name, counter)) in (0_u16..).zip([
        (Words("Ohne Milch", "No milk"), 2_000),
        (Words("Mit Milch", "With milk"), 2_001),
        (Words("Heißwasser", "Hot water"), 2_002),
        (Words("Nur Milch", "Milk alone"), 2_003),
    ]) {
        let area = VIEW.column(number, 4, 4);
        let style = Style::new(Type::Name).at(Align::Middle);
        let small = Style::new(Type::Tile).at(Align::Middle).with(Colour::FAINT);
        scene.text(area.lines(top, top.saturating_add(34)), style, count(client, counter).as_str());
        scene.text(area.lines(top.saturating_add(34), top.saturating_add(58)), small, name.tell(language));
    }
    rule(VIEW.lines(182, 183), scene);
    let first = drinks::name(client, Profile::default(), scene);
    let names = [
        Words("auf Eis", "iced").tell(language),
        Words("kalt gebrüht", "cold brewed").tell(language),
        first.as_str(),
        Words("andere", "others").tell(language),
    ];
    for (number, (name, counter)) in (0_u16..).zip(names.into_iter().zip([4_000, 8_005, 4_002, 4_003])) {
        small(VIEW.column(number, 4, 4).lines(190, 240), &count(client, counter), name, scene);
    }
}

/// Draw the small picture of a drink. Returns whether it is there.
#[cfg(feature = "surface")]
fn picture(area: Area, number: u8, scene: &mut Scene) -> bool {
    let own = centred(area.lines(2, 112), [120, 110]);
    Drink::new(number).and_then(|drink| vessel::part(drink, Size::Tile)).is_some_and(|part| {
        let place = [own.x, own.y].map(u16::saturating_cast);
        scene.picture(Layer { alpha: u8::MAX, frame: 0, paint: Paint::Own(u8::MAX), part, place, window: None })
    })
}

/// Plain pages have no picture.
#[cfg(not(feature = "surface"))]
const fn picture(_area: Area, _number: u8, _scene: &Scene) -> bool { false }

/// Draw the water, the energy and the coffee in total.
fn consumption(client: &Client, state: &State, scene: &mut Scene) {
    let language = scene.language();
    let store = client.store();
    let litres = |counter| store.get(counter).map(|pulses| pulses.wrapping_div(250));
    let (water, cleaning) = (litres(1_003), litres(8_004));
    let share = cleaning.unwrap_or_default().saturating_mul(1_000).checked_div(water.unwrap_or_default());
    let part = tenths(cleaning, language).text(Words(" l zum Reinigen", " l for cleaning").tell(language));
    total(
        0,
        Icon::Water,
        Words("Wasser", "Water"),
        [&tenths(water, language), &Line::new().text("l")],
        share.unwrap_or_default(),
        &part,
        scene,
    );
    let heater = u32::from(state.measures.heater);
    let now = Line::new().text(Words("Heizung jetzt ", "Heater now ").tell(language)).number(heater).text(" %");
    let energy = tenths(store.get(8_000).map(|own| own.wrapping_div(100)), language);
    total(
        1,
        Icon::Energy,
        Words("Energie der Heizung", "Energy of the heater"),
        [&energy, &Line::new().text("kWh")],
        heater.saturating_mul(10),
        &now,
        scene,
    );
    rule(VIEW.lines(172, 173), scene);
    let coffee = tenths(store.get(8_001).map(|own| own.wrapping_div(1_000)), language).text(" kg");
    let hours = store.get(8_002).map_or_else(none, |own| Line::new().number(own.wrapping_div(60)).text(" h"));
    for (number, (value, name)) in (0_u16..).zip([
        (coffee, Words("Kaffeebohnen", "Coffee beans")),
        (hours, Words("Betriebszeit", "Operating time")),
        (count(client, 8_003), Words("eingeschaltet", "switched on")),
    ]) {
        small(VIEW.column(number, 3, 4).lines(182, 234), &value, name.tell(language), scene);
    }
}

/// Draw a large amount with its unit, and a share of 1000 with its words below.
fn total(number: u16, icon: Icon, name: Words, [amount, unit]: [&Line; 2], share: u32, note: &Line, scene: &mut Scene) {
    let area = VIEW.column(number, 2, 24);
    let begin = if scene.icon(area.left(28).lines(4, 32), icon, Colour::AMBER) { 36 } else { 0 };
    scene.text(
        area.without(begin).lines(4, 32),
        Style::new(Type::Tile).with(Colour::FAINT),
        name.tell(scene.language()),
    );
    let width = scene.text(area.lines(36, 92), Style::new(Type::Total), amount.as_str());
    // Both stand on the same line.
    let [large, usual] = [Type::Total, Type::Unit].map(|kind| scene.font(kind).height());
    // nonzero: a constant.
    let down = large.saturating_sub(usual).wrapping_div(3);
    let rest = area.without(width.saturating_add(8)).lines(down.saturating_add(36), down.saturating_add(92));
    scene.text(rest, Style::new(Type::Unit).with(Colour::FAINT), unit.as_str());
    scene.bar(area.lines(104, 112), share, Colour::AMBER);
    scene.text(area.lines(122, 146), Style::new(Type::Tile).with(Colour::FAINT), note.as_str());
}

/// Draw the cleanings so far.
fn cleaning(client: &Client, scene: &mut Scene) {
    let language = scene.language();
    for (number, (icon, name, counter)) in (0_u16..).zip([
        (Icon::Water, Words("Spülungen", "Rinses"), 1_013),
        (Icon::Descale, Words("Entkalkungen", "Descalings"), 1_002),
        (Icon::Milk, Words("Milchbehälter", "Milk container"), 1_010),
        (Icon::Filter, Words("Wasserfilter", "Water filters"), 1_004),
        (Icon::Unit, Words("Brühgruppe", "Brew unit"), 1_014),
        (Icon::Bean, Words("Brühungen seitdem", "Brews since then"), 7_026),
    ]) {
        figure(VIEW.lines(2, 236), number, icon, &count(client, counter), name.tell(language), scene);
    }
}

/// Draw the measurements and the last fault.
fn measurements(client: &Client, state: &State, scene: &mut Scene) {
    let language = scene.language();
    let measures = state.measures;
    let heat = client.vitals().heat.map_or_else(none, |own| Line::new().number(own.into()).text(" °C"));
    let mains =
        Line::new().text(Words("Netz, ", "Mains, ").tell(language)).number(measures.frequency.into()).text(" Hz");
    for (number, (icon, value, name)) in (0_u16..).zip([
        (
            Icon::Temperature,
            Line::new().tenths(measures.boiler.into(), language).text(" °C"),
            Words("Heizung", "Heater").tell(language),
        ),
        (Icon::Energy, Line::new().number(measures.voltage.into()).text(" V"), mains.as_str()),
        (
            Icon::Water,
            Line::new().tenths(measures.flow.into(), language).text(" ml/s"),
            Words("Durchfluss", "Flow").tell(language),
        ),
        (
            Icon::Bean,
            Line::new().number(measures.thickness.into()),
            Words("Kaffeedicke", "Coffee thickness").tell(language),
        ),
        (
            Icon::Power,
            Line::new().number(measures.until_off.div_ceil(60).into()).text(" min"),
            Words("bis zum Ausschalten", "until switching off").tell(language),
        ),
        (Icon::Display, heat, Words("Display", "Display").tell(language)),
    ]) {
        figure(VIEW.lines(0, 192), number, icon, &value, name, scene);
    }
    rule(VIEW.lines(196, 197), scene);
    let line = VIEW.lines(200, 238);
    let name = Words("Letzter Fehler", "Last fault").tell(language);
    let fault = words::fault(client.store().get(60).unwrap_or_default().saturating_cast()).tell(language);
    scene.sign(line.left(28), Sign::Warning, Colour::PALE);
    let width = scene.text(line.without(40), Style::new(Type::Tile).with(Colour::FAINT), name);
    let rest = line.without(width.saturating_add(52));
    scene.text(rest, Style::new(Type::Tile).at(Align::Right), fault);
}

/// Draw the boards and the pictures with their versions.
fn boards(client: &Client, state: &State, scene: &mut Scene) {
    let language = scene.language();
    let (vitals, news) = (client.vitals(), client.news());
    let [damaged, lost] = state.measures.losses;
    let power = if let Peer::Known(greeting) = client.peer() { Some(greeting.firmware) } else { None };
    let program = match vitals.program {
        Program::Fast => Words("Oberfläche, 272 MHz", "Surface, 272 MHz"),
        Program::Plain => Words("einfach, 64 MHz", "plain, 64 MHz"),
        Program::Steady if vitals.needs_plug => Words("64 MHz, Stecker einmal ziehen", "64 MHz, pull the plug once"),
        Program::Steady => Words("Oberfläche, 64 MHz", "Surface, 64 MHz"),
    };
    let losses = |words: Words, number: u16| Line::new().number(number.into()).text(words.tell(language));
    let frame = vitals.frame.map_or_else(none, |time| {
        let own = Line::new().tenths(time.into(), language).text(" ms, ");
        own.number(vitals.rate.into()).text(Words(" Bilder je s", " pictures per s").tell(language))
    });
    let has_key = client.is_ready_to_renew();
    let height = if has_key { 45 } else { 58 };
    for (number, (icon, name, running, item, note)) in (0_u16..).zip([
        (
            Icon::Board,
            Words("Leistungsplatine", "Power board"),
            power,
            &news.power,
            losses(Words(" gestörte Blöcke", " damaged blocks"), damaged),
        ),
        (
            Icon::Display,
            Words("Display", "Display"),
            Some(client.version()),
            &news.display,
            Line::new().text(program.tell(language)),
        ),
        (
            Icon::Module,
            Words("Funkmodul", "Radio module"),
            news.module.running,
            &news.module,
            losses(Words(" gestörte Pakete", " damaged packets"), lost),
        ),
        (Icon::Pictures, Words("Bilder", "Pictures"), vitals.pictures, &news.pictures, frame),
    ]) {
        let top = number.saturating_mul(height);
        let area = VIEW.lines(top, top.saturating_add(height));
        let text = if scene.badge(area.left(44), icon) { area.without(56) } else { area };
        // nonzero: a constant.
        let middle = height.wrapping_div(2);
        let (upper, lower) =
            (text.lines(middle.saturating_sub(23), middle), text.lines(middle, middle.saturating_add(20)));
        scene.text(upper.left(250), Style::new(Type::State), name.tell(language));
        scene.text(lower.left(250), Style::new(Type::Fine).with(Colour::FAINT), note.as_str());
        let own = running.map_or_else(none, |known| Line::new().version(known));
        let right = Style::new(Type::Key).at(Align::Right);
        if let Some(offered) = waiting(item) {
            scene.text(upper.right(130), right, own.as_str());
            let line = Line::new().version(offered).text(Words(" wartet", " waits").tell(language));
            scene.text(lower.right(130), Style::new(Type::Fine).at(Align::Right).with(Colour::AMBER), line.as_str());
        } else {
            scene.text(text.right(130), right, own.as_str());
        }
    }
    if has_key {
        let words = Words("Neue Bilder zeigen", "Show new pictures");
        key(VIEW.lines(184, 238).left(280), Metal::Main, words, Action::Renew, scene);
    }
}

/// Get the version that waits.
fn waiting(item: &Item) -> Option<[u8; 3]> { item.offered.filter(|_| item.stage == Stage::Waiting) }

/// Draw one of six values in three rows, with a symbol and its name.
fn figure(view: Area, number: u16, icon: Icon, value: &Line, name: &str, scene: &mut Scene) {
    // nonzero: constants.
    let cell = view.row(number.wrapping_div(2), 3, 0).column(number.wrapping_rem(2), 2, 12);
    let text = if scene.badge(cell.left(44), icon) { cell.without(56) } else { cell };
    let middle = cell.height.wrapping_div(2);
    scene.text(text.lines(middle.saturating_sub(30), middle.saturating_add(4)), Style::new(Type::Name), value.as_str());
    let below = text.lines(middle.saturating_add(4), middle.saturating_add(26));
    scene.text(below, Style::new(Type::Tile).with(Colour::FAINT), name);
}

/// Draw a value with its name below it in the middle.
fn small(area: Area, value: &Line, name: &str, scene: &mut Scene) {
    let style = Style::new(Type::Key).at(Align::Middle);
    scene.text(area.lines(0, 28), style, value.as_str());
    scene.text(area.lines(28, 50), Style::new(Type::Fine).at(Align::Middle).with(Colour::FAINT), name);
}

/// Draw a thin line.
fn rule(area: Area, scene: &mut Scene) { scene.fill(area, Colour::GROOVE); }

/// Get the text of a value that is not known.
fn none() -> Line { Line::new().text("–") }

/// Get a counter.
fn count(client: &Client, counter: u16) -> Line {
    client.store().get(counter).map_or_else(none, |own| Line::new().number(own))
}

/// Get a number of tenths.
fn tenths(number: Option<u32>, language: Language) -> Line {
    number.map_or_else(none, |own| Line::new().tenths(own, language))
}
