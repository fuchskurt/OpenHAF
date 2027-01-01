//! Versions, counters and measurements.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{KEYS, key, list, title};
use crate::{
    action::Action,
    client::{Client, Peer},
    font::Type,
    line::Line,
    roll::Reach,
    scene::{Align, Colour, Metal, Scene, Style},
    screen::Look,
    words::{self, Words},
};
use ecam_display::trial::Program;
use ecam_messages::state::State;
use ecam_talk::news::{Item, Stage};

/// Height of a line.
const LINE: u16 = 26;
/// Lines before the counters.
const FIRST: u16 = 17;

/// Counters with their numbers.
const COUNTERS: [(Words, u16, Unit); 24] = [
    (Words("Satzbehälter", "Grounds container"), 20, Unit::Percent),
    (Words("Kalk", "Limescale"), 22, Unit::Percent),
    (Words("Wasserfilter verbraucht", "Water filter used"), 30, Unit::Percent),
    (Words("Kaffee ohne Milch", "Coffee without milk"), 2_000, Unit::Count),
    (Words("Kaffee mit Milch", "Coffee with milk"), 2_001, Unit::Count),
    (Words("Heißwasser", "Hot water"), 2_002, Unit::Count),
    (Words("Milch allein", "Milk alone"), 2_003, Unit::Count),
    (Words("Eisgetränke", "Iced drinks"), 4_000, Unit::Count),
    (Words("Kalt gebrüht", "Cold brews"), 8_005, Unit::Count),
    (Words("Entkalkungen", "Descalings"), 1_002, Unit::Count),
    (Words("Wasserfilter", "Water filters"), 1_004, Unit::Count),
    (Words("Reinigungen Milchbehälter", "Milk container cleanings"), 1_010, Unit::Count),
    (Words("Spülungen", "Rinses"), 1_013, Unit::Count),
    (Words("Reinigungen Brühgruppe", "Brew unit cleanings"), 1_014, Unit::Count),
    (Words("Getränke seit Entkalken fällig", "Drinks since descaling due"), 1_007, Unit::Count),
    (Words("Wasser gesamt", "Water in total"), 1_003, Unit::Litres),
    (Words("Wasser zum Reinigen", "Water for cleaning"), 8_004, Unit::Litres),
    (Words("Gemahlener Kaffee", "Ground coffee"), 8_001, Unit::Kilograms),
    (Words("Energie der Heizung", "Energy of the heater"), 8_000, Unit::KilowattHours),
    (Words("Betriebszeit", "Operating time"), 8_002, Unit::Hours),
    (Words("Einschaltungen", "Times switched on"), 8_003, Unit::Count),
    (Words("Tassen Profil 1", "Cups of profile 1"), 4_002, Unit::Count),
    (Words("Tassen andere Profile", "Cups of other profiles"), 4_003, Unit::Count),
    (Words("Brühungen seit Reinigung", "Brews since cleaning"), 7_026, Unit::Count),
];

/// How a counter is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Unit {
    /// As it is.
    Count,
    /// Minutes as hours.
    Hours,
    /// 0.1 g as 0.1 kg.
    Kilograms,
    /// Wh as 0.1 kWh.
    KilowattHours,
    /// Pulses of the flow meter with a mean of 0.4 ml as 0.1 l.
    Litres,
    /// Percent.
    Percent,
}

/// Whether new pictures wait for a restart.
fn has_new_pictures(client: &Client) -> bool { client.is_ready_to_renew() }

/// Draw the information.
pub fn draw(look: &Look, client: &Client, scene: &mut Scene) {
    if let Some(state) = client.state() {
        for (number, (name, text)) in (0..).zip(machine(client, state, scene)) {
            row(number, look, name, &text, scene);
        }
        for (number, (name, counter, unit)) in (FIRST..).zip(COUNTERS) {
            let text = value(client.store().get(counter), unit, scene);
            row(number, look, name, &text, scene);
        }
    }
    list::finish(reach(client), look.at, scene);
    title(words::INFORMATION, scene);
    if has_new_pictures(client) {
        let words = Words("Neue Bilder zeigen", "Show new pictures");
        key(KEYS.right(250), Metal::Main, words, Action::Renew, scene);
    }
}

/// Get the room of the information.
pub fn reach(client: &Client) -> Reach {
    let counters: u16 = COUNTERS.len().saturating_cast();
    let more = if has_new_pictures(client) { 3 } else { 0 };
    list::reach(FIRST.saturating_add(counters).saturating_add(more), LINE)
}

/// Get the versions and measurements.
fn machine(client: &Client, state: &State, scene: &Scene) -> [(Words, Line); 17] {
    let language = scene.language();
    let measures = state.measures;
    let vitals = client.vitals();
    let news = client.news();
    let [damaged, lost] = measures.losses;
    let firmware = if let Peer::Known(greeting) = client.peer() { Some(greeting.firmware) } else { None };
    let fault = words::fault(client.store().get(60).unwrap_or_default().saturating_cast()).tell(language);
    let none = Line::new().text("–");
    let program = match vitals.program {
        Program::Fast => Words("Oberfläche, 272 MHz", "Surface, 280 MHz"),
        Program::Plain => Words("einfach, 64 MHz", "plain, 64 MHz"),
        Program::Steady if vitals.needs_plug => Words("64 MHz, Stecker einmal ziehen", "64 MHz, pull the plug once"),
        Program::Steady => Words("Oberfläche, 64 MHz", "Surface, 64 MHz"),
    };
    let frame = vitals.frame.map_or(none, |time| {
        Line::new().tenths(time.into(), language).text(" ms, ").number(vitals.rate.into()).text("/s")
    });
    let mains = Line::new().number(measures.voltage.into()).text(" V, ").number(measures.frequency.into()).text(" Hz");
    [
        (Words("Display", "Display"), version(Some(client.version()), &news.display)),
        (Words("Leistungsplatine", "Power board"), version(firmware, &news.power)),
        (Words("Funkmodul", "Radio module"), version(news.module.running, &news.module)),
        (Words("Bilder", "Pictures"), version(vitals.pictures, &news.pictures)),
        (Words("Programm des Displays", "Program of the display"), Line::new().text(program.tell(language))),
        (Words("Zeit für ein Bild", "Time of a picture"), frame),
        (
            Words("Temperatur des Displays", "Temperature of the display"),
            vitals.heat.map_or(none, |heat| Line::new().number(heat.into()).text(" °C")),
        ),
        (Words("Letzter Fehler", "Last fault"), Line::new().text(fault)),
        (
            Words("Temperatur der Heizung", "Temperature of the heater"),
            Line::new().tenths(measures.boiler.into(), language).text(" °C"),
        ),
        (Words("Leistung der Heizung", "Power of the heater"), Line::new().number(measures.heater.into()).text(" %")),
        (Words("Netz", "Mains"), mains),
        (Words("Durchfluss", "Flow"), Line::new().tenths(measures.flow.into(), language).text(" ml/s")),
        (Words("Kaffeedicke", "Coffee thickness"), Line::new().number(measures.thickness.into())),
        (
            Words("Ausschalten in", "Switches off in"),
            Line::new().number(measures.until_off.div_ceil(60).into()).text(" min"),
        ),
        (Words("Gestörte Blöcke Display", "Damaged blocks, display"), Line::new().number(damaged.into())),
        (Words("Gestörte Pakete Funkmodul", "Damaged packets, radio module"), Line::new().number(lost.into())),
        (Words::NONE, Line::new()),
    ]
}

/// Draw a line.
fn row(number: u16, look: &Look, name: Words, text: &Line, scene: &mut Scene) {
    let Some(area) = list::line(number, LINE, look.at, scene) else { return };
    let width = scene.text(area, Style::new(Type::Tile).at(Align::Right), text.as_str());
    let free = area.left(area.width.saturating_sub(width).saturating_sub(10));
    scene.text(free, Style::new(Type::Tile).with(Colour::FAINT), name.tell(scene.language()));
}

/// Get a counter with its unit.
fn value(counter: Option<u32>, unit: Unit, scene: &Scene) -> Line {
    let language = scene.language();
    let Some(number) = counter else { return Line::new().text("–") };
    // nonzero: constants.
    match unit {
        Unit::Count => Line::new().number(number),
        Unit::Hours => Line::new().number(number.wrapping_div(60)).text(" h"),
        Unit::Kilograms => Line::new().tenths(number.wrapping_div(1_000), language).text(" kg"),
        Unit::KilowattHours => Line::new().tenths(number.wrapping_div(100), language).text(" kWh"),
        Unit::Litres => Line::new().tenths(number.wrapping_div(250), language).text(" l"),
        Unit::Percent => Line::new().number(number).text(" %"),
    }
}

/// Get a version with the one that waits.
fn version(running: Option<[u8; 3]>, item: &Item) -> Line {
    let own = running.map_or_else(|| Line::new().text("–"), |known| Line::new().version(known));
    match (item.stage, item.offered) {
        (Stage::Waiting, Some(offered)) => own.text(" > ").version(offered),
        _ => own,
    }
}
