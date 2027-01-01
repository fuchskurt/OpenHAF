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
            Self::Cold => [16, 22, 30],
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

/// Surface of a liquid: two pictures of neighbouring levels, scaled to the same
/// ellipse and mixed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Surface {
    /// Half of the width and of the height in 1/16 of a point.
    pub axes:   [u16; 2],
    /// Middle in 1/16 of a point from the left and from the top of the display.
    pub middle: [i16; 2],
    /// Pictures of the lower and of the higher level.
    pub parts:  [Part; 2],
    /// Share of the higher one, 255 for all.
    pub share:  u8,
}
