//! What a page is made of, from the lowest layer up. The pages make these
//! layers, and the painter of the board draws them.

use crate::part::Part;

/// Faint glow of the background, `base + (peak - base) * gx[x] * gy[y]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Glow {
    /// Middle in points from the left.
    pub middle: u16,
    /// Colour.
    pub tint:   Tint,
}

/// Colour of the glow.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tint {
    /// Care and menu.
    Care,
    /// Cold drinks.
    Cold,
    /// Favourites.
    Favourites,
    /// Hot drinks.
    Hot,
    /// Standby.
    Standby,
    /// Drinks to go.
    ToGo,
}

impl Tint {
    /// Colour at each edge, as red, green and blue.
    pub const BASE: [u8; 3] = [8, 11, 16];

    /// Get the colour in the middle.
    #[inline]
    #[must_use = "the colour is only read"]
    pub const fn peak(self) -> [u8; 3] {
        match self {
            Self::Care => [20, 23, 29],
            Self::Cold => [10, 40, 66],
            Self::Favourites => [32, 26, 16],
            Self::Hot => [34, 25, 18],
            Self::Standby => [13, 16, 21],
            Self::ToGo => [25, 27, 31],
        }
    }
}

/// Colour of a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paint {
    /// This colour where the mask of the part is, as red, green and blue.
    Ink([u8; 3]),
    /// Its own colours with this brightness, 255 for the full one.
    Own(u8),
}

/// Part of a picture that is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Window {
    /// First point from the left and from the top of the picture.
    pub from: [u16; 2],
    /// Width and height in points.
    pub size: [u16; 2],
}

/// Picture of a part. It is never scaled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layer {
    /// Opacity, 255 for all of it.
    pub alpha:  u8,
    /// Number of the picture in a loop.
    pub frame:  u16,
    /// Colour.
    pub paint:  Paint,
    /// Part.
    pub part:   Part,
    /// Distance of the window from the left and from the top of the display.
    pub place:  [i16; 2],
    /// Points that are drawn, `None` for all.
    pub window: Option<Window>,
}

/// Ellipse in 1/16 of a point: the edge of a level in a round vessel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ellipse {
    /// Half of the width and of the height.
    pub axes:   [u16; 2],
    /// Middle from the left and from the top of the display.
    pub middle: [i16; 2],
}

/// Side of a limit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// Above it.
    Above,
    /// Not above it.
    Below,
}

/// Part with a byte for each point that decides whether it is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Veil {
    /// Limit.
    pub limit: u8,
    /// Part with the bytes, which hold for the place in its entry.
    pub part:  Part,
    /// Side of the bytes whose points are drawn.
    pub side:  Side,
}

/// Line of light around a disc, drawn from its top clockwise up to a limit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dial {
    /// Opacity, 255 for all of it.
    pub alpha: u8,
    /// Limit from 0 for nothing up to 250 for all of it.
    pub limit: u8,
    /// Part of the same size with a byte for each point, which is drawn if the
    /// byte is not above the limit.
    pub order: Part,
    /// Part with the line.
    pub part:  Part,
    /// Distance from the left and from the top of the display.
    pub place: [i16; 2],
}

/// Content of a glass, drawn below the front half of the edge of its level.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Body {
    /// Opacity, 255 for all of it.
    pub alpha:   u8,
    /// Edge of the level.
    pub edge:    Ellipse,
    /// Edge from whose front on it is not drawn, `None` for all of it.
    pub end:     Option<Ellipse>,
    /// Height in points in which it begins.
    pub feather: u8,
    /// Part, which is drawn at the place in its entry.
    pub part:    Part,
    /// Points that are drawn, `None` for all.
    pub veil:    Option<Veil>,
}

/// Stored picture of a surface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stored {
    /// Edge of its level.
    pub edge: Ellipse,
    /// Part. Its edge holds for the place in its entry.
    pub part: Part,
}

/// Surface of a liquid: two pictures of neighbouring levels, scaled to the same
/// edge and mixed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Surface {
    /// Points above the back half of the edge in which it ends.
    pub above:    u8,
    /// Opacity, 255 for all of it.
    pub alpha:    u8,
    /// Points below the front half of the edge that belong to it.
    pub below:    u8,
    /// Edge of the level.
    pub edge:     Ellipse,
    /// Height in points in which it ends below.
    pub feather:  u8,
    /// Pictures of the lower and of the higher level.
    pub pictures: [Stored; 2],
    /// Rim of a cup, outside of which nothing is drawn.
    pub rim:      Option<Ellipse>,
    /// Share of the higher picture, 255 for all.
    pub share:    u8,
    /// Points that are drawn, `None` for all.
    pub veil:     Option<Veil>,
}

/// Rings on a liquid, a mask with 4 bits: 0 to 6 are black, 7 is clear and 8 to
/// 14 are white, the stronger the farther from 7. The picture is scaled to the
/// edge of the level.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rings {
    /// Opacity, 255 for all of it.
    pub alpha: u8,
    /// Edge of the level.
    pub edge:  Ellipse,
    /// Number of the picture in the loop.
    pub frame: u16,
    /// Part.
    pub part:  Part,
    /// Rim of a cup, outside of which nothing is drawn.
    pub rim:   Option<Ellipse>,
    /// Points that are drawn, `None` for all.
    pub veil:  Option<Veil>,
}

/// Picture with colours that is drawn smaller than it is stored.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scaled {
    /// Opacity, 255 for all of it.
    pub alpha: u8,
    /// Brightness, 255 for the full one.
    pub dim:   u8,
    /// Part.
    pub part:  Part,
    /// Distance from the left and from the top of the display in 1/16 of a
    /// point.
    pub place: [i16; 2],
    /// Size, [`Self::FULL`] for the stored one.
    pub size:  u16,
}

impl Scaled {
    /// Stored size.
    pub const FULL: u16 = 4_096;

    /// Get place and size on the display of a picture with this stored size.
    #[inline]
    #[must_use = "the frame is only computed"]
    pub fn frame(&self, stored: [u16; 2]) -> ([i16; 2], [u16; 2]) {
        let begin = self.place.map(|own| own.wrapping_shr(4));
        // One point more at each end is covered in part.
        let size = stored.map(|length| {
            let whole = u32::from(length).saturating_mul(self.size.into()).div_ceil(Self::FULL.into());
            whole.saturating_add(2).saturating_cast()
        });
        (begin, size)
    }

    /// Get the point of the picture at a `place` of the display in the
    /// direction `axis`, with its distance to the next one in 1/16.
    pub(crate) fn source(&self, axis: usize, place: i32) -> (i32, u32) {
        let from = i32::from(self.place.get(axis).copied().unwrap_or_default());
        let distance = place.saturating_mul(16).saturating_add(8).saturating_sub(from);
        let scaled = distance.saturating_mul(Self::FULL.into()).checked_div(self.size.into()).unwrap_or_default();
        let point = scaled.saturating_sub(8);
        (point.wrapping_shr(4), (point & 15).saturating_cast())
    }
}

/// Steam: two pictures of a loop, mixed and drawn with twice their size in
/// white.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Steam {
    /// Opacity, 255 for all of it.
    pub alpha:  u8,
    /// Numbers of both pictures.
    pub frames: [u16; 2],
    /// Part.
    pub part:   Part,
    /// Distance from the left and from the top of the display.
    pub place:  [i16; 2],
    /// Share of the second one, 255 for all.
    pub share:  u8,
}

/// Plane of a water level in a room that is seen by a parallel camera. A point
/// is below it if `16 * y + depth * byte` is not below the edge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Plane {
    /// Weight of the byte of the depth, in 1/16 of a point.
    pub depth: i16,
    /// Edge in 1/16 of a point. `y` counts from the top of the picture.
    pub edge:  i16,
}

/// Part of the machine with the depth of each point. It hides what is behind
/// it, and is hidden by what is before it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Solid {
    /// Opacity, 255 for all of it.
    pub alpha:  u8,
    /// Depth in the units of the format by which it may be behind and is still
    /// drawn, 255 for always.
    pub bias:   u8,
    /// Part with the colours.
    pub colour: Part,
    /// Part with the depth.
    pub depth:  Part,
    /// Brightness, 255 for the full one.
    pub dim:    u8,
    /// Way to the back in the units of the format.
    pub far:    i16,
    /// Distance from the left and from the top of the display.
    pub place:  [i16; 2],
    /// Water level below which it is drawn, `None` for all of it.
    pub wet:    Option<Plane>,
}

/// Character of a font in the flash.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Letter {
    /// Opacity, 255 for all of it.
    pub alpha:  u8,
    /// Font.
    pub font:   Part,
    /// Colour as red, green and blue.
    pub ink:    [u8; 3],
    /// Distance of its mask from the begin of the font. The mask has 4 bits for
    /// each point, and each line of the memory begins with a new byte.
    pub offset: u32,
    /// Distance from the left and from the top of the display.
    pub place:  [i16; 2],
    /// Width and height in points.
    pub size:   [u8; 2],
}
