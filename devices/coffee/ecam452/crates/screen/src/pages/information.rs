//! Versions, counters and measurements.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]

use super::{BODY, head, turner};
use crate::{
    client::{Client, Peer},
    line::Line,
    scene::{Align, Colour, Scene, Style},
    screen::Look,
    words,
};
use ecam_messages::state::State;

/// Lines of a part.
const LINES: u16 = 10;

/// Counters with their numbers.
const COUNTERS: [(&str, u16, Unit); 24] = [
    ("Satzbehälter", 20, Unit::Percent),
    ("Kalk", 22, Unit::Percent),
    ("Wasserfilter verbraucht", 30, Unit::Percent),
    ("Kaffee ohne Milch", 2_000, Unit::Count),
    ("Kaffee mit Milch", 2_001, Unit::Count),
    ("Heißwasser", 2_002, Unit::Count),
    ("Milch allein", 2_003, Unit::Count),
    ("Eisgetränke", 4_000, Unit::Count),
    ("Kalt gebrüht", 8_005, Unit::Count),
    ("Entkalkungen", 1_002, Unit::Count),
    ("Wasserfilter", 1_004, Unit::Count),
    ("Reinigungen Milchbehälter", 1_010, Unit::Count),
    ("Spülungen", 1_013, Unit::Count),
    ("Reinigungen Brühgruppe", 1_014, Unit::Count),
    ("Getränke seit Entkalken fällig", 1_007, Unit::Count),
    ("Wasser gesamt", 1_003, Unit::Litres),
    ("Wasser zum Reinigen", 8_004, Unit::Litres),
    ("Gemahlener Kaffee", 8_001, Unit::Kilograms),
    ("Energie der Heizung", 8_000, Unit::KilowattHours),
    ("Betriebszeit", 8_002, Unit::Hours),
    ("Einschaltungen", 8_003, Unit::Count),
    ("Tassen Profil 1", 4_002, Unit::Count),
    ("Tassen andere Profile", 4_003, Unit::Count),
    ("Brühungen seit Reinigung", 7_026, Unit::Count),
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

/// Draw a part of the information.
pub fn draw(look: &Look, client: &Client, scene: &mut Scene) {
    head("Information", scene);
    let Some(state) = client.state() else { return };
    let counters: u16 = COUNTERS.len().saturating_cast();
    let sheets = counters.div_ceil(LINES).saturating_add(1);
    let sheet = look.sheet.min(sheets.saturating_sub(1));
    if let Some(part) = sheet.checked_sub(1) {
        let rows = COUNTERS.into_iter().skip(part.saturating_mul(LINES).into());
        for (number, (name, counter, unit)) in (0..LINES).zip(rows) {
            row(number, name, &value(client.store().get(counter), unit), scene);
        }
    } else {
        for (number, (name, text)) in (0..).zip(machine(client, state)) {
            row(number, name, &text, scene);
        }
    }
    _ = turner(sheet, sheets, scene);
}

/// Get the versions and measurements.
fn machine(client: &Client, state: &State) -> [(&'static str, Line); 10] {
    let firmware = if let Peer::Known(greeting) = client.peer() { greeting.firmware } else { [0; 3] };
    let measures = state.measures;
    let [damaged, lost] = measures.losses;
    let fault = client.store().get(60).unwrap_or_default();
    [
        ("Display", Line::new().text(env!("CARGO_PKG_VERSION"))),
        ("Leistungsplatine", Line::new().version(firmware)),
        ("Letzter Fehler", Line::new().text(words::fault(fault.saturating_cast()))),
        ("Temperatur der Heizung", Line::new().tenths(measures.boiler.into()).text(" °C")),
        ("Leistung der Heizung", Line::new().number(measures.heater.into()).text(" %")),
        (
            "Netz",
            Line::new().number(measures.voltage.into()).text(" V, ").number(measures.frequency.into()).text(" Hz"),
        ),
        ("Durchfluss", Line::new().tenths(measures.flow.into()).text(" ml/s")),
        ("Ausschalten in", Line::new().number(measures.until_off.div_ceil(60).into()).text(" min")),
        ("Gestörte Blöcke Display", Line::new().number(damaged.into())),
        ("Gestörte Pakete Funkmodul", Line::new().number(lost.into())),
    ]
}

/// Draw a line.
fn row(number: u16, name: &str, text: &Line, scene: &mut Scene) {
    let area = BODY.lines(0, 250).row(number, LINES, 1).narrowed(8);
    scene.text(area, Style::SMALL.with(Colour::FAINT), name);
    scene.text(area, Style::SMALL.at(Align::Right), text.as_str());
}

/// Get a counter with its unit.
fn value(counter: Option<u32>, unit: Unit) -> Line {
    let Some(number) = counter else { return Line::new().text("–") };
    // nonzero: constants.
    match unit {
        Unit::Count => Line::new().number(number),
        Unit::Hours => Line::new().number(number.wrapping_div(60)).text(" h"),
        Unit::Kilograms => Line::new().tenths(number.wrapping_div(1_000)).text(" kg"),
        Unit::KilowattHours => Line::new().tenths(number.wrapping_div(100)).text(" kWh"),
        Unit::Litres => Line::new().tenths(number.wrapping_div(250)).text(" l"),
        Unit::Percent => Line::new().number(number).text(" %"),
    }
}
