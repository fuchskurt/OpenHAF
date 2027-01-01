//! German words for what the power board tells.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]

use crate::{client::Failure, symbol::Picture};
use ecam_messages::{
    drink::{Drink, Extra, Page as Deck},
    recipe::{Shift, Size, Strength},
    request::{Outcome, Request},
    setting::{AutoOff, Hardness, Radio, Temperature},
    state::{Function, State, Step},
};
use ecam_model::{
    observation::Accessory,
    view::{Alarm, Alarms, Question},
};

/// Drinks for several cups.
const POTS: [u8; 2] = [7, 30];
/// What the cleaning of the milk container needs.
const CLEANING: &str = "Milchbehälter einsetzen und Regler auf Clean drehen";
/// What most programs for the care need.
pub const SPOUT: &str = "Wasserauslauf einsetzen";
/// What a machine without its tank needs.
const TANK_OUT: &str = "Wassertank einsetzen";
/// What a machine without its grounds container needs.
const CONTAINER_OUT: &str = "Satzbehälter einsetzen";
/// Code of a tank that is full and empty.
pub const TANK: u8 = 0x41;
/// What the user has to do then.
pub const TORN: &str = "Wassertank herausnehmen und wieder einsetzen";
/// First iced drink to go.
const FIRST_ICED: u8 = 40;

/// Alarms in the order of their weight, each with a short text and what the
/// user has to do.
const ALARMS: [(Alarm, &str, &str); 17] = [
    (Alarm::BoilerSensor, "Heizung gestört", "Netzstecker ziehen und die Maschine prüfen lassen"),
    (Alarm::Service, "Störung", "Maschine aus- und wieder einschalten"),
    (Alarm::TankMissing, "Wassertank fehlt", "Wassertank einsetzen"),
    (Alarm::WaterLow, "Wassertank füllen", "Frisches Wasser in den Tank füllen"),
    (Alarm::GroundsFull, "Satzbehälter leeren", "Satzbehälter leeren und 10 s draußen lassen"),
    (Alarm::BrewUnitMissing, "Brühgruppe fehlt", "Brühgruppe einsetzen"),
    (Alarm::BrewUnit, "Brühgruppe klemmt", "Brühgruppe herausnehmen, reinigen und einsetzen"),
    (Alarm::WaterCircuit, "Kein Wasser fließt", "Wassertank prüfen und fest einsetzen"),
    (Alarm::Waiting, "Bohnen nachfüllen", "Bohnen nachfüllen und bestätigen"),
    (Alarm::BeansEmpty, "Nur noch wenige Bohnen", "Bohnen nachfüllen"),
    (Alarm::TooFine, "Mahlgrad zu fein", "Mühle eine Stufe gröber stellen, während sie mahlt"),
    (Alarm::TooMuchCoffee, "Zu viel Kaffeepulver", "Weniger Kaffeepulver nehmen"),
    (Alarm::MilkDirty, "Milchbehälter reinigen", "Regler auf Clean drehen und die Reinigung starten"),
    (Alarm::Descale, "Entkalken fällig", "Im Menü unter Pflege das Entkalken starten"),
    (Alarm::Filter, "Wasserfilter wechseln", "Unter Pflege den neuen Filter starten oder den alten abmelden"),
    (Alarm::Storage, "Speicher gestört", "Änderungen werden nicht gespeichert"),
    (Alarm::Module, "Funkmodul antwortet nicht", "Netzstecker kurz ziehen oder Fernsteuerung auf kein Modul stellen"),
];

/// Get each alarm that the user has to know with a short text and what to do,
/// the most important one first.
pub fn alarms(alarms: Alarms) -> impl Iterator<Item = (Alarm, &'static str, &'static str)> + Clone {
    // The boiler says more than the call for service that comes with it.
    let is_hidden = move |alarm| alarm == Alarm::Service && alarms.contains(Alarm::BoilerSensor);
    ALARMS.into_iter().filter(move |&(alarm, ..)| alarms.contains(alarm) && !is_hidden(alarm))
}

/// Get the time until the machine turns itself off.
pub const fn auto_off(level: AutoOff) -> &'static str {
    match level.get() {
        0 => "15 min",
        1 => "30 min",
        2 => "1 h",
        _ => "3 h",
    }
}

/// Get what the user has to do before a program starts.
pub const fn before(function: Function) -> &'static str {
    match function {
        Function::Cleaning => "Regler des Milchbehälters auf Clean drehen und ein Gefäß unterstellen",
        Function::Descaling => {
            "Entkalker und Wasser in den Tank füllen, Wasserauslauf einsetzen und ein Gefäß mit 2 l unterstellen"
        },
        Function::Emptying => "Wasserauslauf einsetzen und ein Gefäß unterstellen",
        Function::Filter => "Filter in den Tank setzen, Wasserauslauf einsetzen und ein Gefäß unterstellen",
        Function::Removal => "Die Maschine fährt die Brühgruppe so, dass sie herausgenommen werden kann",
        Function::Restore => "Einstellungen, Rezepte, Profile und Bohnen werden gelöscht",
        Function::Blocked
        | Function::Drink
        | Function::Filling
        | Function::Missing
        | Function::NoWater
        | Function::Ready
        | Function::Rinse
        | Function::Standby
        | Function::Start
        | Function::SwitchOff
        | Function::SwitchOn => "Ein Gefäß unterstellen",
    }
}

/// Get the title of a page of drinks.
pub const fn deck(deck: Option<Deck>) -> &'static str {
    match deck {
        None => "Favoriten",
        Some(Deck::Cold) => "Kalt",
        Some(Deck::Hot) => "Heiß",
        Some(Deck::ToGo) => "To Go",
    }
}

/// Get why a request has failed.
pub fn failure(failure: Failure) -> &'static str {
    let (outcome, request) = match failure {
        Failure::Refused(outcome, request) => (outcome, request),
        Failure::Silent => return "Die Maschine hat nicht geantwortet",
    };
    let drink = if let Request::Brew(brew) = request { Some(brew.drink()) } else { None };
    match outcome {
        Outcome::Accessory if matches!(request, Request::Run(_)) => CLEANING,
        Outcome::Accessory => match drink.and_then(Drink::needs) {
            Some(Accessory::ColdMilk) => "Milchbehälter für kalten Milchschaum einsetzen",
            Some(Accessory::HotMilk) => "Milchbehälter für heiße Milch einsetzen",
            Some(Accessory::Spout) => SPOUT,
            _ => "Passendes Zubehör einsetzen",
        },
        Outcome::Fault => "Der Fehler ist bestätigt. Jetzt noch einmal versuchen",
        Outcome::Full => "Kein Platz für ein weiteres Rezept. Zuerst bei einem anderen Getränk Original wählen",
        Outcome::Grounds => "Satzbehälter leeren und 10 s draußen lassen",
        Outcome::Unready => "Die Maschine ist noch nicht bereit",
        Outcome::Water => "Wassertank füllen",
        Outcome::Busy | Outcome::Done | Outcome::Invalid | Outcome::Refused | Outcome::Silent => {
            "Das ist jetzt nicht möglich"
        },
    }
}

/// Get the words for the code of a fault.
pub const fn fault(code: u8) -> &'static str {
    match code {
        0 => "keiner",
        0x01 => "Brühgruppe fehlt",
        0x02 => "Brühgruppe blockiert",
        0x07..=0x0C => "Brühgruppe klemmt",
        0x15 | 0x16 => "Kein Wasser",
        0x17 => "Tank leer",
        0x29 => "Heizungssensor",
        0x2A => "Heizung",
        0x40 => "Etwas lief zu lange",
        TANK => "Schalter des Wassertanks",
        _ => "unbekannt",
    }
}

/// Get the name of what the machine does.
pub const fn function(function: Function) -> &'static str {
    match function {
        Function::Blocked => "Brühgruppe klemmt",
        Function::Cleaning => "Milchbehälter reinigen",
        Function::Descaling => "Entkalken",
        Function::Drink => "Getränk",
        Function::Emptying => "Wasser entleeren",
        Function::Filling => "Wasserkreis füllen",
        Function::Filter => "Wasserfilter",
        Function::Missing => "Brühgruppe fehlt",
        Function::NoWater => "Kein Wasser fließt",
        Function::Ready => "Bereit",
        Function::Removal => "Brühgruppe reinigen",
        Function::Restore => "Werkseinstellungen",
        Function::Rinse => "Spülen",
        Function::Standby => "Standby",
        Function::Start => "Einen Moment",
        Function::SwitchOff => "Ausschalten",
        Function::SwitchOn => "Einschalten",
    }
}

/// Get the words for a water hardness.
pub const fn hardness(level: Hardness) -> &'static str {
    match level.get() {
        0 => "weich",
        1 => "mittel",
        2 => "hart",
        _ => "sehr hart",
    }
}

/// Get the symbol of a drink.
pub fn picture(drink: Drink) -> Picture {
    let number = drink.number();
    let is_cold = drink.page() == Deck::Cold || number >= FIRST_ICED;
    match (drink.extra(), drink.has_coffee()) {
        _ if POTS.contains(&number) => Picture::Pot,
        _ if drink.has_temperature() => Picture::Tea,
        (Extra::Water, false) => Picture::Water,
        (Extra::Milk, false) => Picture::Milk,
        _ if is_cold => Picture::Ice,
        _ if drink.page() == Deck::ToGo => Picture::Mug,
        (Extra::Milk, true) => Picture::Latte,
        _ if [1, 2, 5].contains(&number) => Picture::Espresso,
        _ => Picture::Coffee,
    }
}

/// Get what the program waits for, and the text of the key that confirms it.
pub fn question(question: Question, state: &State) -> (&'static str, Option<&'static str>) {
    let next = Some("Weiter");
    match question {
        Question::BrewUnit => ("Wassertank herausnehmen, die Brühgruppe dahinter prüfen und den Tank einsetzen", None),
        Question::Coffee if state.alarms.contains(Alarm::Waiting) => ("Bohnen nachfüllen", next),
        Question::Coffee => ("Kaffeepulver einfüllen", next),
        Question::Confirm => {
            let text = match state.function {
                _ if state.alarms.contains(Alarm::WaterCircuit) => "Wassertank prüfen und fest einsetzen",
                Function::Cleaning => "Milchbehälter jetzt reinigen",
                Function::Descaling => "Entkalken fortsetzen",
                Function::Blocked | Function::Missing | Function::Removal => {
                    "Brühgruppe herausnehmen, mit Wasser spülen und wieder einsetzen"
                },
                Function::Drink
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
                | Function::SwitchOn => "Bereit für den nächsten Schritt",
            };
            (text, next)
        },
        Question::Done => ("Fertig", Some("OK")),
        Question::EmptyTank => ("Wassertank leeren und wieder einsetzen", next),
        Question::FillTank => match state.function {
            Function::Descaling | Function::Filling => ("Wassertank ausspülen und mit frischem Wasser füllen", next),
            Function::Filter => ("Wassertank füllen", next),
            Function::Blocked
            | Function::Cleaning
            | Function::Drink
            | Function::Emptying
            | Function::Missing
            | Function::NoWater
            | Function::Ready
            | Function::Removal
            | Function::Restore
            | Function::Rinse
            | Function::Standby
            | Function::Start
            | Function::SwitchOff
            | Function::SwitchOn => ("Wassertank füllen, dann geht es weiter", None),
        },
        Question::PlaceCup => ("Leere Tasse unterstellen", next),
        Question::Refit | Question::Refresh if !state.switches.has_tank => (TANK_OUT, None),
        Question::Refit | Question::Refresh if !state.switches.has_container => (CONTAINER_OUT, None),
        Question::Refit => (refit(state), None),
        Question::Refresh if !state.alarms.contains(Alarm::GroundsFull) => ("Wassertank füllen", None),
        Question::Refresh if state.switches.is_water_low => ("Wassertank füllen und Satzbehälter leeren", None),
        Question::Refresh => ("Satzbehälter leeren und 10 s draußen lassen", None),
        Question::TakeCup => ("Tasse wegnehmen", next),
    }
}

/// Get the words for the permission of the radio module.
pub const fn radio(radio: Radio) -> &'static str {
    match radio {
        Radio::Off => "kein Modul",
        Radio::On => "nein",
        Radio::Remote => "ja",
    }
}

/// Get what the user has to put to the outlet.
fn refit(state: &State) -> &'static str {
    match (state.function, state.drink.and_then(Drink::needs)) {
        (Function::Cleaning, _) => CLEANING,
        (Function::Descaling | Function::Emptying | Function::Filling | Function::Filter | Function::NoWater, _)
        | (Function::Drink, Some(Accessory::Spout)) => SPOUT,
        (Function::Drink, Some(_)) => "Milchbehälter wieder einsetzen",
        _ => "Zubehör wieder einsetzen",
    }
}

/// Get the words for what beans change of the strength.
pub const fn shift(shift: Shift) -> &'static str {
    match shift {
        Shift::None => "normal",
        Shift::Stronger => "stärker",
        Shift::Weaker => "milder",
    }
}

/// Get the words for a `size` of a drink.
pub fn size(drink: Drink, size: Size) -> &'static str {
    match (POTS.contains(&drink.number()), size) {
        (false, Size::Large) => "Groß",
        (false, Size::Medium) => "Mittel",
        (false, Size::Small) => "Klein",
        (true, Size::Large) => "4 Tassen",
        (true, Size::Medium) => "3 Tassen",
        (true, Size::Small) => "2 Tassen",
    }
}

/// Get the words for a `step`.
pub const fn step(step: Step) -> &'static str {
    match step {
        Step::Brew => "Kaffee fließt",
        Step::Descale => "Entkalker wirkt ein",
        Step::Empty => "Wasser wird ausgeblasen",
        Step::Finish => "Gleich fertig",
        Step::Grind => "Bohnen werden gemahlen",
        Step::Heat => "Maschine heizt auf",
        Step::Infuse => "Kaffee quillt vor",
        Step::Milk => "Milch fließt",
        Step::More => "Noch mehr davon?",
        Step::Move => "Brühgruppe fährt",
        Step::None | Step::Wait => "Bitte warten",
        Step::Rinse => "Wasser spült die Maschine",
        Step::Store => "Wird gespeichert",
        Step::Water => "Wasser fließt",
    }
}

/// Get the words for a `strength`.
pub const fn strength(strength: Strength) -> &'static str {
    match strength {
        Strength::Double => "doppelt",
        Strength::Mild => "mild",
        Strength::NoBeans => "Pulver",
        Strength::Normal => "normal",
        Strength::Strong => "stark",
        Strength::VeryMild => "sehr mild",
        Strength::VeryStrong => "sehr stark",
    }
}

/// Get the words for a temperature of the coffee.
pub const fn temperature(level: Temperature) -> &'static str {
    match level.get() {
        0 => "niedrig",
        1 => "mittel",
        _ => "hoch",
    }
}
