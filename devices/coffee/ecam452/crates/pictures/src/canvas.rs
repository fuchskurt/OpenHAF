//! Drawing of the layers into a strip of the display with points of ARGB8888.
//!
//! The DMA2D of a board can take over [`Strip::layer`] and [`Strip::letter`],
//! everything else is made by the processor. Nothing is inlined into another
//! crate, so that it has the optimisation of this one.

use crate::{
    album::{Album, Picture},
    index::Format,
    layer::{
        Body,
        Dial,
        Ellipse,
        Glow,
        Layer,
        Lens,
        Letter,
        Paint,
        Rings,
        Scaled,
        Side,
        Solid,
        Steam,
        Stored,
        Surface,
        Tint,
        Veil,
        Window,
    },
};
use core::ops::Range;

/// Width of the display in points.
pub const WIDTH: u16 = 480;
/// Height of the display in points.
pub const HEIGHT: u16 = 320;

/// Points at each edge of the display without a glow.
const DARK: u16 = 24;
/// Points in which the glow begins.
const DAWN: u32 = 104;
/// Middle of the glow from the top.
const LEVEL: u16 = 150;
/// Width and height of the glow in points.
const REACH: [u32; 2] = [150, 135];
/// Steps of the next table for the reach of the glow.
const STEPS: u32 = 8;
/// `255 * exp(-(n / 8)^2)`.
const BELL: [u8; 28] =
    [255, 251, 240, 222, 199, 173, 145, 119, 94, 72, 53, 38, 27, 18, 12, 8, 5, 3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0];

/// Colour of steam as red, green and blue.
const STEAM: [u8; 3] = [232, 236, 242];
/// Byte of an empty depth.
const EMPTY: u8 = 0xFF;
/// Distance of the points with a depth from the right edge at which they begin
/// to fade.
const FADE: i32 = 40;
/// Largest byte.
const FULL: i32 = 255;
/// Steps of a byte of a veil in which a point appears.
const SOFT: u8 = 3;

/// Two bytes of a point, each with a free one above it.
const PAIR: u32 = 0x00FF_00FF;

/// Order in which the 8 x 8 points of a pattern get the next brighter colour.
const BAYER: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// Point as blue, green, red and alpha.
pub type Dot = [u8; 4];

/// Colours, already multiplied with their alpha.
type Table = [Dot; 256];

/// Channels of RGB565 in 1/256 of a step. An exact step has no rest, so that no
/// pattern changes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shades {
    /// For red and blue with 5 bits.
    five: [u16; 256],
    /// For green with 6 bits.
    six:  [u16; 256],
}

impl Shades {
    /// Calculate them.
    #[inline]
    #[must_use = "the shades are only made"]
    pub fn new() -> Self {
        let mut own = Self { five: [0; 256], six: [0; 256] };
        for (bits, table) in [(5_u32, &mut own.five), (6, &mut own.six)] {
            let most = 1_u32.wrapping_shl(bits).saturating_sub(1);
            for (into, value) in table.iter_mut().zip(0_u32..) {
                let cut = value.wrapping_shr(8_u32.saturating_sub(bits));
                let whole = cut.wrapping_shl(8_u32.saturating_sub(bits))
                    | cut.wrapping_shr(bits.saturating_mul(2).saturating_sub(8));
                let share = value.saturating_mul(most).saturating_mul(257).saturating_add(128).wrapping_shr(8);
                *into = if whole == value { cut.wrapping_shl(8) } else { share }.saturating_cast();
            }
        }
        own
    }
}

impl Default for Shades {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Column of the strip and of a picture.
struct Column<'strip> {
    /// Depth of the points.
    depth: &'strip mut [u8],
    /// Points.
    dots:  &'strip mut [Dot],
    /// Column of the picture from the left.
    from:  i32,
    /// First line of the picture.
    line:  i32,
    /// Distance from the left of the display.
    x:     i32,
    /// Distance of the first point from the top of the display.
    y:     i32,
}

/// Part of the display that is being drawn. Its points are in the order of the
/// scan: a line of the memory is a column of the display from the top down, and
/// the rightmost one comes first.
#[derive(Debug)]
pub struct Strip<'memory> {
    /// Part of the display.
    area:  Window,
    /// Depth of each point.
    depth: &'memory mut [u8],
    /// Points.
    dots:  &'memory mut [Dot],
}

impl<'memory> Strip<'memory> {
    /// Draw the content of a glass.
    #[inline(never)]
    pub fn body(&mut self, own: &Body, album: &Album<'_>) -> Option<()> {
        let picture = album.find(own.part)?;
        let (table, points) = table(&picture, own.alpha, u8::MAX)?;
        let veil = Mesh::new(own.veil, album);
        let soft = i32::from(own.feather.max(1)).saturating_mul(16);
        self.columns(home(&picture), whole(&picture), |column| {
            let source = line(points, &picture, column.from, column.line).unwrap_or_default();
            let Some(arc) = own.edge.arc(column.x) else { return };
            let hidden = veil.column(column.x);
            let front = own.edge.down().saturating_add(arc);
            // Far enough below the edge nothing fades.
            let last = if hidden.0.is_none() { whole_row(front.saturating_add(soft)) } else { i32::MAX };
            let [begin, plain] = [whole_row(front.saturating_add(1)), last]
                .map(|row| row.saturating_sub(column.y).clamp(0_i32, HEIGHT.into()).saturating_cast::<usize>());
            let (above, below) = column.dots.split_at_mut(plain.min(column.dots.len()));
            for (dot, &byte) in below.iter_mut().zip(source.get(plain..).unwrap_or_default()) {
                over(dot, look(&table, byte));
            }
            for ((dot, &byte), y) in above.iter_mut().zip(source).zip(column.y..).skip(begin) {
                // 16 parts of a point.
                let depth = y.saturating_mul(16).saturating_add(16).saturating_sub(front);
                let cover = if depth < soft { depth.saturating_mul(FULL).checked_div(soft) } else { None };
                let fading = scale(cover.unwrap_or(FULL).saturating_cast(), hidden.cover(y));
                over(dot, faded(look(&table, byte), fading));
            }
        });
        Some(())
    }

    /// Empty the strip for the group of a lens, or draw its background.
    #[inline(never)]
    pub fn clear(&mut self, own: &Lens) {
        if let Some(glow) = own.glow {
            // It is the one of the place at which the group is seen.
            self.shine(glow, self.area, |axis, place| own.target(axis, place));
        } else {
            self.dots.fill([0; 4]);
        }
    }

    /// Call `draw` for each column of a part of a picture that is in the strip.
    fn columns<F>(&mut self, place: [i16; 2], part: Window, mut draw: F)
    where
        F: FnMut(Column<'_>),
    {
        let [left, top] = place.map(i32::from);
        let [from, start] = part.from.map(i32::from);
        let [width, height] = part.size.map(i32::from);
        let [x0, y0] = self.area.from.map(i32::from);
        let [columns, lines] = self.area.size.map(i32::from);
        let first = y0.max(top);
        let last = y0.saturating_add(lines).min(top.saturating_add(height));
        let count = last.saturating_sub(first);
        if count <= 0_i32 {
            return;
        }
        let begin = first.saturating_sub(y0).saturating_cast::<usize>();
        let range = begin..begin.saturating_add(count.saturating_cast());
        let size = usize::from(self.area.size[1]).max(1);
        // nonzero: a maximum of 1.
        let all_dots = self.dots.chunks_exact_mut(size);
        // nonzero: a maximum of 1.
        let all = all_dots.zip(self.depth.chunks_exact_mut(size));
        for ((dots, depth), x) in all.zip((x0..x0.saturating_add(columns)).rev()) {
            let own = x.saturating_sub(left);
            if own < 0_i32 || own >= width {
                continue;
            }
            let (Some(part_dots), Some(part_depth)) = (dots.get_mut(range.clone()), depth.get_mut(range.clone()))
            else {
                continue;
            };
            draw(Column {
                depth: part_depth,
                dots: part_dots,
                from: own.saturating_add(from),
                line: first.saturating_sub(top).saturating_add(start),
                x,
                y: first,
            });
        }
    }

    /// Draw a line of light around a disc up to its limit.
    #[inline(never)]
    pub fn dial(&mut self, own: &Dial, album: &Album<'_>) -> Option<()> {
        let (picture, order) = (album.find(own.part)?, album.find(own.order)?);
        let (table, points) = table(&picture, own.alpha, u8::MAX)?;
        self.columns(own.place, whole(&picture), |column| {
            let source = line(points, &picture, column.from, column.line).unwrap_or_default();
            let places = line(order.bytes, &order, column.from, column.line).unwrap_or_default();
            for ((dot, &byte), &place) in column.dots.iter_mut().zip(source).zip(places) {
                over(dot, faded(look(&table, byte), before(own.limit, place)));
            }
        });
        Some(())
    }

    /// Fill an area of the display with a colour of red, green and blue.
    #[inline(never)]
    pub fn fill(&mut self, area: Window, [red, green, blue]: [u8; 3]) {
        let part = Window { from: [0; 2], size: area.size };
        self.columns(area.from.map(u16::saturating_cast), part, |column| {
            column.dots.fill([blue, green, red, u8::MAX]);
        });
    }

    /// Draw the background of an `area`, and forget all depths.
    #[inline(never)]
    pub fn glow(&mut self, own: Glow, area: Window) {
        self.depth.fill(EMPTY);
        self.shine(own, area, |_, place| place);
    }

    /// Draw a picture that is not scaled.
    #[inline(never)]
    pub fn layer(&mut self, own: &Layer, album: &Album<'_>) -> Option<()> {
        let picture = album.find(own.part)?;
        let window = own.window.unwrap_or_else(|| whole(&picture));
        let (format, frame) = (picture.entry.format, i32::from(own.frame));
        let (table, points) = match own.paint {
            Paint::Ink(ink) => (inked(ink, own.alpha, format), picture.bytes),
            Paint::Own(dim) => table(&picture, own.alpha, dim)?,
        };
        let points_of = nth(points, &picture, frame)?;
        self.columns(own.place, window, |column| {
            if format == Format::Mask {
                let source = nibbles(points_of, picture.entry.height, picture.entry.width, column.from, column.line);
                for (dot, byte) in column.dots.iter_mut().zip(source) {
                    over(dot, look(&table, byte));
                }
            } else {
                let source = line(points_of, &picture, column.from, column.line).unwrap_or_default();
                for (dot, &byte) in column.dots.iter_mut().zip(source) {
                    over(dot, look(&table, byte));
                }
            }
        });
        Some(())
    }

    /// Draw a group of shapes, which is in a strip of its own, through a lens.
    #[inline]
    pub fn lens(&mut self, own: &Lens, group: &Strip<'_>) {
        if own.is_quick {
            self.lens_quick(own, group);
        } else {
            self.lens_fine(own, group);
        }
    }

    /// Draw a group through a lens. Each point is the mean of four ones of the
    /// group.
    #[inline(never)]
    fn lens_fine(&mut self, own: &Lens, group: &Strip<'_>) {
        let (place, size) = own.frame();
        let first = self.area.from[1];
        let mut rows = [(0_u16, 0_u8, 0_u8); HEIGHT.saturating_cast()];
        for (into, y) in rows.iter_mut().zip(i32::from(first)..) {
            let (line, share) = group.row(own, y.saturating_mul(16).saturating_add(8));
            *into = (line, share.saturating_cast(), own.ends(y));
        }
        // Mixtures of two columns, with empty rows around them.
        let mut mixed = [[0_u32; 2]; HEIGHT.strict_add(3).saturating_cast()];
        self.columns(place, Window { from: [0; 2], size }, |column| {
            let cover = scale(own.alpha, own.side(column.x));
            let (sides, share) = group.sides(own, column.x);
            let Some(into) = mixed.get_mut(1..=group.area.size[1].into()).filter(|_| cover > 0) else { return };
            stir(into, sides, share);
            let skipped = column.y.saturating_sub(first.into()).saturating_cast::<usize>();
            for (dot, &(row, down, part_of)) in column.dots.iter_mut().zip(rows.get(skipped..).unwrap_or_default()) {
                let Some(&[upper, lower]) = mixed.get(usize::from(row)..).and_then(<[_]>::first_chunk) else { break };
                let (rest, part) = (16_u32.wrapping_sub(down.into()), u32::from(down));
                let sum = |one: u32, other: u32| one.wrapping_mul(rest).wrapping_add(other.wrapping_mul(part));
                let low = sum(upper[0], lower[0]).wrapping_shr(8) & PAIR;
                let high = sum(upper[1], lower[1]).wrapping_shr(8) & PAIR;
                let all = if part_of == u8::MAX { cover } else { scale(cover, part_of) };
                lay(dot, u32::from_le_bytes(joined([low, high])), all);
            }
        });
    }

    /// Draw a group as [`Self::lens_fine`] does, in steps of half a point, as
    /// nobody sees more while it moves.
    #[inline(never)]
    fn lens_quick(&mut self, own: &Lens, group: &Strip<'_>) {
        let ([left, top], size) = own.frame();
        let first = i32::from(self.area.from[1]).max(top.into());
        // Both rows of the group for each one of the display. The one above the
        // group has the largest number.
        let mut rows = [[0_u16; 2]; HEIGHT.saturating_cast()];
        let mut ends = [0_u8; HEIGHT.saturating_cast()];
        for ((into, end), y) in rows.iter_mut().zip(&mut ends).zip(first..) {
            let (line, share) = group.row(own, y.saturating_mul(16).saturating_add(8));
            *end = own.ends(y);
            *into = [12, 4].map(|limit| line.saturating_add((share > limit).into()).wrapping_sub(1));
        }
        let mut mixed = [[0_u8; 4]; HEIGHT.saturating_cast()];
        self.columns([left, top], Window { from: [0; 2], size }, |column| {
            let cover = scale(own.alpha, own.side(column.x));
            if cover == 0 {
                return;
            }
            let ([near, far], share) = group.sides(own, column.x);
            let dots = if share <= 4 {
                near
            } else if share > 12 {
                far
            } else {
                let lines = near.len().max(far.len());
                let Some(into) = mixed.get_mut(..lines) else { return };
                halve(into, [near, far]);
                into
            };
            let (above, below) = column.dots.split_at_mut(column.dots.len().min(Lens::SOFT_LINES));
            let (between, last) = below.split_at_mut(below.len().saturating_sub(Lens::SOFT_LINES));
            let (soft, plain) = rows.split_at(Lens::SOFT_LINES);
            let begin = above.len().saturating_add(between.len());
            let lower = last.iter_mut().zip(rows.iter().zip(&ends).skip(begin));
            for (dot, (&row, &end)) in above.iter_mut().zip(soft.iter().zip(&ends)).chain(lower) {
                lay(dot, mean(dots, row), scale(cover, end));
            }
            if cover == u8::MAX {
                seen(between, plain, dots);
            } else {
                hinted(between, plain, dots, cover);
            }
        });
    }

    /// Draw a character.
    #[inline]
    pub fn letter(&mut self, own: &Letter, album: &Album<'_>) -> Option<()> {
        let font = album.find(own.font)?;
        self.mask(own.place, own.size, font.bytes.get(own.offset.saturating_cast()..)?, own.ink, own.alpha);
        Some(())
    }

    /// Get the lines of the strip that are at most `height` ones from `top` on.
    fn lines(&self, top: i16, height: u16) -> Range<i32> {
        let [begin, start] = [self.area.from[1].into(), i32::from(top)];
        let end = start.saturating_add(height.into()).min(begin.saturating_add(self.area.size[1].into()));
        let first = start.max(begin);
        first..end.max(first)
    }

    /// Draw a mask with 4 bits of coverage for each point in one colour.
    #[inline(never)]
    pub fn mask(&mut self, place: [i16; 2], size: [u8; 2], points: &[u8], ink: [u8; 3], alpha: u8) {
        let table = inked(ink, alpha, Format::Mask);
        let [width, height] = size.map(u16::from);
        self.columns(place, Window { from: [0; 2], size: [width, height] }, |column| {
            for (dot, byte) in column.dots.iter_mut().zip(nibbles(points, height, width, column.from, column.line)) {
                over(dot, look(&table, byte));
            }
        });
    }

    /// Create the strip of an `area`, whose points have to fit into `dots` and
    /// `depth`.
    #[inline]
    #[must_use = "the strip is only made"]
    pub const fn new(area: Window, dots: &'memory mut [Dot], depth: &'memory mut [u8]) -> Self {
        Self { area, depth, dots }
    }

    /// Get the points as RGB565 with the pattern that hides the steps between
    /// two colours. An exact colour of RGB565 stays as it is.
    #[inline]
    pub fn points(&self) -> impl Iterator<Item = u16> {
        let shades = Shades::new();
        let height = usize::from(self.area.size[1]);
        (0..usize::from(self.area.size[0])).flat_map(move |line| {
            let mut column = [0; HEIGHT.saturating_cast()];
            self.show(line, &shades, &mut column);
            column.into_iter().take(height)
        })
    }

    /// Draw rings on a liquid.
    #[inline(never)]
    pub fn rings(&mut self, own: &Rings, album: &Album<'_>) -> Option<()> {
        let picture = album.find(own.part)?;
        let points = nth(picture.bytes, &picture, own.frame.into())?;
        let veil = Mesh::new(own.veil, album);
        let [width, height] = [picture.entry.width, picture.entry.height].map(i32::from);
        let [across, down] = own.edge.axes.map(i32::from);
        let (place, size) = own.edge.frame(0, 0);
        // Each row of the display has its row of the picture.
        let first = self.area.from[1];
        let mut rows = [None; HEIGHT.saturating_cast()];
        for (into, y) in rows.iter_mut().zip(i32::from(first)..) {
            let below = y.saturating_mul(16).saturating_add(8).saturating_sub(own.edge.down());
            if (down.saturating_neg()..down).contains(&below) {
                let row = below.saturating_add(down).saturating_mul(height).checked_div(down.saturating_mul(2));
                *into = row.map(i32::saturating_cast::<usize>);
            }
        }
        self.columns(place, Window { from: [0; 2], size }, |column| {
            let inside = column.x.saturating_mul(16).saturating_add(8).saturating_sub(own.edge.across());
            let Some(from) = inside.saturating_add(across).saturating_mul(width).checked_div(across.saturating_mul(2))
            else {
                return;
            };
            let bytes = pairs_of(points, picture.entry.height, picture.entry.width, from);
            let (hidden, inner) = (veil.column(column.x), Inner::new(own.rim, column.x));
            let used = rows.iter().skip(column.y.saturating_sub(first.into()).saturating_cast());
            for ((dot, y), &found) in column.dots.iter_mut().zip(column.y..).zip(used) {
                let Some(row) = found else { continue };
                let Some(&pair) = bytes.get(row.wrapping_shr(1)) else { continue };
                let byte = if row & 1 == 0 { pair & 0x0F } else { pair.wrapping_shr(4) };
                if byte == 7 {
                    continue;
                }
                let strength = byte.abs_diff(7).saturating_mul(36);
                let cover = scale(own.alpha, scale(inner.cover(y), hidden.cover(y)));
                let light = if byte > 7 { u8::MAX } else { 0 };
                over(dot, faded([light, light, light, u8::MAX], scale(strength, cover)));
            }
        });
        Some(())
    }

    /// Get the row of a group for a distance from the top of the display in
    /// 1/16 of a point, counted from the one above the group, with its distance
    /// to the next one in 1/16.
    fn row(&self, own: &Lens, y: i32) -> (u16, u32) {
        let (row, share) = own.source(1, y);
        let number = row.saturating_sub(self.area.from[1].into()).saturating_add(1);
        let most = self.area.size[1].saturating_add(1);
        if number < 0_i32 { (0, 0) } else { (number.saturating_cast::<u16>().min(most), share) }
    }

    /// Draw a picture that is smaller than the stored one. Each point is the
    /// mean of four stored ones.
    #[inline(never)]
    pub fn scaled(&mut self, own: &Scaled, album: &Album<'_>) -> Option<()> {
        let picture = album.find(own.part)?;
        let (table, points) = table(&picture, own.alpha, own.dim)?;
        // Most points of a drink are clear.
        let has_clear = look(&table, 0) == [0; 4];
        let (place, size) = own.frame([picture.entry.width, picture.entry.height]);
        let first = self.area.from[1];
        // Row of the picture for each one of the display, counted from the one
        // above the picture.
        let mut rows = [(0_u16, 0_u16); HEIGHT.saturating_cast()];
        for (into, y) in rows.iter_mut().zip(i32::from(first)..) {
            let (row, share) = own.source(1, y);
            *into = (row.saturating_add(1).saturating_cast(), share.saturating_cast());
        }
        // Mixtures of two columns, with an empty row above and below them.
        let mut mixed = [[0_u32; 2]; HEIGHT.strict_add(2).saturating_cast()];
        self.columns(place, Window { from: [0; 2], size }, |column| {
            let (left, share) = own.source(0, column.x);
            let [near, far] = [left, left.saturating_add(1)].map(|x| line(points, &picture, x, 0).unwrap_or_default());
            let all = near.len().max(far.len());
            let (begin, end) = if has_clear {
                let (one, other) = (filled(near), filled(far));
                (one.0.min(other.0), one.1.max(other.1).min(all))
            } else {
                (0, all)
            };
            let Some(into) = mixed.get_mut(begin..end.saturating_add(2)).filter(|_| begin < end) else { return };
            blend(into, [near, far].map(|bytes| bytes.get(begin..end).unwrap_or_default()), share, &table);
            let skipped = column.y.saturating_sub(first.into()).saturating_cast::<usize>();
            let below = rows.get(skipped..).unwrap_or_default();
            let clear = below.partition_point(|&(row, _)| usize::from(row) < begin);
            let dots = column.dots.iter_mut().skip(clear);
            for (dot, &(row, down)) in dots.zip(below.get(clear..).unwrap_or_default()) {
                let Some(&[upper, lower]) =
                    into.get(usize::from(row).wrapping_sub(begin)..).and_then(<[_]>::first_chunk)
                else {
                    break;
                };
                let (rest, part) = (16_u32.wrapping_sub(down.into()), u32::from(down));
                let sum = |one: u32, other: u32| one.wrapping_mul(rest).wrapping_add(other.wrapping_mul(part));
                let low = sum(upper[0], lower[0]).wrapping_shr(8) & PAIR;
                over(dot, (low | sum(upper[1], lower[1]) & !PAIR).to_le_bytes());
            }
        });
        Some(())
    }

    /// Draw the glow of an `area`. The display has its points at other places,
    /// which `place` gets for a direction.
    fn shine<F>(&mut self, own: Glow, area: Window, place: F)
    where
        F: Fn(usize, i32) -> i32,
    {
        let table = colours(own.tint);
        let first = i32::from(area.from[1]);
        // Two lines have hardly another colour.
        let mut rows = [0; HEIGHT.wrapping_div(2).strict_add(1).saturating_cast()];
        for (into, y) in rows.iter_mut().zip((first.saturating_sub(first & 1)..).step_by(2)) {
            *into = weight(place(1, y), LEVEL, HEIGHT, REACH[1]);
        }
        let part = Window { from: [0; 2], size: area.size };
        self.columns(area.from.map(u16::saturating_cast), part, |column| {
            let most = weight(place(0, column.x), own.middle, WIDTH, REACH[0]);
            let begin = column.y.saturating_sub(first).saturating_add(first & 1).saturating_cast::<usize>();
            let (above, below) = column.dots.split_at_mut(begin & 1);
            let mut used = rows.iter().skip(begin.wrapping_shr(1));
            for (dot, &row) in above.iter_mut().zip(used.by_ref()) {
                *dot = look(&table, scale(most, row));
            }
            let (two_by_two, last) = below.as_chunks_mut::<2>();
            for (two, &row) in two_by_two.iter_mut().zip(used.by_ref()) {
                *two = [look(&table, scale(most, row)); 2];
            }
            for (dot, &row) in last.iter_mut().zip(used) {
                *dot = look(&table, scale(most, row));
            }
        });
    }

    /// Put the points of a line of the memory, which is a column of the
    /// display, `into` a picture of RGB565, as [`Self::points`] does.
    #[inline(never)]
    pub fn show(&self, line: usize, shades: &Shades, into: &mut [u16]) {
        let ([left, top], [width, height]) = (self.area.from, self.area.size);
        let x = usize::from(left).saturating_add(width.into()).saturating_sub(line.saturating_add(1));
        let own = self.dots.chunks_exact(usize::from(height).max(1)).nth(line).unwrap_or_default();
        let mut pattern =
            BAYER.each_ref().map(|row| row.get(x & 7).copied().map_or(0, u16::from).wrapping_mul(4).wrapping_add(2));
        pattern.rotate_left(usize::from(top) & 7);
        for (points, dots) in into.chunks_mut(8).zip(own.chunks(8)) {
            for ((point, &[blue, green, red, _]), &more) in points.iter_mut().zip(dots).zip(&pattern) {
                let share = |table: &[u16; 256], colour: u8| {
                    table.get(usize::from(colour)).copied().unwrap_or_default().wrapping_add(more)
                };
                *point = (share(&shades.five, red) & 0x1F00).wrapping_shl(3)
                    | (share(&shades.six, green) & 0x3F00).wrapping_shr(3)
                    | share(&shades.five, blue).wrapping_shr(8);
            }
        }
    }

    /// Get both columns of a group for the column `x` of the display, empty
    /// ones outside, and the distance from the first one in 1/16.
    fn sides(&self, own: &Lens, x: i32) -> ([&[Dot]; 2], u32) {
        let (left, share) = own.source(0, x.saturating_mul(16).saturating_add(8));
        let lines = usize::from(self.area.size[1]);
        let last = i32::from(self.area.from[0]).saturating_add(self.area.size[0].into()).saturating_sub(1);
        let column = |from: i32| {
            let number = usize::try_from(last.saturating_sub(from)).ok()?;
            let begin = number.checked_mul(lines)?;
            let is_inside = from >= self.area.from[0].into();
            self.dots.get(begin..begin.checked_add(lines)?).filter(|_| is_inside)
        };
        ([left, left.saturating_add(1)].map(|from| column(from).unwrap_or_default()), share)
    }

    /// Draw a part with a depth.
    #[inline(never)]
    pub fn solid(&mut self, own: &Solid, album: &Album<'_>) -> Option<()> {
        let (picture, depths) = (album.find(own.colour)?, album.find(own.depth)?);
        let (table, points) = table(&picture, own.alpha, own.dim)?;
        self.columns(own.place, whole(&picture), |column| {
            let source = line(points, &picture, column.from, column.line).unwrap_or_default();
            let depth = line(depths.bytes, &depths, column.from, column.line).unwrap_or_default();
            // No moving part ends at the edge of the display.
            let fading =
                i32::from(WIDTH).saturating_sub(column.x).saturating_mul(255).wrapping_div(FADE).clamp(0_i32, FULL);
            let below = column.depth.iter_mut().zip(column.dots);
            for (((near, dot), (&byte, &far)), row) in below.zip(source.iter().zip(depth)).zip(column.line..) {
                let shifted = i16::from(far).saturating_add(own.far).clamp(0, 254).saturating_cast::<u8>();
                let distance = if far == EMPTY { EMPTY } else { shifted };
                let is_near = own.bias == u8::MAX
                    || distance != EMPTY && distance <= near.saturating_add(own.bias)
                    || distance == *near;
                let is_wet = own.wet.is_none_or(|plane| {
                    let level =
                        row.saturating_mul(16).saturating_add(i32::from(plane.depth).saturating_mul(far.into()));
                    far != EMPTY && level >= plane.edge.into()
                });
                if !is_near || !is_wet {
                    continue;
                }
                let above = faded(look(&table, byte), fading.saturating_cast());
                over(dot, above);
                let [.., alpha] = above;
                if alpha > 127 && own.bias != u8::MAX {
                    *near = distance.min(*near);
                }
            }
        });
        Some(())
    }

    /// Draw steam.
    #[inline(never)]
    pub fn steam(&mut self, own: &Steam, album: &Album<'_>) -> Option<()> {
        let picture = album.find(own.part)?;
        let table = inked(STEAM, own.alpha, Format::Haze);
        let frames = own.frames.map(|frame| nth(picture.bytes, &picture, frame.into()).unwrap_or_default());
        let size = [picture.entry.width, picture.entry.height].map(|length| length.saturating_mul(2));
        self.columns(own.place, Window { from: [0; 2], size }, |column| {
            // Both columns of both pictures, with a weight of 510 together.
            let mut rows = [0_u32; HEIGHT.wrapping_div(2).strict_add(1).saturating_cast()];
            let sides = [column.from.wrapping_shr(1), column.from.saturating_add(1).wrapping_shr(1)];
            for (points, share) in frames.into_iter().zip([u8::MAX.saturating_sub(own.share), own.share]) {
                // The side behind the edge is the edge itself.
                let Some(near) = line(points, &picture, sides[0], 0) else { continue };
                let far = line(points, &picture, sides[1], 0).unwrap_or(near);
                for ((sum, &one), &other) in rows.iter_mut().zip(near).zip(far) {
                    let both = u32::from(one).wrapping_add(other.into());
                    *sum = sum.wrapping_add(both.wrapping_mul(share.into()));
                }
            }
            // Each row of the picture is two rows of the display.
            let skipped = column.line.saturating_cast::<usize>();
            for (dot, row) in column.dots.iter_mut().zip(skipped..) {
                let at = |number: usize| rows.get(number).copied().unwrap_or_default();
                let sum = at(row.wrapping_shr(1)).wrapping_add(at(row.wrapping_add(1).wrapping_shr(1)));
                // nonzero: a constant.
                let byte = sum.wrapping_div(1_020).saturating_cast();
                if byte > 0 {
                    over(dot, look(&table, byte));
                }
            }
        });
        Some(())
    }

    /// Draw the surface of a liquid.
    #[inline(never)]
    pub fn surface(&mut self, own: &Surface, album: &Album<'_>) -> Option<()> {
        let [lower, higher] = own.pictures.map(|stored| Sampler::new(stored, own.edge, album));
        let (one, next) = (lower?, higher?);
        let veil = Mesh::new(own.veil, album);
        let (place, size) = own.edge.frame(own.above, own.below);
        let [above, below, soft] =
            [own.above, own.below, own.feather.max(1)].map(|length| i32::from(length).saturating_mul(16));
        let (middle, plain) = (own.edge.down().saturating_sub(8), own.alpha);
        let lines = self.lines(place[1], size[1]);
        let rows = mixtures([&one, &next], own.share, lines.clone());
        self.columns(place, Window { from: [0; 2], size }, |column| {
            let Some(arc) = own.edge.arc(column.x) else { return };
            let [left, right] = [&one, &next].map(|sampler| sampler.column(column.x));
            let (hidden, inner) = (veil.column(column.x), Inner::new(own.rim, column.x));
            let is_open = matches!((&hidden, &inner), (Hidden(None), Inner::Whole));
            // Between both edges nothing fades.
            let (from, to) = (arc.saturating_neg(), arc.saturating_add(below).saturating_add(9).saturating_sub(soft));
            let blended = |row: &Mixture| {
                let sides = [(left, &one.table), (right, &next.table)];
                if own.is_quick { row.near(sides) } else { row.dot(sides) }
            };
            let skipped = column.y.saturating_sub(lines.start).saturating_cast::<usize>();
            let used = rows.get(skipped..).unwrap_or_default();
            // An opaque surface is only copied there.
            let [begin, end] = [from, to].map(|edge| {
                let row = whole_row(edge.saturating_add(middle).saturating_add(16)).saturating_sub(column.y);
                if is_open && plain == u8::MAX { row.clamp(0_i32, HEIGHT.into()).saturating_cast::<usize>() } else { 0 }
            });
            let (head, others) = column.dots.split_at_mut(begin.min(column.dots.len()));
            let (inside, tail) = others.split_at_mut(end.saturating_sub(begin).min(others.len()));
            for (dot, row) in inside.iter_mut().zip(used.get(begin..).unwrap_or_default()) {
                over(dot, blended(row));
            }
            let first = column.y.saturating_add(end.saturating_cast());
            let (top, bottom) = (head.iter_mut().zip(column.y..).zip(used), tail.iter_mut().zip(first..));
            for ((dot, y), row) in top.chain(bottom.zip(used.get(end..).unwrap_or_default())) {
                let down = y.wrapping_mul(16).wrapping_sub(middle);
                let usual = if (from..to).contains(&down) {
                    plain
                } else {
                    let behind = arc.saturating_neg().saturating_sub(down);
                    let rest = arc.saturating_add(below).saturating_add(8).saturating_sub(down);
                    if behind >= above && behind > 0_i32 || rest <= 0_i32 {
                        continue;
                    }
                    let of = |part: i32, all: i32| {
                        if part < all { part.saturating_mul(FULL).checked_div(all).unwrap_or(0_i32) } else { FULL }
                    };
                    let back = if behind > 0_i32 { of(above.saturating_sub(behind), above) } else { FULL };
                    scale(own.alpha, back.min(of(rest, soft)).saturating_cast())
                };
                let cover = if is_open { usual } else { scale(usual, scale(inner.cover(y), hidden.cover(y))) };
                if cover > 0 {
                    let blend = blended(row);
                    over(dot, if cover == u8::MAX { blend } else { faded(blend, cover) });
                }
            }
        });
        Some(())
    }
}

/// Veil with its bytes.
struct Mesh<'flash> {
    /// Veil, `None` for one that is not there or that hides nothing.
    own: Option<(Veil, Picture<'flash>)>,
}

impl<'flash> Mesh<'flash> {
    /// Get the bytes for the column `x` of the display.
    fn column(&self, x: i32) -> Hidden<'flash> {
        Hidden(self.own.and_then(|(veil, picture)| {
            let [left, top] = home(&picture).map(i32::from);
            Some((veil, line(picture.bytes, &picture, x.saturating_sub(left), 0)?, top))
        }))
    }

    /// Find the bytes of a `veil`.
    fn new(veil: Option<Veil>, album: &Album<'flash>) -> Self {
        Self { own: veil.and_then(|own| Some((own, album.find(own.part)?))) }
    }
}

/// Column of a veil with the distance of its bytes from the top, `None` if it
/// hides nothing.
struct Hidden<'flash>(Option<(Veil, &'flash [u8], i32)>);

impl Hidden<'_> {
    /// Get how much of the line `y` of the display is drawn, 255 for all.
    fn cover(&self, y: i32) -> u8 {
        let Some((veil, bytes, top)) = self.0 else { return u8::MAX };
        let Some(&byte) = usize::try_from(y.saturating_sub(top)).ok().and_then(|row| bytes.get(row)) else {
            return u8::MAX;
        };
        let below = before(veil.limit, byte);
        match veil.side {
            Side::Above => u8::MAX.saturating_sub(below),
            Side::Below => below,
        }
    }
}

/// Column of the inner side of a rim.
enum Inner {
    /// Half of its height and its middle in 1/16 of a point.
    Between(i32, i32),
    /// Beside the rim.
    Nothing,
    /// There is no rim.
    Whole,
}

impl Inner {
    /// Get how much of the line `y` of the display is inside, 255 for all.
    fn cover(&self, y: i32) -> u8 {
        let (arc, middle) = match *self {
            Self::Between(arc, middle) => (arc, middle),
            Self::Nothing => return 0,
            Self::Whole => return u8::MAX,
        };
        let down = y.saturating_mul(16).saturating_add(8).saturating_sub(middle).saturating_abs();
        arc.saturating_sub(down).saturating_add(8).saturating_mul(16).clamp(0_i32, FULL).saturating_cast()
    }

    /// Get the column `x` of a `rim`.
    fn new(rim: Option<Ellipse>, x: i32) -> Self {
        rim.map_or(Self::Whole, |own| own.arc(x).map_or(Self::Nothing, |arc| Self::Between(arc, own.down())))
    }
}

/// Row of a picture with the share of the next one, 255 for all of it.
#[derive(Clone, Copy)]
struct Row {
    /// Row.
    first: u16,
    /// Share.
    share: u8,
}

/// What two pictures give for a row of the display: two rows of each.
#[derive(Clone, Copy)]
struct Mixture {
    /// First rows.
    firsts: [u16; 2],
    /// Shares of the rows of each picture, together 255.
    shares: [[u8; 2]; 2],
}

impl Mixture {
    /// Get the colour from a column of each picture with its table.
    fn dot(self, columns: [(&[u8], &Table); 2]) -> Dot {
        let mut sums = [0x0080_0080_u32; 2];
        for (((column, table), first), shares) in columns.into_iter().zip(self.firsts).zip(self.shares) {
            let rows = column.get(first.into()..).unwrap_or_default();
            let upper = rows.first().copied().unwrap_or_default();
            for (byte, share) in [upper, rows.get(1).copied().unwrap_or(upper)].into_iter().zip(shares) {
                for (sum, pair) in sums.iter_mut().zip(pairs(look(table, byte))) {
                    *sum = sum.wrapping_add(pair.wrapping_mul(share.into()));
                }
            }
        }
        joined(sums.map(|sum| sum.wrapping_add(sum.wrapping_shr(8) & PAIR).wrapping_shr(8) & PAIR))
    }

    /// Get the colour as [`Self::dot`] does, only from the nearer row of each
    /// picture.
    #[inline]
    fn near(self, [low, high]: [(&[u8], &Table); 2]) -> Dot {
        let ([first, second], [lower, upper]) = (self.firsts, self.shares);
        let colour = |(column, table): (&[u8], &Table), row: u16, [one, next]: [u8; 2]| {
            let place = usize::from(row).saturating_add((next > one).into());
            pairs(look(table, column.get(place).copied().unwrap_or_default()))
        };
        let share = u32::from(upper[0]).wrapping_add(upper[1].into());
        let part = share.wrapping_add(share.wrapping_shr(7));
        shared(joined(colour(low, first, lower)), colour(high, second, upper), [256_u32.wrapping_sub(part), part])
    }
}

/// Stored surface that is scaled to the edge of a level.
struct Sampler<'flash> {
    /// Edge of the level.
    edge:    Ellipse,
    /// Picture.
    picture: Picture<'flash>,
    /// Points.
    points:  &'flash [u8],
    /// Stored surface.
    stored:  Stored,
    /// Colours.
    table:   Table,
}

impl<'flash> Sampler<'flash> {
    /// Get the column of the picture for the column `x` of the display.
    fn column(&self, x: i32) -> &'flash [u8] {
        let [own, to] = [self.stored.edge.axes[0], self.edge.axes[0]].map(i32::from);
        let distance = x.saturating_mul(16).saturating_add(8).saturating_sub(self.edge.across());
        let place = distance.saturating_mul(own).checked_div(to).unwrap_or_default();
        let left = place.saturating_add(self.stored.edge.across()).wrapping_shr(4);
        line(self.points, &self.picture, left.saturating_sub(self.picture.entry.x.into()), 0).unwrap_or_default()
    }

    /// Find the picture.
    fn new(stored: Stored, edge: Ellipse, album: &Album<'flash>) -> Option<Self> {
        let picture = album.find(stored.part)?;
        let (table, points) = table(&picture, u8::MAX, u8::MAX)?;
        Some(Self { edge, picture, points, stored, table })
    }

    /// Get the rows of the picture for these `lines` of the display. What is
    /// above and below the edge is not scaled.
    fn rows(&self, lines: Range<i32>) -> [Row; HEIGHT.saturating_cast()] {
        let [own, to] = [self.stored.edge.axes[1], self.edge.axes[1]].map(i32::from);
        let most = i32::from(self.picture.entry.height).saturating_sub(1);
        let mut rows = [Row { first: 0, share: 0 }; HEIGHT.saturating_cast()];
        for (into, line_of) in rows.iter_mut().zip(lines) {
            let down = line_of.saturating_mul(16).saturating_add(8).saturating_sub(self.edge.down());
            let inside = down.clamp(to.saturating_neg(), to);
            let scaled = inside.saturating_mul(own).checked_div(to).unwrap_or_default();
            let place = scaled.saturating_add(down).saturating_sub(inside).saturating_add(self.stored.edge.down());
            let row = place.saturating_sub(i32::from(self.picture.entry.y).saturating_mul(16)).saturating_sub(8);
            *into = Row {
                first: row.wrapping_shr(4).clamp(0_i32, most).saturating_cast(),
                share: (row & 15).saturating_mul(17).saturating_cast(),
            };
        }
        rows
    }
}

impl Ellipse {
    /// Get the middle from the left in 1/16 of a point.
    fn across(self) -> i32 { self.middle[0].into() }

    /// Get half of the height in the column `x`, `None` beside the ellipse.
    fn arc(self, x: i32) -> Option<i32> {
        let [width, height] = self.axes.map(u32::from);
        let distance = x.saturating_mul(16).saturating_add(8).saturating_sub(self.across()).unsigned_abs();
        let rest = width.checked_mul(width)?.checked_sub(distance.checked_mul(distance)?)?;
        Some(rest.isqrt().saturating_mul(height).checked_div(width)?.saturating_cast())
    }

    /// Get the middle from the top in 1/16 of a point.
    fn down(self) -> i32 { self.middle[1].into() }

    /// Get place and size of its frame with more points above and below.
    #[inline]
    #[must_use = "the frame is only computed"]
    pub fn frame(self, above: u8, below: u8) -> ([i16; 2], [u16; 2]) {
        let [width, height] = self.axes.map(|length| length.div_ceil(16).saturating_add(1));
        let [x, y] = self.middle.map(|length| length.wrapping_shr(4));
        let left = x.saturating_sub(width.saturating_cast());
        let top = y.saturating_sub(height.saturating_cast()).saturating_sub(above.into());
        let more = u16::from(above).saturating_add(below.into());
        ([left, top], [width.saturating_mul(2), height.saturating_mul(2).saturating_add(more)])
    }

    /// Get the front of the ellipse in the column `x` in points from the top,
    /// `None` beside it.
    #[inline]
    #[must_use = "the place is only computed"]
    pub fn front(self, x: i32) -> Option<i32> { Some(self.arc(x)?.saturating_add(self.down()).wrapping_shr(4)) }
}

/// Get the colours from the edge to the middle of a glow.
fn colours(tint: Tint) -> Table {
    let mut table = [[u8::MAX; 4]; 256];
    for (into, share) in table.iter_mut().zip(0..=u8::MAX) {
        let ([r0, g0, b0], [r1, g1, b1]) = (Tint::BASE, tint.peak());
        *into = [mix(b0, b1, share), mix(g0, g1, share), mix(r0, r1, share), u8::MAX];
    }
    table
}

/// Add two pairs of bytes, each up to 255.
const fn added(one: u32, next: u32) -> u32 {
    let sum = one.wrapping_add(next);
    let over = sum & 0x0100_0100;
    (sum | over.wrapping_sub(over.wrapping_shr(8))) & PAIR
}

/// Get both bytes of a pair multiplied with a share of 255, as [`scale`] does
/// it with one.
fn dimmed(pair: u32, share: u8) -> u32 {
    let sum = pair.wrapping_mul(share.into()).wrapping_add(0x0080_0080);
    sum.wrapping_add(sum.wrapping_shr(8) & PAIR).wrapping_shr(8) & PAIR
}

/// Mix two columns of a picture `into` sums of 16 parts, `share` of them from
/// the second one, with an empty row above and below.
fn blend(into: &mut [[u32; 2]], [near, far]: [&[u8]; 2], share: u32, table: &Table) {
    into.fill([0; 2]);
    let rows = into.get_mut(1..).unwrap_or_default();
    let rest = 16_u32.wrapping_sub(share);
    if near.len() == far.len() {
        for ((sums, &one), &other) in rows.iter_mut().zip(near).zip(far) {
            let (from, to) = (pairs(look(table, one)), pairs(look(table, other)));
            let sum = |own: u32, next: u32| own.wrapping_mul(rest).wrapping_add(next.wrapping_mul(share));
            *sums = [sum(from[0], to[0]), sum(from[1], to[1])];
        }
        return;
    }
    // One column is outside of the picture.
    let (bytes, part) = if near.is_empty() { (far, share) } else { (near, rest) };
    for (sums, &byte) in rows.iter_mut().zip(bytes) {
        *sums = pairs(look(table, byte)).map(|pair| pair.wrapping_mul(part));
    }
}

/// Get a colour with this share of its strength.
fn faded(dot: Dot, share: u8) -> Dot { joined(pairs(dot).map(|pair| dimmed(pair, share))) }

/// Get the first row of a column that is not clear, and the one behind the
/// last, both in steps of four.
fn filled(bytes: &[u8]) -> (usize, usize) {
    let (words, rest) = bytes.as_chunks::<4>();
    let is_filled = |word: &[u8; 4]| *word != [0; 4];
    let first = words.iter().position(is_filled).unwrap_or(words.len());
    let last = if rest.iter().any(|&byte| byte > 0) {
        bytes.len()
    } else {
        words.iter().rposition(is_filled).map_or(0, |number| number.saturating_add(1).saturating_mul(4))
    };
    (first.saturating_mul(4), last)
}

/// Draw a column of a group with a share of 255, and for each point the numbers
/// of both rows.
#[inline(never)]
fn hinted(dots: &mut [Dot], rows: &[[u16; 2]], group: &[Dot], share: u8) {
    // 256 parts need no division.
    let part = u32::from(share).wrapping_add(share.wrapping_shr(7).into());
    let rest = 256_u32.wrapping_sub(part);
    for (dot, &row) in dots.iter_mut().zip(rows) {
        let point = mean(group, row);
        if point >= 0xFF00_0000 {
            *dot = shared(*dot, pairs(point.to_le_bytes()), [rest, part]);
        } else if point != 0 {
            over(dot, faded(point.to_le_bytes(), share));
        } else {
            // Nothing is there.
        }
    }
}

/// Get the fixed place of a picture.
const fn home(picture: &Picture<'_>) -> [i16; 2] { [picture.entry.x, picture.entry.y] }

/// Get the table of a mask in one colour.
fn inked([red, green, blue]: [u8; 3], alpha: u8, format: Format) -> Table {
    let mut table = [[0; 4]; 256];
    let step = if format == Format::Mask { 17 } else { 1 };
    for (into, number) in table.iter_mut().zip(0..=u8::MAX) {
        *into = faded([blue, green, red, u8::MAX], scale(number.saturating_mul(step), alpha));
    }
    table
}

/// Get the point of two pairs.
const fn joined([low, high]: [u32; 2]) -> Dot { (low | high.wrapping_shl(8)).to_le_bytes() }

/// Get the mean of two columns of points `into` a third one. A column outside
/// of the group is empty.
fn halve(into: &mut [Dot], [near, far]: [&[Dot]; 2]) {
    if near.len() == far.len() {
        for ((point, &one), &next) in into.iter_mut().zip(near).zip(far) {
            let (begin, end) = (u32::from_le_bytes(one), u32::from_le_bytes(next));
            *point = (begin | end).wrapping_sub(((begin ^ end) & 0xFEFE_FEFE).wrapping_shr(1)).to_le_bytes();
        }
        return;
    }
    for (point, &dot) in into.iter_mut().zip(if near.is_empty() { far } else { near }) {
        *point = (u32::from_le_bytes(dot).wrapping_shr(1) & 0x7F7F_7F7F).to_le_bytes();
    }
}

/// Get the points of a picture from a `row` of a `column` on, `None` outside.
fn line<'flash>(points: &'flash [u8], picture: &Picture<'_>, column: i32, row: i32) -> Option<&'flash [u8]> {
    let [width, height] = [picture.entry.width, picture.entry.height].map(usize::from);
    let from = width.checked_sub(1)?.checked_sub(usize::try_from(column).ok()?)?;
    let own = points.get(from.checked_mul(height)?..)?.get(..height)?;
    own.get(usize::try_from(row).ok()?..)
}

/// Draw a point that is multiplied with its alpha over another one with a share
/// of 255.
fn lay(dot: &mut Dot, point: u32, share: u8) {
    if point >= 0xFF00_0000 && share == u8::MAX {
        *dot = point.to_le_bytes();
    } else if point != 0 {
        let above = point.to_le_bytes();
        over(dot, if share == u8::MAX { above } else { faded(above, share) });
    } else {
        // Nothing is there.
    }
}

/// Get a colour of a table.
fn look(table: &Table, byte: u8) -> Dot { table.get(usize::from(byte)).copied().unwrap_or_default() }

/// Get what two pictures give for these `lines` of the display, with this
/// `share` of the second one.
fn mixtures(samplers: [&Sampler<'_>; 2], share: u8, lines: Range<i32>) -> [Mixture; HEIGHT.saturating_cast()] {
    let count = lines.end.saturating_sub(lines.start).saturating_cast();
    let [lows, highs] = samplers.map(|sampler| sampler.rows(lines.clone()));
    let mut mixtures = [Mixture { firsts: [0; 2], shares: [[0; 2]; 2] }; HEIGHT.saturating_cast()];
    for ((into, low), high) in mixtures.iter_mut().zip(lows).zip(highs).take(count) {
        let split = |row: Row, all: u8| {
            let second = scale(row.share, all);
            [all.saturating_sub(second), second]
        };
        *into = Mixture {
            firsts: [low.first, high.first],
            shares: [split(low, u8::MAX.saturating_sub(share)), split(high, share)],
        };
    }
    mixtures
}

/// Get the mean of two rows of a column, rounded down, as that of two columns
/// is rounded up. A row outside of the group is empty.
#[inline]
fn mean(group: &[Dot], rows: [u16; 2]) -> u32 {
    let [one, next] = rows.map(|row| group.get(usize::from(row)).map_or(0, |&dot| u32::from_le_bytes(dot)));
    (one & next).wrapping_add(((one ^ next) & 0xFEFE_FEFE).wrapping_shr(1))
}

/// Mix two bytes, 255 for all of the second one.
fn mix(one: u8, next: u8, share: u8) -> u8 {
    scale(one, u8::MAX.saturating_sub(share)).saturating_add(scale(next, share))
}

/// Multiply colours with their alpha.
#[inline(never)]
pub fn multiply(dots: &mut [Dot]) {
    let (fours, rest) = dots.as_chunks_mut::<4>();
    for four in fours {
        // Most points are clear or opaque beside each other.
        let [first, second, third, last] = four.map(u32::from_le_bytes);
        if first | second | third | last != 0 && first & second & third & last < 0xFF00_0000 {
            strengthen(four);
        }
    }
    strengthen(rest);
}

/// Get the coverage of a mask with 4 bits in a `column` from a `row` on.
fn nibbles(points: &[u8], height: u16, width: u16, column: i32, row: i32) -> impl Iterator<Item = u8> {
    let first = row.saturating_cast::<usize>();
    let used = pairs_of(points, height, width, column).get(first.wrapping_shr(1)..).unwrap_or_default();
    used.iter().flat_map(|&pair| [pair & 0x0F, pair.wrapping_shr(4)]).skip(first & 1)
}

/// Get the points of a picture of a loop behind the colours.
fn nth<'flash>(points: &'flash [u8], picture: &Picture<'_>, frame: i32) -> Option<&'flash [u8]> {
    let height =
        if picture.entry.format == Format::Mask { picture.entry.height.div_ceil(2) } else { picture.entry.height };
    let length = usize::from(height).checked_mul(picture.entry.width.into())?;
    points.get(length.checked_mul(usize::try_from(frame).ok()?)?..)?.get(..length)
}

/// Draw a colour that is multiplied with its alpha over a point.
fn over(dot: &mut Dot, above: Dot) {
    let [.., alpha] = above;
    if alpha == u8::MAX {
        *dot = above;
    }
    if alpha == u8::MAX || above == [0; 4] {
        return;
    }
    let rest = u8::MAX.saturating_sub(alpha);
    let ([b0, g0], [b1, g1]) = (pairs(*dot), pairs(above));
    *dot = joined([added(dimmed(b0, rest), b1), added(dimmed(g0, rest), g1)]);
}

/// Get the bytes of a `column` of a mask with 4 bits, none outside.
fn pairs_of(points: &[u8], height: u16, width: u16, column: i32) -> &[u8] {
    let bytes = usize::from(height.div_ceil(2));
    let from = i32::from(width).saturating_sub(1).saturating_sub(column);
    let start = usize::try_from(from).ok().and_then(|own| own.checked_mul(bytes));
    start.and_then(|own| points.get(own..own.checked_add(bytes)?)).unwrap_or_default()
}

/// Get blue with red, and green with alpha, each byte with room above it.
const fn pairs(dot: Dot) -> [u32; 2] {
    let word = u32::from_le_bytes(dot);
    [word & PAIR, word.wrapping_shr(8) & PAIR]
}

/// Get a byte multiplied with a share of 255.
fn scale(byte: u8, share: u8) -> u8 {
    let sum = u32::from(byte).saturating_mul(share.into()).saturating_add(128);
    sum.saturating_mul(257).wrapping_shr(16).saturating_cast()
}

/// Draw a column of a group, and for each point the numbers of both rows.
#[inline(never)]
fn seen(dots: &mut [Dot], rows: &[[u16; 2]], group: &[Dot]) {
    for (dot, &row) in dots.iter_mut().zip(rows) {
        let [upper, lower] = row;
        // Only the edges of the group have no second row.
        let pair = group.get(upper.into()..).and_then(<[Dot]>::first_chunk::<2>);
        let point = pair.map_or_else(
            || mean(group, row),
            |&[one, next]| mean(&[one, if lower == upper { one } else { next }], [0, 1]),
        );
        if point >= 0xFF00_0000 {
            *dot = point.to_le_bytes();
        } else if point != 0 {
            over(dot, point.to_le_bytes());
        } else {
            // Nothing is there.
        }
    }
}

/// Get a colour with an opaque one over it, each with a number of 256 parts.
fn shared(dot: Dot, above: [u32; 2], [rest, part]: [u32; 2]) -> Dot {
    let ([b0, g0], [b1, g1]) = (pairs(dot), above);
    let sum = |one: u32, next: u32| {
        let whole = one.wrapping_mul(rest).wrapping_add(next.wrapping_mul(part));
        whole.wrapping_add(0x0080_0080).wrapping_shr(8) & PAIR
    };
    joined([sum(b0, b1), sum(g0, g1)])
}

/// Multiply each colour with its alpha.
fn strengthen(dots: &mut [Dot]) {
    for dot in dots {
        let [.., alpha] = *dot;
        let [low, high] = pairs(*dot);
        let strong = dimmed(high, alpha) & 0xFF | u32::from(alpha).wrapping_shl(16);
        *dot = joined([dimmed(low, alpha), strong]);
    }
}

/// Mix two columns of points `into` sums of 16 parts, `share` of them from the
/// second one. A column outside of the group is empty.
fn stir(into: &mut [[u32; 2]], [near, far]: [&[Dot]; 2], share: u32) {
    let rest = 16_u32.wrapping_sub(share);
    if near.len() == far.len() {
        for ((sums, &one), &other) in into.iter_mut().zip(near).zip(far) {
            let (from, to) = (pairs(one), pairs(other));
            let sum = |own: u32, next: u32| own.wrapping_mul(rest).wrapping_add(next.wrapping_mul(share));
            *sums = [sum(from[0], to[0]), sum(from[1], to[1])];
        }
        return;
    }
    let (dots, part) = if near.is_empty() { (far, share) } else { (near, rest) };
    for (sums, &dot) in into.iter_mut().zip(dots) {
        *sums = pairs(dot).map(|pair| pair.wrapping_mul(part));
    }
}

/// Get the colours of a picture and its points behind them.
fn table<'flash>(picture: &Picture<'flash>, alpha: u8, dim: u8) -> Option<(Table, &'flash [u8])> {
    let length = usize::from(picture.entry.colours).checked_mul(4)?;
    let (colours, points) = picture.bytes.split_at_checked(length)?;
    let mut table = [[0; 4]; 256];
    for (into, &[blue, green, red, own]) in table.iter_mut().zip(colours.as_chunks::<4>().0) {
        let share = if picture.entry.format == Format::Light { alpha } else { scale(own, alpha) };
        *into = if [share, own, alpha, dim] == [u8::MAX; 4] {
            [blue, green, red, own]
        } else {
            let [b1, g1, r1] = [blue, green, red].map(|part| scale(scale(part, dim), share));
            [b1, g1, r1, scale(own, alpha)]
        };
    }
    Some((table, points))
}

/// Get the strength of the glow at a `place` of a side with this `size`.
fn weight(place: i32, middle: u16, size: u16, reach: u32) -> u8 {
    let own: u16 = place.saturating_cast();
    let edge = own.min(size.saturating_sub(1).saturating_sub(own)).saturating_sub(DARK);
    // nonzero: constants.
    let dawn = u32::from(edge).min(DAWN).saturating_mul(255).wrapping_div(DAWN);
    let rise = dawn.saturating_mul(dawn).saturating_mul(765_u32.saturating_sub(dawn.saturating_mul(2)));
    let share = rise.wrapping_div(65_025).min(255).saturating_cast();
    let distance =
        u32::from(own.abs_diff(middle)).saturating_mul(STEPS).saturating_mul(255).checked_div(reach).unwrap_or(0);
    let (step, rest) = (distance.wrapping_div(255), distance.wrapping_rem(255));
    let bell = |number: u32| BELL.get(number.saturating_cast::<usize>()).copied().unwrap_or_default();
    scale(share, mix(bell(step), bell(step.saturating_add(1)), rest.saturating_cast()))
}

/// Get all of a picture.
const fn whole(picture: &Picture<'_>) -> Window {
    Window { from: [0; 2], size: [picture.entry.width, picture.entry.height] }
}

/// Get the first line of the display that does not end above a `place` in 1/16
/// of a point.
const fn whole_row(place: i32) -> i32 { place.saturating_sub(1).wrapping_shr(4) }

/// Get how much is drawn of a point whose `byte` may not be above the `limit`.
const fn before(limit: u8, byte: u8) -> u8 {
    let steps = limit.saturating_add(SOFT).saturating_sub(byte);
    // nonzero: a constant.
    u8::MAX.wrapping_div(SOFT).saturating_mul(if steps < SOFT { steps } else { SOFT })
}

#[cfg(test)]
mod tests {
    use super::{Dot, EMPTY, Strip, multiply};
    use crate::{
        album::Album,
        index::{Entry, Format, write},
        layer::{
            Body,
            Dial,
            Ellipse,
            Glow,
            Layer,
            Lens,
            Paint,
            Rings,
            Scaled,
            Side,
            Solid,
            Stored,
            Surface,
            Tint,
            Veil,
            Window,
        },
        part::{Family, Part},
        sector::LENGTH,
    };
    use alloc::{boxed::Box, vec, vec::Vec};
    use ecam_model::checksum::{Checksum as _, Software};

    /// Part of the display that is drawn.
    const AREA: Window = Window { from: [100, 50], size: [4, 2] };

    /// Dark and bright red, then four columns from the right to the left.
    const PICTURE: [u8; 16] = [0, 0, 50, 255, 0, 0, 200, 255, 1, 0, 0, 0, 0, 1, 1, 1];

    /// Get a part with this place in its family.
    fn part(family: Family, place: u16) -> Part {
        let first = Part::named(family, if family == Family::Film { "esp_empty" } else { "back" });
        Part::new(first.map_or(0, Part::get).strict_add(place))
    }

    /// Make a flash with small pictures of 4 x 2 points and 2 colours.
    fn album(parts: &[(Part, Format, [i16; 2], &[u8])]) -> Option<Album<'static>> {
        let mut flash = vec![0xFF; LENGTH.strict_mul(8)];
        let mut entries = Vec::new();
        for &(own, format, [x, y], bytes) in parts {
            entries.push(Entry {
                colours: if format == Format::Colours { 2 } else { 0 },
                count: 1,
                format,
                height: 2,
                length: bytes.len().saturating_cast(),
                part: own,
                place: flash.len().saturating_cast(),
                sum: Software.crc32(bytes),
                width: 4,
                x,
                y,
            });
            flash.extend_from_slice(bytes);
            flash.resize(flash.len().div_ceil(LENGTH).strict_mul(LENGTH), 0xFF);
        }
        entries.sort_by_key(|own| own.part);
        let is_right = flash.first_chunk_mut().is_some_and(|room| write(room, [1, 0, 0], &entries, &mut Software));
        assert!(is_right, "the index");
        Album::open(Box::leak(flash.into_boxed_slice()), Box::leak(Box::new(Software)))
    }

    /// Draw into a dark strip, and get the red of its points line by line of
    /// the display.
    fn red(draw: impl FnOnce(&mut Strip<'_>)) -> [[u8; 4]; 2] {
        let (mut dots, mut depth): ([Dot; 8], _) = ([[0, 0, 0, 255]; 8], [EMPTY; 8]);
        draw(&mut Strip::new(AREA, &mut dots, &mut depth));
        let mut lines = [[0; 4]; 2];
        for (number, &[.., own, _]) in dots.iter().enumerate() {
            // The rightmost column comes first.
            let (x, y) = (3_usize.strict_sub(number.strict_div(2)), number.strict_rem(2));
            if let Some(into) = lines.get_mut(y).and_then(|line| line.get_mut(x)) {
                *into = own;
            }
        }
        lines
    }

    #[test]
    fn a_picture_is_turned_and_cut() {
        let own = part(Family::Film, 0);
        let Some(known) = album(&[(own, Format::Colours, [0; 2], &PICTURE)]) else { return };
        let layer =
            |place, window, dim| Layer { alpha: 255, frame: 0, paint: Paint::Own(dim), part: own, place, window };
        let whole = red(|strip| assert_eq!(strip.layer(&layer([100, 50], None, 255), &known), Some(()), "it is there"));
        assert_eq!(whole, [[200, 50, 50, 200], [200, 200, 50, 50]], "all of it");
        let shifted = red(|strip| assert_eq!(strip.layer(&layer([102, 49], None, 255), &known), Some(()), "beside"));
        assert_eq!(shifted, [[0, 0, 200, 200], [0; 4]], "partly outside");
        let window = Some(Window { from: [1, 0], size: [2, 1] });
        let cut = red(|strip| assert_eq!(strip.layer(&layer([100, 51], window, 255), &known), Some(()), "cut"));
        assert_eq!(cut, [[0; 4], [50, 50, 0, 0]], "a window");
        let dim = red(|strip| assert_eq!(strip.layer(&layer([100, 50], None, 102), &known), Some(()), "dim"));
        assert_eq!(dim, [[80, 20, 20, 80], [80, 80, 20, 20]], "with two fifths of the brightness");
        let missing = Layer { part: part(Family::Film, 1), ..layer([100, 50], None, 255) };
        assert_eq!(red(|strip| assert_eq!(strip.layer(&missing, &known), None, "not there")), [[0; 4]; 2], "nothing");
    }

    #[test]
    fn a_group_behind_a_lens_is_one_picture() {
        let group = Window { from: [200, 50], size: [4, 2] };
        let (mut dots, mut depth): ([Dot; 8], _) = ([[0; 4]; 8], [EMPTY; 8]);
        let mut own = Strip::new(group, &mut dots, &mut depth);
        own.fill(Window { from: [201, 50], size: [2, 2] }, [200, 0, 0]);
        own.fill(Window { from: [202, 51], size: [1, 1] }, [100, 0, 0]);
        let drawn = |alpha, [x, y]: [i32; 2], size| {
            let lens = Lens { alpha, area: group, count: 2, glow: None, is_quick: false, place: [x, y], size, soft: 0 };
            red(|strip| strip.lens(&lens, &own))
        };
        let beside = [-1_600_i32, 0_i32];
        assert_eq!(drawn(255, beside, Scaled::FULL), [[0, 200, 200, 0], [0, 200, 100, 0]], "moved");
        assert_eq!(drawn(51, beside, Scaled::FULL), [[0, 40, 40, 0], [0, 40, 20, 0]], "one opacity for both");
        assert_eq!(drawn(255, [-1_600_i32, 16_i32], Scaled::FULL), [[0; 4], [0, 200, 200, 0]], "a line lower");
        // A quarter of the first line is above the group.
        let large = drawn(255, [-4_800_i32, -800_i32], 8_192);
        assert_eq!(large, [[0, 37, 112, 150], [0, 50, 150, 193]], "twice as large");
    }

    #[test]
    fn a_quick_lens_draws_the_same_picture() {
        let group = Window { from: [100, 50], size: [4, 2] };
        let (mut dots, mut depth): ([Dot; 8], _) = ([[0; 4]; 8], [EMPTY; 8]);
        let mut own = Strip::new(group, &mut dots, &mut depth);
        own.fill(Window { from: [101, 50], size: [2, 2] }, [200, 0, 0]);
        for alpha in [255, 128, 51] {
            for x in [0_i32, 16_i32, 32_i32] {
                let [fine, quick] = [false, true].map(|is_quick| {
                    let place = [x, 0_i32];
                    let lens =
                        Lens { alpha, area: group, count: 1, glow: None, is_quick, place, size: Scaled::FULL, soft: 0 };
                    red(|strip| strip.lens(&lens, &own))
                });
                assert_eq!(quick, fine, "{x} with {alpha}");
            }
        }
    }

    #[test]
    fn a_surface_has_the_same_points_in_each_way_to_draw_it() {
        let own = part(Family::Film, 0);
        let Some(known) = album(&[(own, Format::Colours, [100, 50], &PICTURE)]) else { return };
        let edge = Ellipse { axes: [640, 160], middle: [1_632, 816] };
        let drawn = |alpha, is_quick| {
            let (feather, pictures) = (1, [Stored { edge, part: own }; 2]);
            let surface = Surface {
                above: 0,
                alpha,
                below: 0,
                edge,
                feather,
                is_quick,
                pictures,
                rim: None,
                share: 100,
                veil: None,
            };
            red(|strip| assert_eq!(strip.surface(&surface, &known), Some(()), "it is there"))
        };
        for is_quick in [false, true] {
            assert_eq!(drawn(255, is_quick), [[200, 50, 50, 200], [200, 200, 50, 50]], "as it is stored");
            assert_eq!(drawn(51, is_quick), [[40, 10, 10, 40], [40, 40, 10, 10]], "with a fifth of the opacity");
        }
    }

    #[test]
    fn a_colour_is_multiplied_with_its_alpha() {
        let mut dots = [[200, 100, 50, 255]; 6];
        multiply(&mut dots);
        assert_eq!(dots, [[200, 100, 50, 255]; 6], "opaque ones stay");
        dots[1] = [0; 4];
        dots[2] = [200, 100, 50, 51];
        dots[5] = [200, 100, 50, 51];
        multiply(&mut dots);
        let [whole, part] = [[200, 100, 50, 255], [40, 20, 10, 51]];
        assert_eq!(dots, [whole, [0; 4], part, whole, whole, part], "only where it is clear in part");
    }

    #[test]
    fn a_picture_gets_smaller_by_the_mean_of_its_points() {
        let own = part(Family::Film, 0);
        let Some(known) = album(&[(own, Format::Colours, [0; 2], &PICTURE)]) else { return };
        let drawn = |place, size, alpha| {
            let scaled = Scaled { alpha, dim: 255, part: own, place, size };
            red(|strip| assert_eq!(strip.scaled(&scaled, &known), Some(()), "it is there"))
        };
        let place = [1_600, 800];
        assert_eq!(drawn(place, Scaled::FULL, 255), [[200, 50, 50, 200], [200, 200, 50, 50]], "the stored size");
        assert_eq!(drawn(place, 2_048, 255), [[162, 87, 0, 0], [0; 4]], "half of it");
        assert_eq!(drawn([1_616, 800], 2_048, 255), [[0, 162, 87, 0], [0; 4]], "one point farther");
        assert_eq!(drawn(place, 2_048, 0), [[0; 4]; 2], "without opacity");
    }

    #[test]
    fn a_damaged_part_is_not_drawn() {
        let own = part(Family::Film, 0);
        let mut flash = vec![0xFF; LENGTH.strict_mul(9)];
        let entry = Entry {
            colours: 2,
            count:   1,
            format:  Format::Colours,
            height:  2,
            length:  16,
            part:    own,
            place:   LENGTH.strict_mul(8).saturating_cast(),
            sum:     Software.crc32(&PICTURE),
            width:   4,
            x:       0,
            y:       0,
        };
        assert!(flash.first_chunk_mut().is_some_and(|room| write(room, [1, 0, 0], &[entry], &mut Software)), "index");
        let album = Album::open(Box::leak(flash.into_boxed_slice()), Box::leak(Box::new(Software)));
        assert!(album.is_some_and(|known| known.find(own).is_none()), "its bytes are others");
    }

    #[test]
    fn rings_end_with_their_edge() {
        let own = part(Family::Film, 0);
        let mut flash = vec![0xFF; LENGTH.strict_mul(9)];
        // One line of clear points, each with four bits of 0 beside it.
        let bytes = [7; 4];
        let entry = Entry {
            colours: 0,
            count:   1,
            format:  Format::Mask,
            height:  1,
            length:  4,
            part:    own,
            place:   LENGTH.strict_mul(8).saturating_cast(),
            sum:     Software.crc32(&bytes),
            width:   4,
            x:       0,
            y:       0,
        };
        assert!(flash.first_chunk_mut().is_some_and(|room| write(room, [1, 0, 0], &[entry], &mut Software)), "index");
        if let Some(room) = flash.last_chunk_mut::<LENGTH>().and_then(|sector| sector.first_chunk_mut()) {
            *room = bytes;
        }
        let Some(known) = Album::open(Box::leak(flash.into_boxed_slice()), Box::leak(Box::new(Software))) else {
            return;
        };
        let edge = Ellipse { axes: [32, 8], middle: [1_632, 800] };
        let rings = Rings { alpha: 255, edge, frame: 0, part: own, rim: None, veil: None };
        let found = red(|strip| {
            strip.fill(AREA, [200; 3]);
            assert_eq!(strip.rings(&rings, &known), Some(()), "drawn");
        });
        assert_eq!(found, [[200; 4]; 2], "nothing below the last line");
    }

    #[test]
    fn a_veil_and_a_level_hide_points() {
        let (own, order) = (part(Family::Film, 0), part(Family::Film, 1));
        let bytes = [90, 90, 60, 60, 30, 30, 0, 0];
        let Some(known) =
            album(&[(own, Format::Colours, [100, 50], &PICTURE), (order, Format::Haze, [100, 50], &bytes)])
        else {
            return;
        };
        let above = Ellipse { axes: [7_680, 16], middle: [1_616, -64] };
        let body = Body { alpha: 255, edge: above, feather: 1, part: own, veil: None };
        for (side, expected) in [(Side::Below, [200, 50, 0, 0]), (Side::Above, [0, 0, 50, 200])] {
            let veil = Some(Veil { limit: 40, part: order, side });
            let found = red(|strip| assert_eq!(strip.body(&Body { veil, ..body }, &known), Some(()), "drawn"));
            assert_eq!(found[0], expected, "{side:?}");
        }
        let level = Ellipse { axes: [800, 16], middle: [1_616, 800] };
        let found = red(|strip| assert_eq!(strip.body(&Body { edge: level, ..body }, &known), Some(()), "drawn"));
        assert!(found[0].iter().all(|&red| red < 16), "above the level: {found:?}");
        assert!(found[1][0] > 150, "below it: {found:?}");
    }

    #[test]
    fn a_dial_is_drawn_up_to_its_limit() {
        let (own, order) = (part(Family::Film, 0), part(Family::Film, 1));
        let bytes = [90, 90, 60, 60, 30, 30, 1, 1];
        let Some(known) = album(&[(own, Format::Colours, [0; 2], &PICTURE), (order, Format::Haze, [0; 2], &bytes)])
        else {
            return;
        };
        for (limit, expected) in [(40, [200, 50, 0, 0]), (250, [200, 50, 50, 200])] {
            let dial = Dial { alpha: 255, limit, order, part: own, place: [100, 50] };
            let found = red(|strip| assert_eq!(strip.dial(&dial, &known), Some(()), "drawn"));
            assert_eq!(found[0], expected, "{limit}");
        }
    }

    #[test]
    fn the_nearer_part_hides_the_other_one() {
        let (own, near) = (part(Family::Film, 0), part(Family::Film, 1));
        let depth = [EMPTY, EMPTY, 40, 40, 40, 40, 40, 40];
        let Some(known) = album(&[(own, Format::Colours, [0; 2], &PICTURE), (near, Format::Depth, [0; 2], &depth)])
        else {
            return;
        };
        let solid = Solid {
            alpha:  255,
            bias:   1,
            colour: own,
            depth:  near,
            dim:    255,
            far:    0,
            place:  [100, 50],
            wet:    None,
        };
        let draw = |far: i16| {
            red(|strip| {
                assert_eq!(strip.solid(&solid, &known), Some(()), "the first one");
                let second = Solid { dim: 102, far, ..solid };
                assert_eq!(strip.solid(&second, &known), Some(()), "the second one");
            })
        };
        assert_eq!(draw(-10)[0], [80, 20, 20, 80], "it is nearer, and the empty point is drawn, too");
        assert_eq!(draw(10)[0], [200, 50, 50, 80], "it is behind");
    }

    #[test]
    fn exact_colours_stay_and_others_get_a_pattern() {
        let (mut dots, mut depth) = ([[0; 4]; 64], [0; 64]);
        let area = Window { from: [0; 2], size: [8, 8] };
        let mut strip = Strip::new(area, &mut dots, &mut depth);
        strip.fill(area, [0xFF, 0x82, 0x08]);
        assert!(strip.points().all(|point| point == 0xFC01), "an exact one");
        strip.fill(area, [12, 0, 0]);
        let count = strip.points().filter(|&point| point == 0x1000).count();
        let rest = strip.points().filter(|&point| point == 0x0800).count();
        assert_eq!(count.strict_add(rest), 64, "the two neighbours");
        assert!((25..40).contains(&count), "about half of them: {count}");
    }

    #[test]
    fn the_glow_ends_before_the_edges() {
        let at = |from: [u16; 2]| {
            let (mut dots, mut depth) = ([[0; 4]; 1], [0; 1]);
            let area = Window { from, size: [1, 1] };
            Strip::new(area, &mut dots, &mut depth).glow(Glow { middle: 240, tint: Tint::Hot }, area);
            dots
        };
        for place in [[0, 150], [479, 150], [240, 0], [240, 319], [24, 24]] {
            assert_eq!(at(place), [[16, 11, 8, 255]], "{place:?}");
        }
        assert_eq!(at([240, 150]), [[18, 25, 34, 255]], "its middle");
    }
}
