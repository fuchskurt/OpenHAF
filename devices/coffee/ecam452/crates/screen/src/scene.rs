//! Drawing of a page as a list of areas and masks, and the areas that can be
//! touched.

use crate::{
    action::Action,
    face::{Face, Glyph},
    symbol::{Picture, Sign},
};
use core::iter;
#[cfg(feature = "surface")]
use ecam_pictures::layer::{Body, Glow, Layer, Letter, Rings, Solid, Steam, Surface};

/// Width of the display in points.
pub const WIDTH: u16 = 480;
/// Height of the display in points.
pub const HEIGHT: u16 = 320;

/// Most shapes of a page.
const SHAPES: usize = if cfg!(feature = "surface") { 400 } else { 640 };
/// Most areas that can be touched.
const ZONES: usize = 48;
/// Radius of a rounded corner.
const RADIUS: u16 = 10;
/// Space between the lines of a text.
const LEADING: u16 = 2;

/// Colour with 5 bits of red, 6 of green and 5 of blue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Colour(u16);

impl Colour {
    /// Background.
    pub(crate) const BACK: Self = Self::new(0x0C, 0x0F, 0x14);
    /// Text that is less important.
    pub(crate) const FAINT: Self = Self::new(0x9A, 0xA6, 0xB4);
    /// Start of something.
    pub(crate) const GO: Self = Self::new(0x1F, 0x8A, 0x4C);
    /// What is chosen.
    pub(crate) const GOLD: Self = Self::new(0xE8, 0xA8, 0x54);
    /// What is touched.
    pub(crate) const PRESSED: Self = Self::new(0x44, 0x54, 0x68);
    /// End of something.
    pub(crate) const STOP: Self = Self::new(0xB8, 0x34, 0x2E);
    /// Text.
    pub(crate) const TEXT: Self = Self::new(0xF4, 0xF6, 0xF8);
    /// Tile.
    pub(crate) const TILE: Self = Self::new(0x1E, 0x26, 0x30);

    /// Get the bits of a point.
    #[inline]
    #[must_use = "the bits are only read"]
    pub const fn bits(self) -> u16 { self.0 }

    /// Create a colour from 8 bits of red, green and blue.
    const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self(
            (u16::from_le_bytes([red, 0]) & 0xF8).wrapping_shl(8)
                | (u16::from_le_bytes([green, 0]) & 0xFC).wrapping_shl(3)
                | u16::from_le_bytes([blue, 0]).wrapping_shr(3),
        )
    }

    /// Get 8 bits of red, green and blue.
    #[inline]
    #[must_use = "the parts are only read"]
    pub const fn parts(self) -> [u8; 3] {
        let [low, high] = self.0.to_le_bytes();
        let red = high & 0xF8;
        let green = (high.wrapping_shl(5) | low.wrapping_shr(3)) & 0xFC;
        let blue = low.wrapping_shl(3);
        [red | red.wrapping_shr(5), green | green.wrapping_shr(6), blue | blue.wrapping_shr(5)]
    }
}

/// Area of the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area {
    /// Height.
    pub height: u16,
    /// Width.
    pub width:  u16,
    /// Distance from the left.
    pub x:      u16,
    /// Distance from the top.
    pub y:      u16,
}

impl Area {
    /// Whole display.
    pub(crate) const ALL: Self = Self::new([0, 0], [WIDTH, HEIGHT]);

    /// Get the part `number` of `count` equal ones beside each other.
    pub(crate) const fn column(self, number: u16, count: u16, gap: u16) -> Self {
        let (offset, width) = share(self.width, number, count, gap);
        Self { width, x: self.x.saturating_add(offset), ..self }
    }

    /// Whether a place is in it.
    pub(crate) fn contains(self, [x, y]: [u16; 2]) -> bool {
        (self.x..self.x.saturating_add(self.width)).contains(&x)
            && (self.y..self.y.saturating_add(self.height)).contains(&y)
    }

    /// Get its left part with this width.
    pub(crate) const fn left(self, width: u16) -> Self { Self { width, ..self } }

    /// Get its part between two distances from its top.
    pub(crate) const fn lines(self, from: u16, to: u16) -> Self {
        Self { height: to.saturating_sub(from), y: self.y.saturating_add(from), ..self }
    }

    /// Get it without this much at the left and at the right.
    pub(crate) const fn narrowed(self, margin: u16) -> Self {
        Self { width: self.width.saturating_sub(margin.saturating_mul(2)), x: self.x.saturating_add(margin), ..self }
    }

    /// Create with a place and a size.
    pub(crate) const fn new([x, y]: [u16; 2], [width, height]: [u16; 2]) -> Self { Self { height, width, x, y } }

    /// Get its right part with this width.
    pub(crate) const fn right(self, width: u16) -> Self {
        Self { width, x: self.x.saturating_add(self.width).saturating_sub(width), ..self }
    }

    /// Get the part `number` of `count` equal ones below each other.
    pub(crate) const fn row(self, number: u16, count: u16, gap: u16) -> Self {
        let (offset, height) = share(self.height, number, count, gap);
        Self { height, y: self.y.saturating_add(offset), ..self }
    }

    /// Get it with this much more at the top, to touch it.
    pub(crate) const fn taller(self, more: u16) -> Self {
        Self { height: self.height.saturating_add(more), y: self.y.saturating_sub(more), ..self }
    }

    /// Get it with this much more at the right.
    pub(crate) const fn wider(self, more: u16) -> Self { Self { width: self.width.saturating_add(more), ..self } }

    /// Get it without its left part of this width.
    pub(crate) const fn without(self, width: u16) -> Self {
        Self { width: self.width.saturating_sub(width), x: self.x.saturating_add(width), ..self }
    }
}

/// Place of a text in its area.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Align {
    /// At the left.
    Left,
    /// In the middle.
    Middle,
    /// At the right.
    Right,
}

/// Text with its look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Style {
    /// Place.
    pub align:  Align,
    /// Colour.
    pub colour: Colour,
    /// Face.
    pub face:   Face,
}

impl Style {
    /// Large digits.
    pub(crate) const AMOUNT: Self = Self { align: Align::Left, colour: Colour::TEXT, face: Face::Amount };
    /// Small text.
    pub(crate) const SMALL: Self = Self { align: Align::Left, colour: Colour::TEXT, face: Face::Small };
    /// Text.
    pub(crate) const TEXT: Self = Self { align: Align::Left, colour: Colour::TEXT, face: Face::Text };

    /// Get it with another place.
    pub(crate) const fn at(self, align: Align) -> Self { Self { align, ..self } }

    /// Get it with another colour.
    pub(crate) const fn with(self, colour: Colour) -> Self { Self { colour, ..self } }
}

/// Part of a drawing. Beside areas and masks a page has parts of the flash only
/// with the feature `surface`, and only those that are there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// Content of a glass.
    #[cfg(feature = "surface")]
    Body(Body),
    /// Area in one colour.
    Fill(Area, Colour),
    /// Background of a page with a glow, always the lowest shape.
    #[cfg(feature = "surface")]
    Glow(Glow),
    /// Picture that is not scaled.
    #[cfg(feature = "surface")]
    Layer(Layer),
    /// Character of a font in the flash.
    #[cfg(feature = "surface")]
    Letter(Letter),
    /// Colour that covers what is below as the mask says. Its place is that of
    /// the upper left point.
    Mask([u16; 2], Glyph, Colour),
    /// Rings on a liquid.
    #[cfg(feature = "surface")]
    Rings(Rings),
    /// Part of the machine with its depth.
    #[cfg(feature = "surface")]
    Solid(Solid),
    /// Steam.
    #[cfg(feature = "surface")]
    Steam(Steam),
    /// Surface of a liquid.
    #[cfg(feature = "surface")]
    Surface(Surface),
}

/// Drawing of a page.
#[derive(Debug)]
pub struct Scene {
    /// Number of the used shapes.
    count:     usize,
    /// What is touched.
    pressed:   Option<Action>,
    /// Shapes, the lowest one first.
    shapes:    [Shape; SHAPES],
    /// Number of the used areas.
    touchable: usize,
    /// Areas that can be touched.
    zones:     [(Area, Action); ZONES],
}

impl Scene {
    /// Get what is at a place.
    pub(crate) fn action_at(&self, place: [u16; 2]) -> Option<Action> {
        let zones = self.zones.get(..self.touchable).unwrap_or_default();
        zones.iter().find(|&&(area, _)| area.contains(place)).map(|&(_, action)| action)
    }

    /// Add a part. Without room it is left out.
    fn add(&mut self, shape: Shape) {
        if let Some(place) = self.shapes.get_mut(self.count) {
            *place = shape;
            self.count = self.count.saturating_add(1);
        }
    }

    /// Begin a page with only its background.
    pub(crate) fn begin(&mut self, pressed: Option<Action>) {
        self.count = 0;
        self.touchable = 0;
        self.pressed = pressed;
        self.fill(Area::ALL, Colour::BACK);
    }

    /// Fill an area.
    pub(crate) fn fill(&mut self, area: Area, colour: Colour) {
        if area.width > 0 && area.height > 0 {
            self.add(Shape::Fill(area, colour));
        }
    }

    /// Get the colour of something that can be touched: `usual` or that of a
    /// touch.
    fn look(&self, action: Action, usual: Colour) -> Colour {
        if self.pressed == Some(action) { Colour::PRESSED } else { usual }
    }

    /// Create an empty drawing.
    #[cfg_attr(feature = "surface", expect(clippy::large_stack_arrays, reason = "the board makes it in its place"))]
    #[inline]
    #[must_use = "the drawing is only made"]
    pub const fn new() -> Self {
        Self {
            count:     0,
            pressed:   None,
            shapes:    [Shape::Fill(Area::ALL, Colour::BACK); SHAPES],
            touchable: 0,
            zones:     [(Area::ALL, Action::Back); ZONES],
        }
    }

    /// Whether an area does this.
    pub(crate) fn offers(&self, action: Action) -> bool {
        self.zones.get(..self.touchable).unwrap_or_default().iter().any(|&(_, own)| own == action)
    }

    /// Add an area with rounded corners.
    pub(crate) fn panel(&mut self, area: Area, colour: Colour) {
        let inner = area.height.saturating_sub(RADIUS.saturating_mul(2));
        let side = Area { height: inner, width: RADIUS, x: area.x, y: area.y.saturating_add(RADIUS) };
        let right = area.x.saturating_add(area.width).saturating_sub(RADIUS);
        let bottom = area.y.saturating_add(area.height).saturating_sub(RADIUS);
        self.fill(area.narrowed(RADIUS), colour);
        self.fill(side, colour);
        self.fill(Area { x: right, ..side }, colour);
        for (code, place) in (0..).zip([[area.x, area.y], [right, area.y], [area.x, bottom], [right, bottom]]) {
            if let Some(glyph) = Face::Corners.find(code) {
                self.symbol(place, Some(glyph), colour);
            }
        }
    }

    /// Write a text of several lines around the middle of an area. A line ends
    /// at a space or behind a hyphen.
    pub(crate) fn paragraph(&mut self, area: Area, style: Style, text: &str) {
        let height = style.face.height().saturating_add(LEADING);
        let count: u16 = lines(style.face, area.width, text).count().saturating_cast();
        // nonzero: a constant.
        let mut top = area.y.saturating_add(area.height.saturating_sub(count.saturating_mul(height)).wrapping_div(2));
        for line in lines(style.face, area.width, text) {
            self.text(Area { height, y: top, ..area }, style, line);
            top = top.saturating_add(height);
        }
    }

    /// Add a large symbol in the middle of an area.
    pub(crate) fn picture(&mut self, area: Area, picture: Picture, colour: Colour) {
        self.symbol(centred(area, Face::Pictures.height()), picture.glyph(), colour);
    }

    /// Get the shapes, the lowest one first.
    #[inline]
    #[must_use = "the shapes are only read"]
    pub fn shapes(&self) -> &[Shape] { self.shapes.get(..self.count).unwrap_or_default() }

    /// Add a symbol in the middle of an area.
    pub(crate) fn sign(&mut self, area: Area, sign: Sign, colour: Colour) {
        self.symbol(centred(area, Face::Signs.height()), sign.glyph(), colour);
    }

    /// Add a mask of the square or the line at `place`.
    fn symbol(&mut self, [x, y]: [u16; 2], mask: Option<Glyph>, colour: Colour) {
        if let Some(glyph) = mask
            && glyph.size() != [0; 2]
        {
            let [left, top] = glyph.place().map(u16::from);
            self.add(Shape::Mask([x.saturating_add(left), y.saturating_add(top)], glyph, colour));
        }
    }

    /// Write a line in the middle of the height of an area. What does not fit
    /// is replaced by an ellipsis.
    pub(crate) fn text(&mut self, area: Area, style: Style, text: &str) {
        let Style { align, colour, face } = style;
        let (own, rest) = fit(face, area.width, text);
        let width = face.width(own).saturating_add(face.width(rest));
        let free = area.width.saturating_sub(width);
        let offset = match align {
            Align::Left => 0,
            // nonzero: a constant.
            Align::Middle => free.wrapping_div(2),
            Align::Right => free,
        };
        let mut x = area.x.saturating_add(offset);
        // nonzero: a constant.
        let y = area.y.saturating_add(area.height.saturating_sub(face.height()).wrapping_div(2));
        for glyph in own.chars().chain(rest.chars()).filter_map(|one| face.character(one)) {
            self.symbol([x, y], Some(glyph), colour);
            x = x.saturating_add(glyph.advance().into());
        }
    }

    /// Let an area be touched, and get its colour.
    pub(crate) fn touch(&mut self, area: Area, action: Action, usual: Colour) -> Colour {
        if let Some(place) = self.zones.get_mut(self.touchable) {
            *place = (area, action);
            self.touchable = self.touchable.saturating_add(1);
        }
        self.look(action, usual)
    }
}

impl Default for Scene {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Get the place of a square with this `side` in the middle of an area.
fn centred(area: Area, side: u16) -> [u16; 2] {
    // nonzero: a constant.
    let [x, y] = [area.width, area.height].map(|length| length.saturating_sub(side).wrapping_div(2));
    [area.x.saturating_add(x), area.y.saturating_add(y)]
}

/// Get what of `text` fits into `width`, and the ellipsis if it is not all.
fn fit(face: Face, width: u16, text: &str) -> (&str, &'static str) {
    if face.width(text) <= width {
        return (text, "");
    }
    let rest = "\u{2026}";
    let room = width.saturating_sub(face.width(rest));
    let fitting = text.char_indices().map(|(end, _)| text.get(..end).unwrap_or_default());
    (fitting.take_while(|own| face.width(own) <= room).last().unwrap_or_default(), rest)
}

/// Split `text` into lines that fit into `width`.
fn lines(face: Face, width: u16, text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let ends = rest.match_indices([' ', '-', '\n']).map(|(place, _)| place.saturating_add(1));
        let mut end = 0_usize;
        for next in ends.chain([rest.len()]) {
            let line = rest.get(..next).unwrap_or_default();
            if end > 0 && face.width(line.trim_end()) > width {
                break;
            }
            end = next;
            if line.ends_with('\n') {
                break;
            }
        }
        let (line, others) = rest.split_at_checked(end)?;
        rest = others;
        Some(line.trim_end())
    })
}

/// Get offset and length of the part `number` of `count` ones of a `length`.
const fn share(length: u16, number: u16, count: u16, gap: u16) -> (u16, u16) {
    let gaps = gap.saturating_mul(count.saturating_sub(1));
    let Some(own) = length.saturating_sub(gaps).checked_div(count) else { return (0, 0) };
    (number.saturating_mul(own.saturating_add(gap)), own)
}

#[cfg(test)]
mod tests {
    use super::{Align, Area, Colour, Scene, Shape, Style, fit, lines};
    use crate::{action::Action, face::Face};
    use alloc::{boxed::Box, vec::Vec};

    #[test]
    fn a_text_is_split_at_spaces_and_hyphens() {
        for (text, expected) in [
            ("Eis-Latte Macchiato", &["Eis-Latte", "Macchiato"][..]),
            ("Kaffee", &["Kaffee"]),
            ("", &[]),
            ("Donaudampfschifffahrt auf", &["Donaudampfschifffahrt", "auf"]),
            ("a\nb", &["a", "b"]),
        ] {
            let found: Vec<&str> = lines(Face::Small, 130, text).collect();
            assert_eq!(found, expected, "{text}");
        }
    }

    #[test]
    fn a_long_text_gets_an_ellipsis() {
        assert_eq!(fit(Face::Small, 200, "kurz"), ("kurz", ""), "it fits");
        let (own, rest) = fit(Face::Small, 60, "lang genug");
        assert!("lang genug".starts_with(own) && !own.is_empty() && rest == "\u{2026}", "{own}");
    }

    #[test]
    fn colours_keep_their_parts() {
        assert_eq!(Colour::new(0xFF, 0, 0).bits(), 0xF800, "red");
        assert_eq!(Colour::new(0, 0xFF, 0).bits(), 0x07E0, "green");
        assert_eq!(Colour::new(0, 0, 0xFF).bits(), 0x001F, "blue");
        for colour in [Colour::TEXT, Colour::GOLD, Colour::GO] {
            let [red, green, blue] = colour.parts();
            assert_eq!(Colour::new(red, green, blue), colour, "{colour:?}");
        }
    }

    #[test]
    fn a_full_drawing_leaves_the_rest_out() {
        let mut scene = Box::new(Scene::new());
        scene.begin(None);
        for _ in 0..700_u16 {
            scene.fill(Area::ALL, Colour::BACK);
            let _colour = scene.touch(Area::ALL, Action::Back, Colour::TILE);
        }
        scene.text(Area::ALL, Style::TEXT.at(Align::Right), "Text");
        assert!(scene.shapes().iter().all(|shape| matches!(*shape, Shape::Fill(..))), "no text");
        assert_eq!(scene.action_at([1, 1]), Some(Action::Back), "the first ones stay");
    }

    #[test]
    fn parts_of_an_area_share_it() {
        let area = Area::new([8, 44], [464, 268]);
        let columns = [0, 1, 2].map(|number| area.column(number, 3, 8));
        assert_eq!(columns.map(|own| (own.x, own.width)), [(8, 149), (165, 149), (322, 149)], "columns");
        assert_eq!(area.row(1, 2, 8), Area::new([8, 182], [464, 130]), "rows");
        assert_eq!(area.right(64), Area::new([408, 44], [64, 268]), "right");
        assert!(area.contains([8, 44]) && !area.contains([472, 44]), "edges");
    }
}
