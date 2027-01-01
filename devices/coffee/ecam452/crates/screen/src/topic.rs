//! Settings, each with what the user can choose.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use crate::{
    face::Icon,
    line::Line,
    store::Store,
    words::{self, Words},
};
use ecam_messages::setting::{Brightness, Choices, Comfort, Language, Level, Radio, Setting, Switches};

/// Steps of the brightness in percent.
const STEP: u8 = 10;

/// Setting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Topic {
    /// Time until the machine turns itself off.
    AutoOff,
    /// Brightness of the display.
    Brightness,
    /// Time until the display is dark in the standby.
    Dark,
    /// Brightness in the standby.
    Dim,
    /// Water hardness.
    Hardness,
    /// Language.
    Language,
    /// Permission of the radio module.
    Radio,
    /// Pictures for a second.
    #[cfg(feature = "surface")]
    Rate,
    /// Energy saving.
    Saving,
    /// Temperature of the coffee.
    Temperature,
    /// Tones.
    Tones,
}

impl Topic {
    /// All of them in the order of their page.
    pub const ALL: &'static [Self] = &[
        Self::Temperature,
        Self::AutoOff,
        Self::Hardness,
        Self::Saving,
        Self::Language,
        Self::Brightness,
        Self::Dim,
        Self::Dark,
        #[cfg(feature = "surface")]
        Self::Rate,
        Self::Tones,
        Self::Radio,
    ];

    /// Get the number of the chosen one, `None` before it has come.
    pub fn chosen(self, store: &Store) -> Option<u8> {
        let choices = store.choices();
        let comfort = choices.map(|own| own.comfort);
        match self {
            Self::AutoOff => store.auto_off().map(Level::get),
            Self::Brightness => choices?.brightness.get().checked_div(STEP)?.checked_sub(1),
            Self::Dark => comfort.map(|own| own.dark.get()),
            Self::Dim => comfort.map(|own| own.dim.get()),
            Self::Hardness => store.hardness().map(Level::get),
            Self::Language => comfort.map(|own| u8::from(own.language == Language::English)),
            Self::Radio => store.radio().map(|own| match own {
                Radio::Off => 0,
                Radio::On => 1,
                Radio::Remote => 2,
            }),
            #[cfg(feature = "surface")]
            Self::Rate => comfort.map(|own| own.is_quick.into()),
            Self::Saving => store.switches().map(|own| own.is_saving.into()),
            Self::Temperature => store.temperature().map(Level::get),
            Self::Tones => Some(match (store.switches()?.has_tones, comfort?.is_soft) {
                (false, _) => 0,
                (true, true) => 1,
                (true, false) => 2,
            }),
        }
    }

    /// Get how many can be chosen.
    pub const fn count(self) -> u8 {
        match self {
            Self::AutoOff | Self::Dark | Self::Hardness => 4,
            Self::Brightness => 10,
            Self::Dim => 8,
            Self::Language | Self::Saving => 2,
            #[cfg(feature = "surface")]
            Self::Rate => 2,
            Self::Radio | Self::Temperature | Self::Tones => 3,
        }
    }

    /// Get the words for what it changes, beside its name.
    pub const fn hint(self) -> Words {
        match self {
            Self::AutoOff => Words("Nach dieser Zeit ohne Getränk", "After this time without a drink"),
            Self::Dark => Words("Im Standby nach der letzten Berührung", "In standby after the last touch"),
            Self::Hardness => Words("Bestimmt, wann das Entkalken fällig ist", "Sets when the descaling is due"),
            Self::Radio => Words("Ob Home Assistant Getränke starten darf", "Whether Home Assistant may start drinks"),
            #[cfg(feature = "surface")]
            Self::Rate => Words("Bilder je Sekunde", "Pictures per second"),
            Self::Saving => Words("Der Kessel wartet weniger heiß", "The boiler waits less hot"),
            Self::Temperature => {
                Words("Für alle Getränke ohne eigene Bohnen", "For all drinks without beans of their own")
            },
            Self::Tones => Words("Ein Alarm ist immer laut", "An alarm is always loud"),
            Self::Brightness | Self::Dim | Self::Language => Words::NONE,
        }
    }

    /// Get its symbol.
    pub(crate) const fn icon(self) -> Icon {
        match self {
            Self::AutoOff => Icon::Power,
            Self::Brightness => Icon::Brightness,
            Self::Dark => Icon::Display,
            Self::Dim => Icon::Moon,
            Self::Hardness => Icon::Water,
            Self::Language => Icon::Language,
            Self::Radio => Icon::Module,
            #[cfg(feature = "surface")]
            Self::Rate => Icon::Pictures,
            Self::Saving => Icon::Energy,
            Self::Temperature => Icon::Temperature,
            Self::Tones => Icon::Speaker,
        }
    }

    /// Get its name.
    pub const fn name(self) -> Words {
        match self {
            Self::AutoOff => Words("Ausschalten nach", "Switch off after"),
            Self::Brightness => Words("Helligkeit", "Brightness"),
            Self::Dark => Words("Display aus nach", "Display off after"),
            Self::Dim => Words("Helligkeit Standby", "Standby brightness"),
            Self::Hardness => Words("Wasserhärte", "Water hardness"),
            Self::Language => Words("Sprache", "Language"),
            Self::Radio => Words("Fernsteuerung", "Remote control"),
            #[cfg(feature = "surface")]
            Self::Rate => Words("Bildrate", "Picture rate"),
            Self::Saving => Words("Energie sparen", "Energy saving"),
            Self::Temperature => Words("Kaffeetemperatur", "Coffee temperature"),
            Self::Tones => Words("Töne", "Tones"),
        }
    }

    /// Get the words for the one with this `number`.
    pub fn option(self, number: u8, language: Language) -> Line {
        let words = match self {
            Self::AutoOff => Level::new(number).map(words::auto_off),
            Self::Brightness => return percent(number.saturating_add(1).saturating_mul(STEP)),
            Self::Dark => Some(match number {
                0 => Words("30 s", "30 s"),
                1 => Words("1 min", "1 min"),
                2 => Words("5 min", "5 min"),
                _ => Words("30 min", "30 min"),
            }),
            Self::Dim if number == 0 => Some(Words("wie am Tag", "as by day")),
            Self::Dim => {
                let comfort = Comfort { dim: Level::new(number).unwrap_or_default(), ..Comfort::default() };
                return percent(comfort.standby(Brightness::MOST).get());
            },
            Self::Hardness => Level::new(number).map(words::hardness),
            Self::Language => Some(if number == 0 { Words("Deutsch", "Deutsch") } else { Words("English", "English") }),
            Self::Radio => Some(words::radio(match number {
                0 => Radio::Off,
                1 => Radio::On,
                _ => Radio::Remote,
            })),
            #[cfg(feature = "surface")]
            Self::Rate => Some(if number == 0 { Words("50", "50") } else { Words("60", "60") }),
            Self::Saving => Some(if number == 0 { Words("aus", "off") } else { Words("ein", "on") }),
            Self::Temperature => Level::new(number).map(words::temperature),
            Self::Tones => Some(match number {
                0 => Words("aus", "off"),
                1 => Words("leise", "soft"),
                _ => Words("normal", "normal"),
            }),
        };
        Line::new().text(words.unwrap_or(Words::NONE).tell(language))
    }

    /// Get what stores the one with this `number`. 60 pictures for a second are
    /// only stored after the user has seen them.
    pub fn settings(self, number: u8, store: &Store) -> [Option<Setting>; 2] {
        let choices = |change: &dyn Fn(Choices) -> Choices| store.choices().map(|own| Setting::Choices(change(own)));
        let comfort =
            |change: &dyn Fn(Comfort) -> Comfort| choices(&|own| Choices { comfort: change(own.comfort), ..own });
        let switches =
            |change: &dyn Fn(Switches) -> Switches| store.switches().map(|own| Setting::Switches(change(own)));
        let is_on = number > 0;
        let own = match self {
            Self::AutoOff => Level::new(number).map(Setting::AutoOff),
            Self::Brightness => {
                let percent = number.saturating_add(1).saturating_mul(STEP);
                choices(&|own| Choices { brightness: Brightness::new(percent).unwrap_or(own.brightness), ..own })
            },
            Self::Dark => comfort(&|own| Comfort { dark: Level::new(number).unwrap_or(own.dark), ..own }),
            Self::Dim => comfort(&|own| Comfort { dim: Level::new(number).unwrap_or(own.dim), ..own }),
            Self::Hardness => Level::new(number).map(Setting::Hardness),
            Self::Language => {
                let language = if is_on { Language::English } else { Language::German };
                comfort(&|own| Comfort { language, ..own })
            },
            Self::Radio => Some(Setting::Radio(match number {
                0 => Radio::Off,
                1 => Radio::On,
                _ => Radio::Remote,
            })),
            #[cfg(feature = "surface")]
            Self::Rate => comfort(&|own| Comfort { is_quick: is_on, ..own }),
            Self::Saving => switches(&|own| Switches { is_saving: is_on, ..own }),
            Self::Temperature => Level::new(number).map(Setting::Temperature),
            Self::Tones => {
                let soft = comfort(&|own| Comfort { is_soft: number == 1, ..own }).filter(|_| is_on);
                return [switches(&|own| Switches { has_tones: is_on, ..own }), soft];
            },
        };
        [own, None]
    }
}

/// Get percent in words.
fn percent(number: u8) -> Line { Line::new().number(number.into()).text(" %") }
