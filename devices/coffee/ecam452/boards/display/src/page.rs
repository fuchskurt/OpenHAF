//! Content of the display.

use crate::{picture::Picture, touch::Key};
use ecam_display::update::Standing;
use embedded_graphics::{
    Drawable as _,
    draw_target::DrawTarget as _,
    geometry::{Point, Size},
    mono_font::{MonoTextStyle, iso_8859_1::FONT_10X20},
    pixelcolor::{Rgb565, RgbColor as _, WebColors as _},
    primitives::{Primitive as _, PrimitiveStyle, Rectangle},
    text::{Alignment, Text},
};

/// Background.
const BACKGROUND: Rgb565 = Rgb565::CSS_MIDNIGHT_BLUE;

/// Left edge of the names and of the values.
const COLUMNS: [i32; 2] = [40, 220];

/// Baselines of the values.
const ROWS: [i32; 4] = [130, 170, 210, 265];

/// Distance of the top of a line from its baseline.
const ASCENT: i32 = 16;

/// Names of the values.
const NAMES: [&str; 4] = ["Version", "Leistungsplatine", "Speicherplatz", "Taste"];

/// What the page shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Content {
    /// Whether the power board answers.
    pub is_linked: bool,
    /// Whether the place has the firmware that runs.
    pub is_own:    bool,
    /// Key that is touched.
    pub key:       Option<Key>,
    /// State of the place.
    pub standing:  Standing,
}

impl Content {
    /// Get the values.
    const fn values(self) -> [[&'static str; 2]; 4] {
        let mark = if self.is_own { ", l\u{E4}uft" } else { "" };
        let state = match self.standing {
            Standing::Confirmed => "best\u{E4}tigt",
            Standing::Empty => "leer",
            Standing::Fresh => "neu",
            Standing::Spent => "ohne Start",
        };
        let link = if self.is_linked { "antwortet" } else { "antwortet nicht" };
        let key = match self.key {
            None => "",
            Some(Key::Cold) => "Cold",
            Some(Key::Favourites) => "Favourites",
            Some(Key::Hot) => "Hot",
            Some(Key::ToGo) => "To Go",
        };
        [[env!("CARGO_PKG_VERSION"), ""], [link, ""], [state, mark], [key, ""]]
    }
}

/// Page, which draws only what changes.
pub struct Page {
    /// Picture.
    picture: Picture,
    /// What it shows.
    shown:   Option<[[&'static str; 2]; 4]>,
}

impl Page {
    /// Draw the page without its values.
    pub fn new(mut picture: Picture) -> Self {
        let Ok(()) = picture.clear(BACKGROUND);
        write(&mut picture, Point::new(240, 60), Rgb565::WHITE, Alignment::Center, "OpenHAF Display");
        let [left, _] = COLUMNS;
        for (row, name) in ROWS.into_iter().zip(NAMES) {
            write(&mut picture, Point::new(left, row), Rgb565::CSS_LIGHT_GRAY, Alignment::Left, name);
        }
        Self { picture, shown: None }
    }

    /// Show the values.
    pub fn show(&mut self, content: Content) {
        let values = content.values();
        let shown = self.shown.replace(values).map_or([None; 4], |old| old.map(Some));
        let [_, left] = COLUMNS;
        for ((row, value), old) in ROWS.into_iter().zip(values).zip(shown) {
            if old == Some(value) {
                continue;
            }
            let area = Rectangle::new(Point::new(left, row.saturating_sub(ASCENT)), Size::new(250, 22));
            let Ok(()) = area.into_styled(PrimitiveStyle::with_fill(BACKGROUND)).draw(&mut self.picture);
            let mut place = Point::new(left, row);
            for part in value {
                place = write(&mut self.picture, place, Rgb565::YELLOW, Alignment::Left, part);
            }
        }
    }
}

/// Write a text, and get the place behind it.
fn write(picture: &mut Picture, place: Point, colour: Rgb565, alignment: Alignment, text: &str) -> Point {
    let Ok(end) = Text::with_alignment(text, place, MonoTextStyle::new(&FONT_10X20, colour), alignment).draw(picture);
    end
}
