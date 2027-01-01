//! What a page is made of, from the lowest layer up. The pages make these
//! layers, and the painter of the board draws them.

use crate::{canvas::HEIGHT, part::Part};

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
    /// Whether the nearest line of a picture is fine enough, as it moves.
    pub is_quick: bool,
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

/// Group of shapes that is drawn beside the display and then scaled as one
/// picture, with one opacity for all of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lens {
    /// Opacity, 255 for all of it.
    pub alpha:    u8,
    /// Part of the display that the group needs without the lens.
    pub area:     Window,
    /// Number of the shapes that follow and belong to it.
    pub count:    u16,
    /// Background of the group, `None` for one that is clear between its
    /// shapes.
    pub glow:     Option<Glow>,
    /// Whether half a point is fine enough, as it moves.
    pub is_quick: bool,
    /// Place of the upper left point of the display in 1/16 of a point.
    pub place:    [i32; 2],
    /// Size, [`Scaled::FULL`] for the usual one.
    pub size:     u16,
    /// How much it fades to both sides of a film, 255 for all of it.
    pub soft:     u8,
}

impl Lens {
    /// Distances from the left between which a film begins and between which it
    /// ends.
    const SIDES: [[i32; 2]; 2] = [[200, 260], [480, 440]];
    /// Heights in 1/16 of a point in which something ends softly at the upper
    /// and at the lower edge of its film.
    const SOFT: [i32; 2] = [128, 96];
    /// Lines in which something can end softly.
    pub(crate) const SOFT_LINES: usize = 10;

    /// Get the most columns of the display with this `height` whose part of the
    /// group has room in a memory for a number of points.
    #[inline]
    #[must_use = "the number is only computed"]
    pub fn columns(&self, height: u16, room: u32) -> u16 {
        let full = u32::from(Scaled::FULL);
        let scaled = u32::from(height).saturating_mul(full).checked_div(self.size.into()).unwrap_or_default();
        let lines = scaled.saturating_add(4).min(self.area.size[1].into());
        let columns = room.checked_div(lines).unwrap_or_default().saturating_sub(4);
        let scaled_back = columns.saturating_mul(self.size.into()).checked_div(full);
        scaled_back.unwrap_or_default().max(1).saturating_cast()
    }

    /// Get how much of the line `y` of the display is drawn, 255 for all. What
    /// goes on above or below the display ends softly if its end is seen.
    pub(crate) fn ends(&self, y: i32) -> u8 {
        let [_, top] = self.place;
        let height = i32::from(HEIGHT).saturating_mul(16);
        let scaled = height.saturating_mul(self.size.into()).checked_div(Scaled::FULL.into()).unwrap_or_default();
        let bottom = top.saturating_add(scaled);
        let line = y.saturating_mul(16).saturating_add(8);
        let [above, below] = Self::SOFT;
        let all = [
            (top.clamp(0_i32, above), line.saturating_sub(top)),
            (height.saturating_sub(bottom).clamp(0_i32, below), bottom.saturating_sub(line)),
        ];
        let covers = all.map(|(length, way)| way.max(0_i32).saturating_mul(255).checked_div(length).unwrap_or(255_i32));
        covers.into_iter().fold(255_i32, Ord::min).saturating_cast()
    }

    /// Get place and size on the display.
    #[inline]
    #[must_use = "the frame is only computed"]
    pub fn frame(&self) -> ([i16; 2], [u16; 2]) {
        let mut all = self.place.into_iter().zip(self.area.from).zip(self.area.size).map(|((place, from), length)| {
            let to = |own: u16| {
                let way = i32::from(own).saturating_mul(self.size.into()).saturating_mul(16);
                place.saturating_add(way.checked_div(Scaled::FULL.into()).unwrap_or_default()).wrapping_shr(4)
            };
            let begin = to(from).saturating_sub(1);
            let end = to(from.saturating_add(length)).saturating_add(2);
            (begin.saturating_cast::<i16>(), end.saturating_sub(begin).saturating_cast::<u16>())
        });
        let [(x, width), (y, height)] = [(); 2].map(|()| all.next().unwrap_or_default());
        let [[side, _], _] = Self::SIDES;
        let hidden = if self.soft > 0 { side.saturating_cast::<i16>().saturating_sub(x).max(0) } else { 0 };
        ([x.saturating_add(hidden), y], [width.saturating_sub(hidden.unsigned_abs()), height])
    }

    /// Get how much of the column `x` of the display is drawn, 255 for all.
    pub(crate) fn side(&self, x: i32) -> u8 {
        let parts = Self::SIDES.map(|[from, to]| {
            let way = x.saturating_sub(from).saturating_mul(to.saturating_sub(from).signum());
            way.saturating_mul(255).checked_div(to.saturating_sub(from).saturating_abs()).unwrap_or(255_i32)
        });
        let cover = parts.into_iter().fold(255_i32, Ord::min).max(0_i32);
        let hidden = 255_i32.saturating_sub(cover).saturating_mul(self.soft.into());
        // nonzero: a constant.
        255_i32.saturating_sub(hidden.wrapping_div(255)).saturating_cast()
    }

    /// Get the point of the group at a `place` of the display in 1/16 of a
    /// point in the direction `axis`, with its distance to the next one in
    /// 1/16.
    pub(crate) fn source(&self, axis: usize, place: i32) -> (i32, u32) {
        let from = self.place.get(axis).copied().unwrap_or_default();
        let distance = place.saturating_sub(from);
        let scaled = distance.saturating_mul(Scaled::FULL.into()).checked_div(self.size.into()).unwrap_or_default();
        let point = scaled.saturating_sub(8);
        (point.wrapping_shr(4), (point & 15).saturating_cast())
    }

    /// Get the place on the display of a point of the group in the direction
    /// `axis`.
    pub(crate) fn target(&self, axis: usize, place: i32) -> i32 {
        let from = self.place.get(axis).copied().unwrap_or_default();
        let way = place.saturating_mul(16).saturating_add(8).saturating_mul(self.size.into());
        from.saturating_add(way.checked_div(Scaled::FULL.into()).unwrap_or_default()).wrapping_shr(4)
    }

    /// Get the part of the group that a `window` of the display needs, `None`
    /// for nothing.
    #[inline]
    #[must_use = "the window is only computed"]
    pub fn window(&self, window: Window) -> Option<Window> {
        let clip = |axis: usize| {
            let (begin, length) = (*window.from.get(axis)?, *window.size.get(axis)?);
            let (from, size) = (*self.area.from.get(axis)?, *self.area.size.get(axis)?);
            let end_of = i32::from(begin).saturating_add(length.into()).saturating_mul(16);
            let (first, _) = self.source(axis, i32::from(begin).saturating_mul(16));
            let (last, _) = self.source(axis, end_of);
            let start = first.max(from.into());
            let end = last.saturating_add(2).min(i32::from(from).saturating_add(size.into()));
            (end > start).then(|| (start.saturating_cast::<u16>(), end.saturating_sub(start).saturating_cast::<u16>()))
        };
        let ((x, width), (y, height)) = (clip(0)?, clip(1)?);
        Some(Window { from: [x, y], size: [width, height] })
    }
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

#[cfg(test)]
mod tests {
    use super::{Lens, Window};

    /// Get a lens for a film.
    const fn lens(place: [i32; 2], size: u16) -> Lens {
        Lens {
            alpha: 255,
            area: Window { from: [200, 0], size: [280, 320] },
            count: 1,
            glow: None,
            is_quick: false,
            place,
            size,
            soft: 255,
        }
    }

    #[test]
    fn a_strip_has_room_for_its_group() {
        for size in (1_500..9_000).step_by(100) {
            for height in [8, 100, 320] {
                let own = lens([0_i32, 0_i32], size);
                let columns = own.columns(height, 8_192);
                assert!(columns > 4, "{height} points high with {size}");
                for x in (0..480_u16.saturating_sub(columns)).step_by(7) {
                    let Some(part) = own.window(Window { from: [x, 0], size: [columns, height] }) else { continue };
                    let [width, lines] = part.size.map(u32::from);
                    let all = width.strict_mul(lines);
                    assert!(all <= 8_192, "{all} points for {columns} columns of {height} with {size}");
                }
            }
        }
    }

    #[test]
    fn a_lens_without_a_change_keeps_each_place() {
        let own = lens([0_i32, 0_i32], 4_096);
        assert_eq!(own.frame(), ([200, -1], [282, 323]), "a point more at each side");
        let window = Window { from: [180, 10], size: [48, 20] };
        assert_eq!(own.window(window), Some(Window { from: [200, 9], size: [29, 22] }), "its part with its edges");
        assert_eq!(own.window(Window { from: [100, 0], size: [48, 320] }), None, "nothing");
        assert_eq!(
            [200_i32, 260_i32, 400_i32, 440_i32, 480_i32].map(|x| own.side(x)),
            [0, 255, 255, 255, 0],
            "its sides"
        );
        assert_eq!([0_i32, 319_i32].map(|y| own.ends(y)), [255; 2], "no end is seen");
        assert_eq!(
            [9_i32, 10_i32, 30_i32, 240_i32, 243_i32, 244_i32].map(|y| lens([0_i32, 160_i32], 3_000).ends(y)),
            [0, 15, 255, 164, 37, 0],
            "both ends are soft"
        );
    }
}
