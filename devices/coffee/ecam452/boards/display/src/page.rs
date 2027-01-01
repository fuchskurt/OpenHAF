//! Content of the display.

use crate::{picture::Picture, touch::Key};
use ecam_display::permission::Permission;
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
const ROWS: [i32; 4] = [130, 170, 225, 265];

/// Distance of the top of a line from its baseline.
const ASCENT: i32 = 16;

/// Names of the values.
const NAMES: [&str; 4] = ["Version", "Leistungsplatine", "Taste", "Fernsteuerung"];

/// What the page shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Content {
    /// Whether the power board answers.
    pub is_linked:  bool,
    /// Key that is touched.
    pub key:        Option<Key>,
    /// Permission for remote control.
    pub permission: Permission,
}

impl Content {
    /// Get the values.
    const fn values(self) -> [&'static str; 4] {
        let link = if self.is_linked { "antwortet" } else { "antwortet nicht" };
        let key = match self.key {
            None => "",
            Some(Key::Cold) => "Cold",
            Some(Key::Favourites) => "Favourites",
            Some(Key::Hot) => "Hot",
            Some(Key::ToGo) => "To Go",
        };
        let permission = match self.permission {
            Permission::Given => "erlaubt",
            Permission::Greeting | Permission::Waiting(_) | Permission::Writing => "weiter halten",
            Permission::Idle => "Favourites 5 s halten",
            Permission::Refused => "abgelehnt",
        };
        [env!("CARGO_PKG_VERSION"), link, key, permission]
    }
}

/// Page, which draws only what changes.
pub struct Page {
    /// Picture.
    picture: Picture,
    /// What it shows.
    shown:   Option<[&'static str; 4]>,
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
            write(&mut self.picture, Point::new(left, row), Rgb565::YELLOW, Alignment::Left, value);
        }
    }
}

/// Write a text.
fn write(picture: &mut Picture, place: Point, colour: Rgb565, alignment: Alignment, text: &str) {
    let Ok(_end) = Text::with_alignment(text, place, MonoTextStyle::new(&FONT_10X20, colour), alignment).draw(picture);
}
