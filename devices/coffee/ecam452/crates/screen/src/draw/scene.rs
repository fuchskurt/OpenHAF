//! Drawing of a page as a list of areas and masks, and the areas that can be
//! touched.

use crate::{
    action::Action,
    draw::{
        face::{Disc, Face, Glyph, Icon},
        font::{Font, Mark, Type},
        symbol::Sign,
    },
};
#[cfg(feature = "surface")] use core::iter;
use ecam_messages::setting::Language;
#[cfg(feature = "surface")]
use ecam_pictures::{
    album::{Album, Picture},
    layer::{Body, Dial, Glow, Layer, Lens, Letter, Paint, Rings, Scaled, Solid, Steam, Surface, Tint, Window},
    part::{Family, Part},
};

/// Width of the display in points.
pub const WIDTH: u16 = 480;
/// Height of the display in points.
pub const HEIGHT: u16 = 320;

/// Most shapes of a page.
const SHAPES: usize = if cfg!(feature = "surface") { 512 } else { 640 };
/// Most areas that can be touched.
const ZONES: usize = 48;
/// Most points between a page and its place with which its water is drawn.
#[cfg(feature = "surface")]
const FIXED: u16 = 36;
/// Opacity of a ring whose share is not known.
#[cfg(feature = "surface")]
const FAINT: u8 = 70;
/// Radius of a rounded corner.
const RADIUS: u16 = 10;

/// Brightness of a key that is touched.
#[cfg(feature = "surface")]
const HELD: u8 = 160;

/// Colour with 5 bits of red, 6 of green and 5 of blue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Colour(u16);

impl Colour {
    /// Main colour: hot drinks, the care and what has to be done.
    pub(crate) const AMBER: Self = Self::new(246, 178, 92);
    /// Background.
    pub(crate) const BACK: Self = Self::new(8, 11, 16);
    /// Text that is less important.
    pub(crate) const FAINT: Self = Self::new(196, 201, 209);
    /// Favourites.
    pub(crate) const GOLD: Self = Self::new(240, 200, 110);
    /// Groove of a bar.
    pub(crate) const GROOVE: Self = Self::new(54, 58, 66);
    /// Cold drinks.
    pub(crate) const ICE: Self = Self::new(132, 200, 240);
    /// Text on copper.
    pub(crate) const INK: Self = Self::new(42, 22, 5);
    /// What cannot be used now.
    pub(crate) const PALE: Self = Self::new(126, 132, 142);
    /// What is touched.
    pub(crate) const PRESSED: Self = Self::new(0x44, 0x54, 0x68);
    /// Drinks to go.
    pub(crate) const SILVER: Self = Self::new(214, 221, 230);
    /// End of something.
    pub(crate) const STOP: Self = Self::new(255, 107, 94);
    /// Text.
    pub(crate) const TEXT: Self = Self::new(246, 247, 249);
    /// Key without a picture.
    pub(crate) const TILE: Self = Self::new(0x1E, 0x26, 0x30);

    /// Get the bits of a point.
    #[inline]
    #[must_use = "the bits are only read"]
    pub const fn bits(self) -> u16 { self.0 }

    /// Create a colour from the bits of a point.
    #[cfg(feature = "surface")]
    #[inline]
    #[must_use = "the colour is only made"]
    pub const fn from_bits(bits: u16) -> Self { Self(bits) }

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

    /// Get the smallest area with this one and another one.
    #[cfg(feature = "surface")]
    fn around(self, other: Self) -> Self {
        let span = |one: u16, length: u16, next: u16, size: u16| {
            let begin = one.min(next);
            (begin, one.saturating_add(length).max(next.saturating_add(size)).saturating_sub(begin))
        };
        let (x, width) = span(self.x, self.width, other.x, other.width);
        let (y, height) = span(self.y, self.height, other.y, other.height);
        Self { height, width, x, y }
    }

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

    /// Get its part on the display `across` points farther to the right and
    /// `down` points farther down.
    fn shifted(self, [across, down]: [i16; 2]) -> Option<Self> {
        let moved = |from: u16, length: u16, way: i16, most: u16| {
            [from, from.saturating_add(length)]
                .map(|own| i32::from(own).saturating_add(way.into()).clamp(0_i32, most.into()).saturating_cast::<u16>())
        };
        let [left, right] = moved(self.x, self.width, across, WIDTH);
        let [top, end] = moved(self.y, self.height, down, HEIGHT);
        (right > left && end > top).then_some(Self {
            height: end.saturating_sub(top),
            width:  right.saturating_sub(left),
            x:      left,
            y:      top,
        })
    }

    /// Get its part on the display.
    #[cfg(feature = "surface")]
    pub(crate) fn visible(self) -> Option<Self> {
        let width = self.width.min(WIDTH.saturating_sub(self.x));
        let height = self.height.min(HEIGHT.saturating_sub(self.y));
        (width > 0 && height > 0).then_some(Self { height, width, ..self })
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

/// Place of a text of several lines in its area.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Flow {
    /// Around the middle.
    Middle,
    /// From the top on.
    Top,
}

/// Text with its look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Style {
    /// Place.
    pub align:  Align,
    /// Colour.
    pub colour: Colour,
    /// Kind, which has a font.
    pub kind:   Type,
}

impl Style {
    /// Get it with another place.
    pub(crate) const fn at(self, align: Align) -> Self { Self { align, ..self } }

    /// Get the look of a `kind` of text.
    pub(crate) const fn new(kind: Type) -> Self { Self { align: Align::Left, colour: Colour::TEXT, kind } }

    /// Get it with another colour.
    pub(crate) const fn with(self, colour: Colour) -> Self { Self { colour, ..self } }
}

/// Look of a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Metal {
    /// Copper for a short word.
    Badge,
    /// Groove for a choice.
    Choice,
    /// What is chosen in it.
    Chosen,
    /// Copper for the main action.
    Main,
    /// Small disc.
    Round,
    /// Black metal.
    Side,
    /// Black metal with a red light.
    Stop,
    /// Tile.
    Tile,
    /// Tile of something that is on.
    #[cfg(feature = "surface")]
    TileOn,
}

impl Metal {
    /// Get the colour of the key without a picture.
    const fn colour(self) -> Colour {
        match self {
            Self::Choice | Self::Round | Self::Side | Self::Stop | Self::Tile => Colour::TILE,
            Self::Badge | Self::Chosen | Self::Main => Colour::AMBER,
            #[cfg(feature = "surface")]
            Self::TileOn => Colour::GROOVE,
        }
    }

    /// Get the colour of a text on it.
    pub(crate) const fn ink(self) -> Colour {
        if matches!(self, Self::Badge | Self::Chosen | Self::Main) { Colour::INK } else { Colour::TEXT }
    }

    /// Get its picture.
    #[cfg(feature = "surface")]
    const fn part(self) -> Option<Part> {
        macro_rules! key {
            ($name:literal) => {
                const { Part::named(Family::Key, $name) }
            };
        }
        match self {
            Self::Badge => key!("badge"),
            Self::Choice => key!("choice"),
            Self::Chosen => key!("choice-chosen"),
            Self::Main => key!("start"),
            Self::Round => key!("round"),
            Self::Side => key!("side"),
            Self::Stop => key!("stop"),
            Self::Tile => key!("tile"),
            Self::TileOn => key!("tile-active"),
        }
    }
}

/// What all shapes of a page need.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    /// Parts of the flash, `None` for plain pages.
    #[cfg(feature = "surface")]
    pub album:    Option<&'static Album<'static>>,
    /// Background.
    #[cfg(feature = "surface")]
    pub glow:     Glow,
    /// Language.
    pub language: Language,
    /// What is touched.
    pub pressed:  Option<Action>,
    /// Share of a page that has come, 255 for all of it.
    #[cfg(feature = "surface")]
    pub share:    u8,
    /// Points to the right and down between the page and its place.
    #[cfg(feature = "surface")]
    pub way:      [i16; 2],
}

/// Part of a drawing. Beside areas and masks a page has parts of the flash only
/// with the feature `surface`, and only those that are there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// Content of a glass.
    #[cfg(feature = "surface")]
    Body(Body),
    /// Line of light around a disc.
    #[cfg(feature = "surface")]
    Dial(Dial),
    /// Area in one colour.
    Fill(Area, Colour),
    /// Background of an area with a glow. The lowest shape has the whole
    /// display.
    #[cfg(feature = "surface")]
    Glow(Glow, Area),
    /// Picture that is not scaled.
    #[cfg(feature = "surface")]
    Layer(Layer),
    /// Lens through which the next shapes are seen.
    #[cfg(feature = "surface")]
    Lens(Lens),
    /// Character of a font in the flash.
    #[cfg(feature = "surface")]
    Letter(Letter),
    /// Colour that covers what is below as the mask says. Its place is that of
    /// the upper left point.
    Mask([u16; 2], Glyph, Colour),
    /// Rings on a liquid.
    #[cfg(feature = "surface")]
    Rings(Rings),
    /// Picture that is smaller than the stored one.
    #[cfg(feature = "surface")]
    Scaled(Scaled),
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

/// Neighbours among the shapes that are drawn into the same strip.
#[cfg(feature = "surface")]
#[derive(Clone, Copy, Debug)]
pub struct Group<'scene> {
    /// Number of the first shape.
    pub first:  usize,
    /// Lens through which they are seen, `None` for the usual ones.
    pub lens:   Option<Lens>,
    /// Shapes.
    pub shapes: &'scene [Shape],
}

/// Drawing of a page.
#[derive(Debug)]
pub struct Scene {
    /// Part of the display in which something can be touched.
    clip:      Area,
    /// Number of the used shapes.
    count:     usize,
    /// What all shapes need.
    frame:     Frame,
    /// Shapes, the lowest one first.
    shapes:    [Shape; SHAPES],
    /// Points by which the next shapes move to the right and down.
    shift:     [i16; 2],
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
    #[cfg(feature = "surface")]
    pub(crate) fn add(&mut self, shape: Shape) {
        let opacity = self.frame.share;
        let ([across, down], [right, below]) = (self.shift, self.frame.way);
        if let Some(own) = arriving(shape, [across.saturating_add(right), down.saturating_add(below)], opacity) {
            self.push(own);
        }
    }

    /// Add a part. Without room it is left out.
    #[cfg(not(feature = "surface"))]
    fn add(&mut self, shape: Shape) { self.push(shape); }

    /// Get the parts of the flash.
    #[cfg(feature = "surface")]
    pub(crate) const fn album(&self) -> Option<&'static Album<'static>> { self.frame.album }

    /// Draw a small symbol on a disc in the middle of an area. Returns whether
    /// it is there.
    #[cfg(feature = "surface")]
    pub(crate) fn badge(&mut self, area: Area, icon: Icon) -> bool {
        let part = const { Part::named(Family::Key, "round-small") };
        self.has_part(icon.part())
            && self.corners(centred(area, [44; 2]), part, u8::MAX)
            && self.icon(area, icon, Colour::AMBER)
    }

    /// Plain pages have only the symbols of the program.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "the surface draws it")]
    pub(crate) const fn badge(&mut self, _area: Area, _icon: Icon) -> bool { false }

    /// Draw a groove that is filled up to a `share` of 1000.
    pub(crate) fn bar(&mut self, area: Area, share: u32, colour: Colour) {
        #[cfg(feature = "surface")]
        let is_drawn = self.corners(area, const { Part::named(Family::Key, "slider") }, u8::MAX);
        #[cfg(not(feature = "surface"))]
        let is_drawn = false;
        if !is_drawn {
            self.rod(area, Colour::GROOVE);
        }
        let width = u32::from(area.width).saturating_mul(share.min(1_000)).checked_div(1_000).unwrap_or_default();
        #[cfg(feature = "surface")]
        if colour == Colour::AMBER
            && let Some(part) = const { Part::named(Family::Key, "slider-light") }
            && let Some(picture) = self.album().and_then(|album| album.find(part))
        {
            let place = [
                area.x.saturating_cast::<i16>().saturating_add(picture.entry.x),
                area.y.saturating_cast::<i16>().saturating_add(picture.entry.y),
            ];
            let size = [
                width.saturating_cast::<u16>().saturating_add_signed(picture.entry.x.saturating_neg()),
                picture.entry.height,
            ];
            let window = Some(Window { from: [0; 2], size });
            self.picture(Layer { alpha: u8::MAX, frame: 0, paint: Paint::Own(u8::MAX), part, place, window });
            return;
        }
        if width >= area.height.into() {
            self.rod(area.left(width.saturating_cast()), colour);
        }
    }

    /// Begin a page with only its background.
    pub(crate) fn begin(&mut self, frame: Frame) {
        self.clip = Area::ALL;
        self.count = 0;
        self.touchable = 0;
        self.frame = frame;
        self.shift = [0; 2];
        #[cfg(feature = "surface")]
        self.add(Shape::Glow(frame.glow, Area::ALL));
        #[cfg(not(feature = "surface"))]
        self.fill(Area::ALL, Colour::BACK);
    }

    /// Draw the corners of a picture that is larger than the `area`. Returns
    /// whether it is there.
    #[cfg(feature = "surface")]
    fn corners(&mut self, area: Area, part: Option<Part>, dim: u8) -> bool {
        let Some((own, picture)) = part.and_then(|key| Some((key, self.album()?.find(key)?))) else { return false };
        let margins = [picture.entry.x, picture.entry.y].map(i16::unsigned_abs);
        let sizes = [(area.x, area.width, picture.entry.width), (area.y, area.height, picture.entry.height)];
        let [across, down] = sizes.map(|(from, length, stored)| {
            move |margin: u16| {
                let whole = length.saturating_add(margin.saturating_mul(2)).min(stored);
                // nonzero: a constant.
                let first = whole.wrapping_div(2);
                let rest = whole.saturating_sub(first);
                let begin = from.saturating_cast::<i16>().saturating_sub_unsigned(margin);
                [(0, begin, first), (stored.saturating_sub(rest), begin.saturating_add_unsigned(first), rest)]
            }
        });
        let [left, top] = margins;
        for (x, left_edge, width) in across(left) {
            for (y, upper_edge, height) in down(top) {
                self.add(Shape::Layer(Layer {
                    alpha:  u8::MAX,
                    frame:  0,
                    paint:  Paint::Own(dim),
                    part:   own,
                    place:  [left_edge, upper_edge],
                    window: Some(Window { from: [x, y], size: [width, height] }),
                }));
            }
        }
        true
    }

    /// Draw the background over an area, which hides what has moved there.
    #[cfg(feature = "surface")]
    pub(crate) fn cover(&mut self, area: Area) { self.push(Shape::Glow(self.frame.glow, area)); }

    /// Draw a line of light with its order around the middle of an area, up to
    /// a `share` of 1000. Returns whether it is there.
    #[cfg(feature = "surface")]
    fn dial(&mut self, area: Area, parts: [Option<Part>; 2], share: u32, alpha: u8) -> bool {
        let [Some(part), Some(order)] = parts else { return false };
        let Some(picture) = self.album().and_then(|album| album.find(part)) else { return false };
        if !self.has(order) {
            return false;
        }
        let limit = share.min(1_000).wrapping_shr(2).saturating_cast();
        if limit > 0 {
            self.add(Shape::Dial(Dial { alpha, limit, order, part, place: around(area, &picture) }));
        }
        true
    }

    /// Draw a symbol on a disc in the middle of an area. Returns whether it is
    /// there.
    #[cfg(feature = "surface")]
    pub(crate) fn disc(&mut self, area: Area, disc: Disc, is_pressed: bool) -> bool {
        if let Some(part) = disc.part()
            && let Some(picture) = self.album().and_then(|album| album.find(part))
        {
            let place = around(area, &picture);
            return self.picture(Layer {
                alpha: u8::MAX,
                frame: 0,
                paint: Paint::Own(if is_pressed { HELD } else { u8::MAX }),
                part,
                place,
                window: None,
            });
        }
        false
    }

    /// Plain pages have no disc.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "the surface draws it")]
    pub(crate) const fn disc(&mut self, _area: Area, _disc: Disc, _is_pressed: bool) -> bool { false }

    /// Fill an area.
    pub(crate) fn fill(&mut self, area: Area, colour: Colour) {
        if area.width > 0 && area.height > 0 {
            self.add(Shape::Fill(area, colour));
        }
    }

    /// Get the font of a `kind` of text.
    #[cfg(feature = "surface")]
    pub(crate) fn font(&self, kind: Type) -> Font { Font::of(kind, self.album()) }

    /// Get the font of a `kind` of text.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::unused_self, reason = "the surface has fonts in the flash")]
    pub(crate) const fn font(&self, kind: Type) -> Font { Font::of(kind) }

    /// Draw a symbol with a ring of light around it up to a `share` of 1000, in
    /// the middle of an area. Returns whether it is there.
    #[cfg(feature = "surface")]
    pub(crate) fn gauge(&mut self, area: Area, disc: Disc, share: Option<u32>, is_pressed: bool) -> bool {
        let own = const { Part::named(Family::Key, "gauge") };
        let Some(part) = own else { return false };
        let Some(picture) = self.album().and_then(|album| album.find(part)) else { return false };
        let paint = Paint::Own(if is_pressed { HELD } else { u8::MAX });
        let place = around(area, &picture);
        self.picture(Layer { alpha: u8::MAX, frame: 0, paint, part, place, window: None });
        let parts = const { [Part::named(Family::Key, "gauge-light"), Part::named(Family::Key, "gauge-order")] };
        // All of it shines faintly if nobody knows the share.
        let (light, alpha) = share.map_or((1_000, FAINT), |known| (known, u8::MAX));
        self.dial(area, parts, light, alpha);
        self.disc(area, disc, is_pressed)
    }

    /// Plain pages have no ring.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "the surface draws it")]
    pub(crate) const fn gauge(&mut self, _: Area, _: Disc, _: Option<u32>, _: bool) -> bool { false }

    /// Get the background.
    #[cfg(feature = "surface")]
    pub(crate) const fn glow(&self) -> Glow { self.frame.glow }

    /// Get the groups of shapes, the lowest one first.
    #[cfg(feature = "surface")]
    #[inline]
    pub fn groups(&self) -> impl Iterator<Item = Group<'_>> {
        let (all, mut next) = (self.shapes(), 0_usize);
        iter::from_fn(move || {
            let rest = all.get(next..).filter(|rest| !rest.is_empty())?;
            let (first, lens, count) = if let Some(&Shape::Lens(own)) = rest.first() {
                (next.saturating_add(1), Some(own), usize::from(own.count))
            } else {
                let count = rest.iter().position(|shape| matches!(*shape, Shape::Lens(_))).unwrap_or(rest.len());
                (next, None, count)
            };
            next = first.saturating_add(count);
            Some(Group { first, lens, shapes: all.get(first..next).unwrap_or_default() })
        })
    }

    /// Whether a part is there.
    #[cfg(feature = "surface")]
    pub(crate) fn has(&self, part: Part) -> bool { self.album().is_some_and(|album| album.find(part).is_some()) }

    /// Whether a part has a name and is there.
    #[cfg(feature = "surface")]
    pub(crate) fn has_part(&self, part: Option<Part>) -> bool { part.is_some_and(|own| self.has(own)) }

    /// Draw a small symbol in the middle of an area. Returns whether it is
    /// there.
    #[cfg(feature = "surface")]
    pub(crate) fn icon(&mut self, area: Area, icon: Icon, colour: Colour) -> bool {
        self.stamp(area, icon.part(), colour)
    }

    /// Plain pages have only the symbols of the program.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "the surface draws it")]
    pub(crate) const fn icon(&mut self, _area: Area, _icon: Icon, _colour: Colour) -> bool { false }

    /// Whether there is no room for another shape, so that some can be missing.
    #[inline]
    #[must_use = "the number is only compared"]
    pub const fn is_full(&self) -> bool { self.count >= SHAPES }

    /// Whether something is touched.
    fn is_pressed(&self, action: Action) -> bool { self.frame.pressed == Some(action) }

    /// Draw a key without a text, and let it be touched.
    pub(crate) fn key(&mut self, area: Area, metal: Metal, action: Action) {
        self.zone(area, action);
        let is_pressed = self.is_pressed(action);
        self.metal(area, metal, is_pressed);
    }

    /// Draw the knob of a slider around a place.
    pub(crate) fn knob(&mut self, [x, y]: [u16; 2]) {
        let area = Area::new([x.saturating_sub(14), y.saturating_sub(14)], [28, 28]);
        #[cfg(feature = "surface")]
        if let Some(part) = const { Part::named(Family::Key, "knob") }
            && let Some(picture) = self.album().and_then(|album| album.find(part))
        {
            let place = around(area, &picture);
            self.picture(Layer { alpha: u8::MAX, frame: 0, paint: Paint::Own(u8::MAX), part, place, window: None });
            return;
        }
        self.panel(centred(area, [20, 20]), Colour::TEXT);
    }

    /// Get the language.
    pub(crate) const fn language(&self) -> Language { self.frame.language }

    /// Draw what `draw` adds through a `lens`, whose area and number of shapes
    /// come from it.
    #[cfg(feature = "surface")]
    pub(crate) fn lens<F>(&mut self, lens: Lens, draw: F)
    where
        F: FnOnce(&mut Self),
    {
        let place = self.count;
        self.push(Shape::Lens(lens));
        let first = self.count;
        draw(self);
        for shape in self.shapes.get_mut(first..self.count).unwrap_or_default() {
            if let &mut Shape::Surface(ref mut own) = shape {
                own.is_quick = lens.is_quick;
            }
        }
        let album = self.album();
        let own = self.shapes.get(first..self.count).unwrap_or_default();
        let area = own.iter().filter_map(|shape| shape.bounds(album)).reduce(Area::around);
        let count = own.len().saturating_cast();
        if let Some(found) = area.filter(|_| lens.alpha > 0)
            && let Some(shape) = self.shapes.get_mut(place)
        {
            *shape = Shape::Lens(Lens { area: found.into(), count, ..lens });
        } else {
            self.count = place;
        }
    }

    /// Draw a part of a metal look.
    pub(crate) fn metal(&mut self, area: Area, metal: Metal, is_pressed: bool) {
        #[cfg(feature = "surface")]
        if self.corners(area, metal.part(), if is_pressed { HELD } else { u8::MAX }) {
            return;
        }
        self.panel(area, if is_pressed { Colour::PRESSED } else { metal.colour() });
        if metal == Metal::Stop {
            let light = area.without(24).left(16);
            self.fill(centred(light, [16, 16]), Colour::STOP);
        }
    }

    /// Move all that comes from now on by this many points to the right and
    /// down.
    pub(crate) const fn move_by(&mut self, shift: [i16; 2]) { self.shift = shift; }

    /// Create an empty drawing.
    #[cfg_attr(feature = "surface", expect(clippy::large_stack_arrays, reason = "the board makes it in its place"))]
    #[inline]
    #[must_use = "the drawing is only made"]
    pub const fn new() -> Self {
        Self {
            clip:      Area::ALL,
            count:     0,
            frame:     Frame {
                #[cfg(feature = "surface")]
                album: None,
                #[cfg(feature = "surface")]
                glow: Glow { middle: 240, tint: Tint::Standby },
                language: Language::German,
                pressed: None,
                #[cfg(feature = "surface")]
                share: u8::MAX,
                #[cfg(feature = "surface")]
                way: [0; 2],
            },
            shapes:    [Shape::Fill(Area::ALL, Colour::BACK); SHAPES],
            shift:     [0; 2],
            touchable: 0,
            zones:     [(Area::ALL, Action::Back); ZONES],
        }
    }

    /// Whether an area does this.
    #[cfg(test)]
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

    /// Write a text of several lines. It gets smaller until it has room.
    /// Returns the line of the display below it.
    pub(crate) fn paragraph(&mut self, area: Area, style: Style, align: Flow, text: &str) -> u16 {
        let mut kind = style.kind;
        let (font, count) = loop {
            let font = self.font(kind);
            let count: u16 = font.lines(area.width, text).count().saturating_cast();
            let is_wide = font.lines(area.width, text).any(|line| font.width(line) > area.width);
            if count.saturating_mul(font.height()) <= area.height && !is_wide {
                break (font, count);
            }
            let Some(next) = kind.smaller() else { break (font, count) };
            kind = next;
        };
        let height = font.height();
        let free = area.height.saturating_sub(count.saturating_mul(height));
        // nonzero: a constant.
        let mut top = area.y.saturating_add(if align == Flow::Top { 0 } else { free.wrapping_div(2) });
        for line in font.lines(area.width, text) {
            self.text(Area { height, y: top, ..area }, Style { kind, ..style }, line);
            top = top.saturating_add(height);
        }
        top
    }

    /// Draw a picture that is not scaled. Returns whether it is there.
    #[cfg(feature = "surface")]
    pub(crate) fn picture(&mut self, own: Layer) -> bool {
        let is_there = self.album().is_some_and(|album| album.find(own.part).is_some());
        if is_there && own.alpha > 0 {
            self.add(Shape::Layer(own));
        }
        is_there
    }

    /// Add a part as it is.
    fn push(&mut self, shape: Shape) {
        if let Some(place) = self.shapes.get_mut(self.count) {
            *place = shape;
            self.count = self.count.saturating_add(1);
        }
    }

    /// Draw the ring of light around a large disc in the middle of an area up
    /// to this percent. Returns whether it is there.
    #[cfg(feature = "surface")]
    pub(crate) fn ring(&mut self, area: Area, percent: u8) -> bool {
        let parts = const { [Part::named(Family::Key, "ring"), Part::named(Family::Key, "ring-order")] };
        self.dial(area, parts, u32::from(percent).saturating_mul(10), u8::MAX)
    }

    /// Plain pages have no ring.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "the surface draws it")]
    pub(crate) const fn ring(&mut self, _area: Area, _percent: u8) -> bool { false }

    /// Fill an area with round ends of a few points.
    pub(crate) fn rod(&mut self, area: Area, colour: Colour) {
        self.fill(area.lines(1, area.height.saturating_sub(1)), colour);
        self.fill(area.narrowed(2).left(area.width.saturating_sub(4)).lines(0, 1), colour);
        self.fill(area.narrowed(2).lines(area.height.saturating_sub(1), area.height), colour);
    }

    /// Get the shapes, the lowest one first.
    #[inline]
    #[must_use = "the shapes are only read"]
    pub fn shapes(&self) -> &[Shape] { self.shapes.get(..self.count).unwrap_or_default() }

    /// Add a symbol in the middle of an area.
    pub(crate) fn sign(&mut self, area: Area, sign: Sign, colour: Colour) {
        #[cfg(feature = "surface")]
        if self.stamp(area, sign.part(), colour) {
            return;
        }
        let own = centred(area, [Face::Signs.height(); 2]);
        self.symbol([own.x, own.y], sign.glyph(), colour);
    }

    /// Let a `zone` be touched, and draw a small disc in the middle of an area.
    /// Returns the colour of its symbol, which is `usual` without a disc.
    #[cfg(feature = "surface")]
    pub(crate) fn small(&mut self, zone: Area, area: Area, action: Action, usual: Colour) -> Colour {
        let colour = self.touch(zone, action, usual);
        let is_pressed = colour != usual;
        let part = const { Part::named(Family::Key, "round-small") };
        let has_disc = self.corners(centred(area, [44; 2]), part, if is_pressed { HELD } else { u8::MAX });
        if has_disc && !is_pressed { Colour::AMBER } else { colour }
    }

    /// Plain pages have no disc.
    #[cfg(not(feature = "surface"))]
    pub(crate) fn small(&mut self, zone: Area, _area: Area, action: Action, usual: Colour) -> Colour {
        self.touch(zone, action, usual)
    }

    /// Draw a picture around a place.
    #[cfg(feature = "surface")]
    pub(crate) fn sprite(&mut self, part: Option<Part>, frame: u16, paint: Paint, alpha: u8, [x, y]: [i32; 2]) {
        let Some(own) = part else { return };
        let Some(picture) = self.album().and_then(|album| album.find(own)) else { return };
        let [width, height] = [picture.entry.width, picture.entry.height].map(i32::from);
        let [left, top] = [x.saturating_sub(width.wrapping_shr(1)), y.saturating_sub(height.wrapping_shr(1))];
        let shown = frame.checked_rem(picture.entry.count).unwrap_or_default();
        let place = [left, top].map(i32::saturating_cast);
        self.picture(Layer { alpha, frame: shown, paint, part: own, place, window: None });
    }

    /// Add a mask of the flash in the middle of an area. Returns whether it is
    /// there.
    #[cfg(feature = "surface")]
    pub(crate) fn stamp(&mut self, area: Area, part: Option<Part>, colour: Colour) -> bool {
        let Some(own) = part else { return false };
        let Some(picture) = self.album().and_then(|album| album.find(own)) else { return false };
        let place = around(area, &picture);
        self.picture(Layer {
            alpha: u8::MAX,
            frame: 0,
            paint: Paint::Ink(colour.parts()),
            part: own,
            place,
            window: None,
        })
    }

    /// Add steam.
    #[cfg(feature = "surface")]
    pub(crate) fn steam(&mut self, own: Steam) { self.add(Shape::Steam(own)); }

    /// Draw a picture at the fixed place of its entry. Returns whether it is
    /// there.
    #[cfg(feature = "surface")]
    pub(crate) fn still(&mut self, part: Option<Part>, frame: u16, paint: Paint, alpha: u8) -> bool {
        let Some(own) = part else { return false };
        let Some(picture) = self.album().and_then(|album| album.find(own)) else { return false };
        let place = [picture.entry.x, picture.entry.y];
        self.picture(Layer { alpha, frame, paint, part: own, place, window: None })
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

    /// Write a line in the middle of the height of an area. It gets smaller
    /// until it has room, and then ends with an ellipsis. Returns its width.
    pub(crate) fn text(&mut self, area: Area, style: Style, text: &str) -> u16 {
        let Style { align, colour, mut kind } = style;
        let mut font = self.font(kind);
        while font.width(text) > area.width
            && let Some(next) = kind.smaller()
        {
            kind = next;
            font = self.font(kind);
        }
        let (own, rest) = font.fit(area.width, text);
        let width = font.width(own).saturating_add(font.width(rest));
        let free = area.width.saturating_sub(width);
        let offset = match align {
            Align::Left => 0,
            // nonzero: a constant.
            Align::Middle => free.wrapping_div(2),
            Align::Right => free,
        };
        let mut x = area.x.saturating_add(offset);
        // nonzero: a constant.
        let y = area.y.saturating_add(area.height.saturating_sub(font.height()).wrapping_div(2));
        for (mark, advance) in own.chars().chain(rest.chars()).filter_map(|one| font.character(one)) {
            match mark {
                #[cfg(feature = "surface")]
                Mark::Flash(offset_of, size, [left, top]) => {
                    if size != [0; 2]
                        && let Some(part) = font.part()
                    {
                        let place = [x.saturating_add(left.into()), y.saturating_add(top.into())];
                        self.add(Shape::Letter(Letter {
                            alpha: u8::MAX,
                            font: part,
                            ink: colour.parts(),
                            offset: offset_of,
                            place: place.map(u16::saturating_cast),
                            size,
                        }));
                    }
                },
                Mark::Own(glyph) => self.symbol([x, y], Some(glyph), colour),
            }
            x = x.saturating_add(advance.into());
        }
        width
    }

    /// Let an area be touched, and get the colour of something in it: `usual`
    /// or that of a touch.
    pub(crate) fn touch(&mut self, area: Area, action: Action, usual: Colour) -> Colour {
        self.zone(area, action);
        if self.is_pressed(action) { Colour::PALE } else { usual }
    }

    /// Let only this part of the display be touched from now on.
    pub(crate) const fn within(&mut self, clip: Area) { self.clip = clip; }

    /// Let an area be touched.
    fn zone(&mut self, own: Area, action: Action) {
        let Some(moved) = own.shifted(self.shift) else { return };
        let top = moved.y.max(self.clip.y);
        let end = moved.y.saturating_add(moved.height).min(self.clip.y.saturating_add(self.clip.height));
        if end > top
            && let Some(place) = self.zones.get_mut(self.touchable)
        {
            *place = (Area { height: end.saturating_sub(top), y: top, ..moved }, action);
            self.touchable = self.touchable.saturating_add(1);
        }
    }
}

impl Default for Scene {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Get the place of a picture whose middle is that of an `area`.
#[cfg(feature = "surface")]
fn around(area: Area, picture: &Picture<'_>) -> [i16; 2] {
    let [x, y] = [(area.x, area.width, picture.entry.width), (area.y, area.height, picture.entry.height)].map(
        |(first, length, own)| {
            let free = i32::from(length).saturating_sub(own.into()).wrapping_shr(1);
            i32::from(first).saturating_add(free).saturating_cast()
        },
    );
    [x, y]
}

/// Get a shape while its page comes or moves, `way` points from its place and
/// with this opacity. `None` if it is beside the display.
#[cfg(feature = "surface")]
fn arriving(shape: Shape, way: [i16; 2], opacity: u8) -> Option<Shape> {
    if way == [0; 2] && opacity == u8::MAX {
        return Some(shape);
    }
    let [across, down] = way;
    let arrived = |[x, y]: [i16; 2]| {
        let left = x.saturating_add(across);
        (left > -480_i16 && left < 480_i16).then_some([left, y.saturating_add(down)])
    };
    let faded = |alpha: u8| u16::from(alpha).saturating_mul(opacity.into()).wrapping_shr(8).saturating_cast::<u8>();
    Some(match shape {
        Shape::Dial(own) => {
            let place = arrived(own.place)?;
            Shape::Dial(Dial { alpha: faded(own.alpha), place, ..own })
        },
        Shape::Fill(area, colour) => Shape::Fill(area.shifted(way)?, colour),
        Shape::Layer(own) => {
            let place = arrived(own.place)?;
            Shape::Layer(Layer { alpha: faded(own.alpha), place, ..own })
        },
        Shape::Letter(own) => {
            let [width, _] = own.size;
            let place =
                arrived(own.place).filter(|&[left, _]| left > width.saturating_cast::<i16>().saturating_neg())?;
            Shape::Letter(Letter { alpha: faded(own.alpha), place, ..own })
        },
        Shape::Mask([x, y], glyph, colour) => {
            let left = x.checked_add_signed(across).filter(|&left| left < WIDTH)?;
            Shape::Mask([left, y.checked_add_signed(down)?], glyph, colour)
        },
        Shape::Scaled(own) => {
            let [left, top] = own.place;
            let place = [left.saturating_add(across.saturating_mul(16)), top.saturating_add(down.saturating_mul(16))];
            Shape::Scaled(Scaled { alpha: faded(own.alpha), place, ..own })
        },
        Shape::Solid(own) => {
            let place = arrived(own.place)?;
            Shape::Solid(Solid { alpha: faded(own.alpha), place, ..own })
        },
        Shape::Steam(own) => {
            let place = arrived(own.place)?;
            Shape::Steam(Steam { alpha: faded(own.alpha), place, ..own })
        },
        // What is seen through the lens has moved.
        Shape::Glow(..) | Shape::Lens(_) => shape,
        // Water has a fixed place, and is not drawn far from it.
        Shape::Body(_) | Shape::Rings(_) | Shape::Surface(_) => {
            return (across.unsigned_abs().max(down.unsigned_abs()) <= FIXED).then_some(shape);
        },
    })
}

/// Get the area with this size in the middle of an `area`.
pub(crate) const fn centred(area: Area, [width, height]: [u16; 2]) -> Area {
    // nonzero: constants.
    let x = area.width.saturating_sub(width).wrapping_div(2);
    let y = area.height.saturating_sub(height).wrapping_div(2);
    Area { height, width, x: area.x.saturating_add(x), y: area.y.saturating_add(y) }
}

/// Get offset and length of the part `number` of `count` ones of a `length`.
const fn share(length: u16, number: u16, count: u16, gap: u16) -> (u16, u16) {
    let gaps = gap.saturating_mul(count.saturating_sub(1));
    let Some(own) = length.saturating_sub(gaps).checked_div(count) else { return (0, 0) };
    (number.saturating_mul(own.saturating_add(gap)), own)
}

#[cfg(test)]
mod tests {
    use super::{Align, Area, Colour, Flow, Frame, Scene, Shape, Style};
    use crate::{action::Action, draw::font::Type};
    use alloc::boxed::Box;
    use ecam_messages::setting::Language;
    #[cfg(feature = "surface")]
    use ecam_pictures::layer::{Glow, Tint};

    /// Page without parts of the flash.
    const FRAME: Frame = Frame {
        #[cfg(feature = "surface")]
        album: None,
        #[cfg(feature = "surface")]
        glow: Glow { middle: 240, tint: Tint::Hot },
        language: Language::German,
        pressed: None,
        #[cfg(feature = "surface")]
        share: u8::MAX,
        #[cfg(feature = "surface")]
        way: [0; 2],
    };

    #[test]
    fn a_text_gets_smaller_until_it_has_room() {
        let mut scene = Box::new(Scene::new());
        scene.begin(FRAME);
        let area = Area::new([0, 0], [150, 100]);
        for (text, lines) in [("kurz", 1_u16), ("drei Zeilen mit vielen Worten", 3), ("Donaudampfschifffahrt", 1)] {
            let below = scene.paragraph(area, Style::new(Type::Title), Flow::Top, text);
            assert!(below <= 100 && below >= lines.strict_mul(20), "{text}: {below}");
        }
    }

    #[test]
    fn a_moved_shape_is_cut_at_the_edges() {
        let mut scene = Box::new(Scene::new());
        scene.begin(FRAME);
        for (shift, expected) in [(0, Some((400, 60))), (50, Some((450, 30))), (-420, Some((0, 40))), (100, None)] {
            scene.begin(FRAME);
            scene.move_by([shift, 0]);
            scene.fill(Area::new([400, 0], [60, 10]), Colour::TEXT);
            let found = scene.shapes().iter().find_map(|shape| {
                if let Shape::Fill(area, Colour::TEXT) = *shape { Some((area.x, area.width)) } else { None }
            });
            assert_eq!(found, if cfg!(feature = "surface") { expected } else { Some((400, 60)) }, "{shift}");
        }
    }

    #[test]
    fn colours_keep_their_parts() {
        assert_eq!(Colour::new(0xFF, 0, 0).bits(), 0xF800, "red");
        assert_eq!(Colour::new(0, 0xFF, 0).bits(), 0x07E0, "green");
        assert_eq!(Colour::new(0, 0, 0xFF).bits(), 0x001F, "blue");
        for colour in [Colour::TEXT, Colour::GOLD, Colour::INK] {
            let [red, green, blue] = colour.parts();
            assert_eq!(Colour::new(red, green, blue), colour, "{colour:?}");
        }
    }

    #[test]
    fn a_full_drawing_leaves_the_rest_out() {
        let mut scene = Box::new(Scene::new());
        scene.begin(FRAME);
        for _ in 0..700_u16 {
            scene.fill(Area::ALL, Colour::BACK);
            scene.touch(Area::ALL, Action::Back, Colour::TILE);
        }
        scene.text(Area::ALL, Style::new(Type::Side).at(Align::Right), "Text");
        assert!(!scene.shapes().iter().any(|shape| matches!(*shape, Shape::Mask(..))), "no text");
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
