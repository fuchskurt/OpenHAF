//! Words in German and English for what the power board tells.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use crate::{action::Filter, client::Failure, draw::line::Line};
use ecam_messages::{
    drink::{Drink, Page as Deck},
    recipe::{Shift, Size, Strength, Tea},
    request::{Outcome, Request},
    setting::{AutoOff, Hardness, Language, Radio, Roast, Temperature},
    state::{Function, State, Step},
};
use ecam_model::{
    observation::Accessory,
    view::{Alarm, Alarms, Question},
};

/// Drinks for several cups.
const POTS: [u8; 2] = [7, 30];

/// Title of the beans.
pub const BEANS: Words = Words("Bohnen", "Beans");

/// Title of the care.
pub const CARE: Words = Words("Pflege", "Care");

/// Title of the changed recipes.
pub const CHANGES: Words = Words("Geänderte Rezepte", "Changed recipes");

/// Title of the information.
pub const INFORMATION: Words = Words("Information", "Information");

/// Title of the menu.
pub const MENU: Words = Words("Menü", "Menu");

/// Title of the profiles.
pub const PROFILES: Words = Words("Profile", "Profiles");

/// Title of the settings.
pub const SETTINGS: Words = Words("Einstellungen", "Settings");

/// What a machine in standby needs.
pub const TURN_ON: Words = Words("Maschine an der Ein-Taste einschalten", "Switch the machine on with its power key");

/// What the descaling needs with a water filter, which the solution would use
/// up.
pub const UNFILTERED: Words = Words(
    "Wasserfilter herausnehmen, 100 ml Entkalker und 1 l Wasser in den Tank füllen, Wasserauslauf einsetzen und ein \
     Gefäß mit 2 l unterstellen",
    "Take the water filter out, fill 100 ml of descaler and 1 l of water into the tank, insert the water spout and \
     place a vessel of 2 l below",
);

/// What the cleaning of the milk container needs.
const CLEANING: Words = Words(
    "Milchbehälter einsetzen und Regler auf Clean drehen",
    "Insert the milk container and turn its knob to Clean",
);

/// What most programs for the care need.
pub const SPOUT: Words = Words("Wasserauslauf einsetzen", "Insert the water spout");

/// What a machine without its tank needs.
const TANK_OUT: Words = Words("Wassertank einsetzen", "Insert the water tank");

/// What a machine without its grounds container needs.
const CONTAINER_OUT: Words = Words("Satzbehälter einsetzen", "Insert the grounds container");

/// Code of a tank that is full and empty.
pub const TANK: u8 = 0x41;

/// What the user has to do then.
pub const TORN: Words =
    Words("Wassertank herausnehmen und wieder einsetzen", "Take the water tank out and insert it again");

/// Alarms in the order of their weight, each with a short text and what the
/// user has to do.
const ALARMS: [(Alarm, Words, Words); 18] = [
    (
        Alarm::BoilerSensor,
        Words("Heizung gestört", "Heater fault"),
        Words("Netzstecker ziehen und die Maschine prüfen lassen", "Pull the plug and have the machine checked"),
    ),
    (
        Alarm::Service,
        Words("Störung", "Fault"),
        Words("Maschine aus- und wieder einschalten", "Switch the machine off and on again"),
    ),
    (
        Alarm::TankMissing,
        Words("Wassertank fehlt", "Water tank missing"),
        Words("Wassertank einsetzen", "Insert the water tank"),
    ),
    (
        Alarm::DrawerMissing,
        Words("Satzbehälter fehlt", "Grounds container missing"),
        Words("Satzbehälter und Abtropfschale einsetzen", "Insert the grounds container and the drip tray"),
    ),
    (
        Alarm::WaterLow,
        Words("Wassertank füllen", "Fill the water tank"),
        Words("Frisches Wasser in den Tank füllen", "Fill the tank with fresh water"),
    ),
    (
        Alarm::GroundsFull,
        Words("Satzbehälter leeren", "Empty the grounds"),
        Words("Satzbehälter leeren und 10 s draußen lassen", "Empty the grounds container and leave it out for 10 s"),
    ),
    (
        Alarm::BrewUnitMissing,
        Words("Brühgruppe fehlt", "Brew unit missing"),
        Words("Brühgruppe einsetzen", "Insert the brew unit"),
    ),
    (
        Alarm::BrewUnit,
        Words("Brühgruppe klemmt", "Brew unit is stuck"),
        Words("Brühgruppe herausnehmen, reinigen und einsetzen", "Take the brew unit out, clean it and insert it"),
    ),
    (
        Alarm::WaterCircuit,
        Words("Kein Wasser fließt", "No water flows"),
        Words("Wassertank prüfen und fest einsetzen", "Check the water tank and push it in firmly"),
    ),
    (
        Alarm::Waiting,
        Words("Bohnen nachfüllen", "Refill the beans"),
        Words("Bohnen nachfüllen und bestätigen", "Refill the beans and confirm"),
    ),
    (
        Alarm::BeansEmpty,
        Words("Nur noch wenige Bohnen", "Beans running low"),
        Words("Bohnen nachfüllen", "Refill the beans"),
    ),
    (
        Alarm::TooFine,
        Words("Mahlgrad zu fein", "Ground too fine"),
        Words("Mühle eine Stufe gröber stellen, während sie mahlt", "Set the grinder one step coarser while it grinds"),
    ),
    (
        Alarm::TooMuchCoffee,
        Words("Zu viel Kaffeepulver", "Too much ground coffee"),
        Words("Weniger Kaffeepulver nehmen", "Use less ground coffee"),
    ),
    (
        Alarm::MilkDirty,
        Words("Milchbehälter reinigen", "Clean the milk container"),
        Words("Regler auf Clean drehen und die Reinigung starten", "Turn the knob to Clean and start the cleaning"),
    ),
    (
        Alarm::Descale,
        Words("Entkalken fällig", "Descaling due"),
        Words("Im Menü unter Pflege das Entkalken starten", "Start the descaling in the menu under Care"),
    ),
    (
        Alarm::Filter,
        Words("Wasserfilter wechseln", "Change the water filter"),
        Words(
            "Unter Pflege den neuen Filter starten oder den alten abmelden",
            "Under Care, start the new filter or sign the old one off",
        ),
    ),
    (
        Alarm::Storage,
        Words("Speicher gestört", "Memory fault"),
        Words("Änderungen werden nicht gespeichert", "Changes are not saved"),
    ),
    (
        Alarm::Module,
        Words("Funkmodul antwortet nicht", "Radio module silent"),
        Words(
            "Netzstecker kurz ziehen oder Fernsteuerung auf kein Modul stellen",
            "Pull the plug for a moment, or set remote control to no module",
        ),
    ),
];

/// The same in German and in English.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Words(pub &'static str, pub &'static str);

impl Words {
    /// Without a word.
    pub const NONE: Self = Self("", "");

    /// Get the words in a `language`.
    pub const fn tell(self, language: Language) -> &'static str {
        match language {
            Language::English => self.1,
            Language::German => self.0,
        }
    }
}

/// Get the short text of an `alarm` and what the user has to do.
pub fn alarm(alarm: Alarm) -> Option<(Words, Words)> {
    ALARMS.into_iter().find(|&(own, ..)| own == alarm).map(|(_, short, long)| (short, long))
}

/// Get each alarm that the user has to know with a short text and what to do,
/// the most important one first.
pub fn alarms(alarms: Alarms) -> impl Iterator<Item = (Alarm, Words, Words)> + Clone {
    // The boiler says more than the call for service that comes with it.
    let is_hidden = move |alarm| alarm == Alarm::Service && alarms.contains(Alarm::BoilerSensor);
    ALARMS.into_iter().filter(move |&(alarm, ..)| alarms.contains(alarm) && !is_hidden(alarm))
}

/// Get the time until the machine turns itself off.
pub const fn auto_off(level: AutoOff) -> Words {
    match level.get() {
        0 => Words("15 min", "15 min"),
        1 => Words("30 min", "30 min"),
        2 => Words("1 h", "1 h"),
        _ => Words("3 h", "3 h"),
    }
}

/// Get what the user has to do before a program starts.
pub const fn before(function: Function) -> Words {
    match function {
        Function::Cleaning => Words(
            "Regler des Milchbehälters auf Clean drehen und ein Gefäß unterstellen",
            "Turn the knob of the milk container to Clean and place a vessel below",
        ),
        Function::Descaling => Words(
            "100 ml Entkalker und 1 l Wasser in den Tank füllen, Wasserauslauf einsetzen und ein Gefäß mit 2 l \
             unterstellen",
            "Fill 100 ml of descaler and 1 l of water into the tank, insert the water spout and place a vessel of 2 l \
             below",
        ),
        Function::Emptying => Words(
            "Wasserauslauf einsetzen und ein Gefäß unterstellen",
            "Insert the water spout and place a vessel below",
        ),
        Function::Filter => Words(
            "Filter in den Tank setzen, Wasserauslauf einsetzen und ein Gefäß unterstellen",
            "Put the filter into the tank, insert the water spout and place a vessel below",
        ),
        Function::Removal => Words(
            "Die Maschine fährt die Brühgruppe so, dass sie herausgenommen werden kann",
            "The machine moves the brew unit so that it can be taken out",
        ),
        Function::Restore => Words(
            "Einstellungen, Rezepte, Profile und Bohnen werden gelöscht",
            "Settings, recipes, profiles and beans will be erased",
        ),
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
        | Function::SwitchOn => Words("Ein Gefäß unterstellen", "Place a vessel below"),
    }
}

/// Get the title of a page of drinks.
pub const fn filter(filter: Filter) -> Words {
    match filter {
        Filter::All => Words("Alle Getränke", "All drinks"),
        Filter::Deck(Deck::Cold) => Words("Kalt", "Cold"),
        Filter::Deck(Deck::Hot) => Words("Heiß", "Hot"),
        Filter::Deck(Deck::ToGo) => Words("To go", "To go"),
        Filter::Favourites => Words("Favoriten", "Favourites"),
    }
}

/// Get the name of a `drink`.
pub fn drink(drink: Drink) -> Words {
    let english = match drink.number() {
        3 => "Coffee",
        4 => "Long Coffee",
        7 => "Coffee Pot",
        10 | 37 => "Milk Coffee",
        16 | 39 => "Hot Milk",
        17 => "Hot Water",
        18 => "Tea",
        19 | 40 => "Iced Coffee",
        20 => "Iced Espresso",
        21 | 41 => "Iced Americano",
        22 | 42 => "Iced Cappuccino",
        23 | 43 => "Iced Cappuccino Mix",
        24 | 44 => "Iced Latte Macchiato",
        25 | 45 => "Iced Milk Coffee",
        26 | 46 => "Iced Flat White",
        27 | 47 => "Cold Milk",
        30 => "Cold Brew Pot",
        _ => drink.name(),
    };
    Words(drink.name(), english)
}

/// Get the whole name of a `drink`, as one to go has the name of another one.
pub fn full(own: Drink, language: Language) -> Line {
    let name = Line::new().text(drink(own).tell(language));
    if own.page() == Deck::ToGo { name.text(" to go") } else { name }
}

/// Get why a request has failed.
pub fn failure(failure: Failure) -> Words {
    let (outcome, request) = match failure {
        #[cfg(feature = "surface")]
        Failure::Press => return Words("Home Assistant hat nicht geantwortet", "Home Assistant did not answer"),
        Failure::Refused(outcome, request) => (outcome, request),
        Failure::Silent => return Words("Die Maschine hat nicht geantwortet", "The machine did not answer"),
    };
    let drink = if let Request::Brew(brew) = request { Some(brew.drink()) } else { None };
    match outcome {
        Outcome::Accessory if matches!(request, Request::Run(_)) => CLEANING,
        Outcome::Accessory => insert(drink.and_then(Drink::needs)),
        Outcome::Fault => {
            Words("Der Fehler ist bestätigt. Jetzt noch einmal versuchen", "The fault is acknowledged. Try again now")
        },
        Outcome::Full => Words(
            "Kein Platz für ein weiteres Rezept. Zuerst in den Einstellungen ein geändertes Rezept zurücksetzen",
            "No room for another recipe. First reset a changed recipe in the settings",
        ),
        Outcome::Grounds => Words(
            "Satzbehälter leeren und 10 s draußen lassen",
            "Empty the grounds container and leave it out for 10 s",
        ),
        Outcome::Unready => Words("Die Maschine ist noch nicht bereit", "The machine is not ready yet"),
        Outcome::Water => Words("Wassertank füllen", "Fill the water tank"),
        Outcome::Busy | Outcome::Done | Outcome::Invalid | Outcome::Refused | Outcome::Silent => {
            Words("Das ist jetzt nicht möglich", "This is not possible now")
        },
    }
}

/// Get the words for the code of a fault.
pub const fn fault(code: u8) -> Words {
    match code {
        0 => Words("keiner", "none"),
        0x01 => Words("Brühgruppe fehlt", "Brew unit missing"),
        0x02 => Words("Brühgruppe blockiert", "Brew unit blocked"),
        0x07..=0x0C => Words("Brühgruppe klemmt", "Brew unit is stuck"),
        0x15 | 0x16 => Words("Kein Wasser", "No water"),
        0x17 => Words("Tank leer", "Tank empty"),
        0x29 => Words("Heizungssensor", "Heater sensor"),
        0x2A => Words("Heizung", "Heater"),
        0x40 => Words("Etwas lief zu lange", "Something ran too long"),
        TANK => Words("Schalter des Wassertanks", "Switch of the water tank"),
        _ => Words("unbekannt", "unknown"),
    }
}

/// Get what the rinse of a descaling needs. The vessel holds only one tank, and
/// the filter comes back after the first rinse.
const fn fresh(state: &State, has_filter: bool) -> Words {
    if has_filter && state.progress > 50 {
        Words(
            "Gefäß leeren und wieder unterstellen. Wassertank ausspülen, Wasserfilter einsetzen und mit frischem \
             Wasser füllen",
            "Empty the vessel and put it back. Rinse the water tank, insert the water filter and fill it with fresh \
             water",
        )
    } else {
        Words(
            "Gefäß leeren und wieder unterstellen. Wassertank ausspülen und mit frischem Wasser füllen",
            "Empty the vessel and put it back. Rinse the water tank and fill it with fresh water",
        )
    }
}

/// Get the name of what the machine does.
pub const fn function(function: Function) -> Words {
    match function {
        Function::Blocked => Words("Brühgruppe klemmt", "Brew unit is stuck"),
        Function::Cleaning => Words("Milchbehälter reinigen", "Clean the milk container"),
        Function::Descaling => Words("Entkalken", "Descaling"),
        Function::Drink => Words("Getränk", "Drink"),
        Function::Emptying => Words("Wasser entleeren", "Empty the water"),
        Function::Filling => Words("Wasserkreis füllen", "Fill the water circuit"),
        Function::Filter => Words("Wasserfilter", "Water filter"),
        Function::Missing => Words("Brühgruppe fehlt", "Brew unit missing"),
        Function::NoWater => Words("Kein Wasser fließt", "No water flows"),
        Function::Ready => Words("Bereit", "Ready"),
        Function::Removal => Words("Brühgruppe reinigen", "Clean the brew unit"),
        Function::Restore => Words("Werkseinstellungen", "Factory settings"),
        Function::Rinse => Words("Spülen", "Rinse"),
        Function::Standby => Words("Standby", "Standby"),
        Function::Start => Words("Einen Moment", "One moment"),
        Function::SwitchOff => Words("Ausschalten", "Switch off"),
        Function::SwitchOn => Words("Einschalten", "Switch on"),
    }
}

/// Get the short name of a program of the care.
pub const fn program(own: Function) -> Words {
    match own {
        Function::Cleaning => Words("Milchbehälter", "Milk container"),
        Function::Removal => Words("Brühgruppe", "Brew unit"),
        Function::Blocked
        | Function::Descaling
        | Function::Drink
        | Function::Emptying
        | Function::Filling
        | Function::Filter
        | Function::Missing
        | Function::NoWater
        | Function::Ready
        | Function::Restore
        | Function::Rinse
        | Function::Standby
        | Function::Start
        | Function::SwitchOff
        | Function::SwitchOn => function(own),
    }
}

/// Get the words for a water hardness.
pub const fn hardness(level: Hardness) -> Words {
    match level.get() {
        0 => Words("weich", "soft"),
        1 => Words("mittel", "medium"),
        2 => Words("hart", "hard"),
        _ => Words("sehr hart", "very hard"),
    }
}

/// Get what the program waits for, and the text of the key that confirms it.
pub fn question(question: Question, state: &State, has_filter: bool) -> (Words, Option<Words>) {
    let next = Some(Words("Weiter", "Continue"));
    match question {
        Question::BrewUnit => (
            Words(
                "Wassertank herausnehmen, die Brühgruppe dahinter prüfen und den Tank einsetzen",
                "Take the water tank out, check the brew unit behind it and insert the tank",
            ),
            None,
        ),
        Question::Coffee if state.alarms.contains(Alarm::Waiting) => {
            (Words("Bohnen nachfüllen", "Refill the beans"), next)
        },
        Question::Coffee => (Words("Kaffeepulver einfüllen", "Fill in ground coffee"), next),
        Question::Confirm => {
            let text = match state.function {
                _ if state.alarms.contains(Alarm::WaterCircuit) => {
                    Words("Wassertank prüfen und fest einsetzen", "Check the water tank and push it in firmly")
                },
                Function::Cleaning => Words("Milchbehälter jetzt reinigen", "Clean the milk container now"),
                Function::Descaling => Words("Entkalken fortsetzen", "Continue the descaling"),
                Function::Blocked | Function::Missing | Function::Removal => Words(
                    "Brühgruppe herausnehmen, mit Wasser spülen und wieder einsetzen",
                    "Take the brew unit out, rinse it with water and insert it again",
                ),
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
                | Function::SwitchOn => Words("Bereit für den nächsten Schritt", "Ready for the next step"),
            };
            (text, next)
        },
        Question::Done => (Words("Fertig", "Done"), Some(Words("OK", "OK"))),
        Question::EmptyTank => {
            (Words("Wassertank leeren und wieder einsetzen", "Empty the water tank and insert it again"), next)
        },
        Question::FillTank => match state.function {
            Function::Descaling => (fresh(state, has_filter), next),
            Function::Filling => (
                Words(
                    "Wassertank ausspülen und mit frischem Wasser füllen",
                    "Rinse the water tank and fill it with fresh water",
                ),
                next,
            ),
            Function::Filter => (Words("Wassertank füllen", "Fill the water tank"), next),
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
            | Function::SwitchOn => {
                (Words("Wassertank füllen, dann geht es weiter", "Fill the water tank, then it goes on"), None)
            },
        },
        Question::PlaceCup => (Words("Leere Tasse unterstellen", "Place an empty cup below"), next),
        Question::Refit | Question::Refresh if !state.switches.has_tank => (TANK_OUT, None),
        Question::Refit | Question::Refresh if !state.switches.has_container => (CONTAINER_OUT, None),
        Question::Refit => (refit(state), None),
        Question::Refresh if !state.alarms.contains(Alarm::GroundsFull) => {
            (Words("Wassertank füllen", "Fill the water tank"), None)
        },
        Question::Refresh if state.switches.is_water_low => (
            Words("Wassertank füllen und Satzbehälter leeren", "Fill the water tank and empty the grounds container"),
            None,
        ),
        Question::Refresh => (
            Words(
                "Satzbehälter leeren und 10 s draußen lassen",
                "Empty the grounds container and leave it out for 10 s",
            ),
            None,
        ),
        Question::TakeCup => (Words("Tasse wegnehmen", "Take the cup away"), next),
    }
}

/// Get the words for the accessory that a drink needs.
pub const fn insert(needed: Option<Accessory>) -> Words {
    match needed {
        Some(Accessory::ColdMilk) => {
            Words("Milchbehälter für kalten Milchschaum einsetzen", "Insert the milk container for cold foam")
        },
        Some(Accessory::HotMilk) => {
            Words("Milchbehälter für heiße Milch einsetzen", "Insert the milk container for hot milk")
        },
        Some(Accessory::Spout) => SPOUT,
        _ => Words("Passendes Zubehör einsetzen", "Insert the accessory that fits"),
    }
}

/// Get the words for the permission of the radio module.
pub const fn radio(radio: Radio) -> Words {
    match radio {
        Radio::Off => Words("kein Modul", "no module"),
        Radio::On => Words("nein", "no"),
        Radio::Remote => Words("ja", "yes"),
    }
}

/// Get what the user has to put to the outlet.
fn refit(state: &State) -> Words {
    match (state.function, state.drink.and_then(Drink::needs)) {
        (Function::Cleaning, _) => CLEANING,
        (Function::Descaling | Function::Emptying | Function::Filling | Function::Filter | Function::NoWater, _)
        | (Function::Drink, Some(Accessory::Spout)) => SPOUT,
        (Function::Drink, Some(_)) => Words("Milchbehälter wieder einsetzen", "Insert the milk container again"),
        _ => Words("Zubehör wieder einsetzen", "Insert the accessory again"),
    }
}

/// Get the words for what beans change of the strength.
pub const fn shift(shift: Shift) -> Words {
    match shift {
        Shift::None => Words("normal", "normal"),
        Shift::Stronger => Words("stärker", "stronger"),
        Shift::Weaker => Words("milder", "milder"),
    }
}

/// Get the words for a `size` of a drink.
pub fn size(drink: Drink, size: Size) -> Words {
    match (POTS.contains(&drink.number()), size) {
        (false, Size::Large) => Words("Groß", "Large"),
        (false, Size::Medium) => Words("Mittel", "Medium"),
        (false, Size::Small) => Words("Klein", "Small"),
        (true, Size::Large) => Words("4 ×", "4 ×"),
        (true, Size::Medium) => Words("3 ×", "3 ×"),
        (true, Size::Small) => Words("2 ×", "2 ×"),
    }
}

/// Get the words for what a program does.
pub const fn step(state: &State) -> Words {
    match state.step {
        Step::Rinse if matches!(state.function, Function::Cleaning) => {
            Words("Wasser spült den Milchbehälter", "Water rinses the milk container")
        },
        Step::Brew => Words("Kaffee fließt", "Coffee is flowing"),
        Step::Descale => Words("Entkalker wirkt ein", "Descaler is working"),
        Step::Empty => Words("Wasser wird ausgeblasen", "Water is blown out"),
        Step::Finish => Words("Gleich fertig", "Nearly done"),
        Step::Grind => Words("Bohnen werden gemahlen", "Grinding the beans"),
        Step::Heat if matches!(state.function, Function::Rinse | Function::SwitchOff) => {
            Words("Wasser für die Spülung wird heiß", "Heating the water for the rinse")
        },
        Step::Heat => Words("Maschine heizt auf", "Heating up"),
        Step::Infuse => Words("Kaffee quillt vor", "Coffee is soaking"),
        Step::Milk => Words("Milch fließt", "Milk is flowing"),
        Step::More => Words("Noch mehr davon?", "Some more?"),
        Step::Move => Words("Brühgruppe fährt", "Brew unit is moving"),
        Step::None | Step::Wait => Words("Bitte warten", "Please wait"),
        Step::Rinse => Words("Wasser spült die Maschine", "Water rinses the machine"),
        Step::Store => Words("Wird gespeichert", "Saving"),
        Step::Water => Words("Wasser fließt", "Water is flowing"),
    }
}

/// Get the words for a `strength`.
pub const fn strength(strength: Strength) -> Words {
    match strength {
        Strength::Double => Words("doppelt", "double"),
        Strength::Mild => Words("mild", "mild"),
        Strength::NoBeans => Words("Pulver", "ground"),
        Strength::Normal => Words("normal", "normal"),
        Strength::Strong => Words("stark", "strong"),
        Strength::VeryMild => Words("sehr mild", "very mild"),
        Strength::VeryStrong => Words("sehr stark", "very strong"),
    }
}

/// Get the words for a `tea`.
pub const fn tea(tea: Tea) -> Words {
    match tea {
        Tea::Black => Words("Schwarz", "Black"),
        Tea::Fruit => Words("Früchte", "Fruit"),
        Tea::Green => Words("Grün", "Green"),
        Tea::Herbs => Words("Kräuter", "Herbs"),
        Tea::Mint => Words("Minze", "Mint"),
        Tea::Oolong => Words("Oolong", "Oolong"),
        Tea::Rooibos => Words("Rooibos", "Rooibos"),
        Tea::White => Words("Weiß", "White"),
    }
}

/// Get the words for a temperature of the coffee.
pub const fn temperature(level: Temperature) -> Words {
    match level.get() {
        0 => Words("niedrig", "low"),
        1 => Words("mittel", "medium"),
        _ => Words("hoch", "high"),
    }
}

/// Get the words for a `roast`.
pub const fn roast(roast: Roast) -> Words {
    match roast {
        Roast::Dark => Words("dunkel", "dark"),
        Roast::Light => Words("hell", "light"),
        Roast::Medium => Words("mittel", "medium"),
        Roast::Unknown => Words("nicht gewählt", "not chosen"),
    }
}

/// Get a date in words: the names of the weekday and of the month.
#[cfg(feature = "surface")]
pub fn date(weekday: u8, month: u8) -> [Words; 2] {
    let days = [
        Words("Montag", "Monday"),
        Words("Dienstag", "Tuesday"),
        Words("Mittwoch", "Wednesday"),
        Words("Donnerstag", "Thursday"),
        Words("Freitag", "Friday"),
        Words("Samstag", "Saturday"),
        Words("Sonntag", "Sunday"),
    ];
    let months = [
        Words("Januar", "January"),
        Words("Februar", "February"),
        Words("März", "March"),
        Words("April", "April"),
        Words("Mai", "May"),
        Words("Juni", "June"),
        Words("Juli", "July"),
        Words("August", "August"),
        Words("September", "September"),
        Words("Oktober", "October"),
        Words("November", "November"),
        Words("Dezember", "December"),
    ];
    let day = days.get(usize::from(weekday)).copied();
    let own = usize::from(month).checked_sub(1).and_then(|place| months.get(place)).copied();
    [day, own].map(|words| words.unwrap_or(Words::NONE))
}
