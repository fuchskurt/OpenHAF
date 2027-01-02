//! Updates of the boards and of the pictures.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{COLUMN, KEY, KEYS, key};
use crate::{
    action::Action,
    client::Client,
    draw::{
        face::Disc,
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
        symbol::Sign,
    },
    screen::Look,
    words::Words,
};
use ecam_model::time::Millis;
use ecam_talk::news::{Item, News, Stage};

/// Disc of what gets an update.
const DISC: Area = Area::new([268, 70], [180, 180]);

/// What gets an update.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// Display board.
    Display,
    /// Radio module.
    Module,
    /// Pictures.
    Pictures,
    /// Power board.
    Power,
}

impl Target {
    /// All of them.
    const ALL: [Self; 4] = [Self::Power, Self::Display, Self::Module, Self::Pictures];

    /// Get its symbol.
    const fn disc(self) -> Disc {
        match self {
            Self::Display => Disc::Display,
            Self::Module => Disc::Module,
            Self::Pictures => Disc::Pictures,
            Self::Power => Disc::Board,
        }
    }

    /// Get its entry in the `news`.
    const fn item(self, news: &News) -> Item {
        match self {
            Self::Display => news.display,
            Self::Module => news.module,
            Self::Pictures => news.pictures,
            Self::Power => news.power,
        }
    }

    /// Get its name.
    const fn words(self) -> Words {
        match self {
            Self::Display => Words("Display", "Display"),
            Self::Module => Words("Funkmodul", "Radio module"),
            Self::Pictures => Words("Bilder des Displays", "Pictures of the display"),
            Self::Power => Words("Leistungsplatine", "Power board"),
        }
    }
}

/// Get what has ended between the news `before` and the present `news`, and
/// whether it has worked. An end is told on while another update runs.
pub fn ended(before: &News, news: &News) -> Option<(Target, bool)> {
    let new = Target::ALL.into_iter().filter(|own| own.item(before).stage != own.item(news).stage);
    new.into_iter().find_map(|own| match own.item(news).stage {
        Stage::Done => Some((own, true)),
        Stage::Failed => Some((own, false)),
        Stage::Announced | Stage::None | Stage::Running(_) | Stage::Waiting => None,
    })
}

/// Whether the `news` still tell the end of an update.
pub const fn is_told(target: Target, news: &News) -> bool {
    matches!(target.item(news).stage, Stage::Done | Stage::Failed)
}

/// Draw the page of an update that runs or has ended. Returns whether there is
/// one. The pictures come beside the use of the machine and have no page while
/// they run.
pub fn running(look: &Look, now: Millis, client: &Client, scene: &mut Scene) -> bool {
    let news = client.news();
    let begun =
        Target::ALL.into_iter().filter(|&own| own != Target::Pictures).find_map(|own| match own.item(news).stage {
            Stage::Announced => Some((own, None)),
            Stage::Running(percent) => Some((own, Some(percent))),
            Stage::Done | Stage::Failed | Stage::None | Stage::Waiting => None,
        });
    if let Some((target, percent)) = begun.filter(|_| client.is_updating(now)) {
        draw(target, scene);
        let text = match (target, percent) {
            (Target::Display, _) => {
                Words("Das Display bleibt etwa eine Minute dunkel", "The display stays dark for about a minute")
            },
            (_, None) => Words("Beginnt jetzt", "Begins now"),
            (_, Some(_)) => Words("Neue Firmware wird geladen", "New firmware is being loaded"),
        };
        state(text, Colour::AMBER, 138, scene);
        if let Some(own) = percent {
            amount(own, scene);
        }
        let warning = COLUMN.lines(252, 306);
        scene.sign(warning.left(28), Sign::Warning, Colour::AMBER);
        let words = Words("Stecker nicht ziehen", "Do not pull the plug").tell(scene.language());
        scene.paragraph(warning.without(36), Style::new(Type::Side), Flow::Middle, words);
        return true;
    }
    let Some((target, has_worked)) = look.ended.filter(|_| client.is_linked(now)) else { return false };
    draw(target, scene);
    let (text, colour) = if has_worked {
        (Words("Ist auf dem neuesten Stand", "Is up to date"), Colour::AMBER)
    } else if target == Target::Pictures {
        let text = Words(
            "Das Laden ist fehlgeschlagen. Ein neuer Versuch setzt es fort",
            "Loading has failed. Another attempt goes on with it",
        );
        (text, Colour::STOP)
    } else {
        (
            Words(
                "Das Update ist fehlgeschlagen. Es läuft die Version von vorher",
                "The update has failed. The version before runs on",
            ),
            Colour::STOP,
        )
    };
    state(text, colour, 240, scene);
    key(KEYS.left(KEY), Metal::Main, Words("Fertig", "Done"), Action::Close, scene);
    true
}

/// Draw the progress as an amount and as a ring of light.
fn amount(percent: u8, scene: &mut Scene) {
    let line = Line::new().number(percent.into());
    let width = scene.text(COLUMN.lines(136, 206), Style::new(Type::Amount), line.as_str());
    let unit = COLUMN.lines(164, 200).without(width.saturating_add(8));
    scene.text(unit, Style::new(Type::Unit).with(Colour::FAINT), "%");
    if !scene.ring(DISC, percent) {
        scene.bar(COLUMN.lines(212, 220), u32::from(percent).saturating_mul(10), Colour::AMBER);
    }
}

/// Draw which board it is.
fn draw(target: Target, scene: &mut Scene) {
    let language = scene.language();
    scene.disc(DISC, target.disc(), false);
    scene.text(COLUMN.lines(20, 54), Style::new(Type::Title).at(Align::Left), "Update");
    scene.text(COLUMN.lines(56, 84), Style::new(Type::State).with(Colour::FAINT), target.words().tell(language));
}

/// Draw what happens.
fn state(text: Words, colour: Colour, bottom: u16, scene: &mut Scene) {
    let style = Style::new(Type::State).with(colour);
    scene.paragraph(COLUMN.wider(20).lines(86, bottom), style, Flow::Top, text.tell(scene.language()));
}
