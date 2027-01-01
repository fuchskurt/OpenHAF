//! Drawing of the layers into a strip of the display with points of ARGB8888.
//!
//! The DMA2D of a board can take over [`Strip::glow`], [`Strip::layer`] and the
//! lower part of [`Strip::body`], everything else is made by the processor.
//! Nothing is inlined into another crate, so that it has the optimisation of
//! this one.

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
use core::{array, ops::Range};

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
/// Points of a picture up to which a table of its colours takes longer than
/// they do.
const FEW: u32 = 500;
/// Steps of a byte of a veil in which a point appears.
const SOFT: u8 = 3;

/// First point that hides everything below it.
const WHOLE: u32 = 0xFF00_0000;

/// Half of a step of both bytes of a pair in 1/256.
const HALF: u32 = 0x0080_0080;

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

/// Lines of the map of the glow. Above and below them it has its first colour.
pub const LINES: Range<u16> = DARK..HEIGHT.strict_sub(DARK);

/// Table without a colour.
const EMPTY_TABLE: Table = [[0; 4]; 256];

/// Point as blue, green, red and alpha.
pub type Dot = [u8; 4];

/// Map of the glow: the number of the colour of each point in its lines, in the
/// order of the scan.
pub type Map = [[u8; LINES.end.strict_sub(LINES.start).saturating_cast()]; WIDTH.saturating_cast()];

/// Colours, already multiplied with their alpha.
pub type Table = [Dot; 256];

/// Channels of RGB565 with 5 and with 6 bits for each byte of a colour.
type Steps = [[u8; 256]; 2];

/// Channels of RGB565 for each place of the pattern, first by the column of the
/// display and then by its line. An exact step has no rest, so that no pattern
/// changes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Shades([[Steps; 8]; 8]);

impl Shades {
    /// Calculate them in a memory that has others or only zeros.
    #[inline(never)]
    pub fn fill(&mut self) {
        for (column, lines) in self.0.iter_mut().enumerate() {
            for (steps_of, order) in lines.iter_mut().zip(BAYER) {
                *steps_of = steps(order, column);
            }
        }
    }

    /// Calculate new ones.
    #[inline]
    #[must_use = "the shades are only made"]
    pub fn new() -> Self { Self(array::from_fn(|column| BAYER.map(|order| steps(order, column)))) }
}

impl Default for Shades {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Columns of two pictures. All rows are in them, so that none is looked for in
/// vain.
type Copies = [[u8; 256]; 2];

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
        let mut table = EMPTY_TABLE;
        let points = colour(&mut table, &picture, [own.alpha, u8::MAX], Limit::Alpha)?;
        let veil = Mesh::new(own.veil, album);
        let soft = i32::from(own.feather.max(1)).saturating_mul(16);
        let mut covers = [0; HEIGHT.saturating_cast()];
        self.columns(home(&picture), whole(&picture), |column| {
            let source = line(points, &picture, column.from, column.line).unwrap_or_default();
            let Some(arc) = own.edge.arc(column.x) else { return };
            // The first line that is drawn, and the first one that is whole.
            let front = own.edge.down().saturating_add(arc);
            let [begin, all] = [front.saturating_sub(15), front.saturating_add(soft).saturating_sub(16)].map(|place| {
                place.saturating_add(15).wrapping_shr(4).saturating_sub(column.y).saturating_cast::<usize>()
            });
            let stop = own.end.and_then(|end| Some(end.down().saturating_add(end.arc(column.x)?)));
            let end = stop.map_or(usize::MAX, |place| {
                place.saturating_add(15).wrapping_shr(4).saturating_sub(column.y).saturating_cast()
            });
            let last = end.min(source.len()).min(column.dots.len());
            let lead = all.saturating_sub(begin);
            let (Some(dots), Some(bytes)) = (column.dots.get_mut(begin..last), source.get(begin..last)) else { return };
            let first = column.y.saturating_add(begin.saturating_cast());
            let Some(hidden) = covers.get_mut(..dots.len().min(bytes.len())) else { return };
            let is_open = !veil.column(column.x, first, hidden);
            for (((dot, &byte), y), &part) in dots.iter_mut().zip(bytes).zip(first..).zip(&*hidden).take(lead) {
                // 16 parts of a point.
                let depth = y.saturating_mul(16).saturating_add(16).saturating_sub(front);
                let cover = depth.saturating_mul(FULL).checked_div(soft).unwrap_or(FULL).min(FULL).saturating_cast();
                over_part(dot, look(&table, byte), if is_open { cover } else { scale(cover, part) });
            }
            let (Some(rest), Some(left)) = (dots.get_mut(lead..), bytes.get(lead..)) else { return };
            if is_open {
                lay(rest, left, &table);
            } else {
                hint(rest, left, &table, hidden.get(lead..).unwrap_or_default());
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
        let mut table = EMPTY_TABLE;
        let points = colour(&mut table, &picture, [own.alpha, u8::MAX], Limit::Alpha)?;
        let most = own.limit.saturating_add(SOFT);
        self.columns(own.place, whole(&picture), |column| {
            let source = line(points, &picture, column.from, column.line).unwrap_or_default();
            let places = line(order.bytes, &order, column.from, column.line).unwrap_or_default();
            for ((dot, &byte), &place) in column.dots.iter_mut().zip(source).zip(places) {
                if place < most {
                    over_part(dot, look(&table, byte), before(own.limit, place));
                }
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

    /// Forget all depths.
    #[inline]
    pub fn forget(&mut self) { self.depth.fill(EMPTY); }

    /// Draw the background of an `area`, and forget all depths.
    #[inline(never)]
    pub fn glow(&mut self, own: Glow, area: Window) {
        self.forget();
        self.shine(own, area, |_, place| place);
    }

    /// Draw a picture that is not scaled.
    #[inline(never)]
    pub fn layer(&mut self, own: &Layer, album: &Album<'_>) -> Option<()> {
        let picture = album.find(own.part)?;
        let window = own.window.unwrap_or_else(|| whole(&picture));
        let frame = i32::from(own.frame);
        if let (Paint::Ink(ink), Format::Mask) = (own.paint, picture.entry.format) {
            let (table, points_of) = (shaded(ink, own.alpha), nth(picture.bytes, &picture, frame)?);
            let [width, height] = [picture.entry.width, picture.entry.height];
            self.columns(own.place, window, |column| {
                grain(column.dots, pairs_of(points_of, height, width, column.from), column.line, &table);
            });
            return Some(());
        }
        let is_plain = own.paint == Paint::Own(u8::MAX) && own.alpha == u8::MAX;
        if is_plain && self.seen(own.place, window.size) < FEW && picture.entry.format == Format::Colours {
            let length = usize::from(picture.entry.colours).checked_mul(4)?;
            let (colours, points) = picture.bytes.split_at_checked(length)?;
            let (known, points_of) = (colours.as_chunks::<4>().0, nth(points, &picture, frame)?);
            self.columns(own.place, window, |column| {
                let source = line(points_of, &picture, column.from, column.line).unwrap_or_default();
                for (dot, &byte) in column.dots.iter_mut().zip(source) {
                    let [blue, green, red, alpha] = known.get(usize::from(byte)).copied().unwrap_or_default();
                    let [low, high, top, _] = faded([blue, green, red, 0], alpha);
                    over(dot, [low, high, top, alpha]);
                }
            });
            return Some(());
        }
        let mut table = EMPTY_TABLE;
        let points = match own.paint {
            Paint::Ink(ink) => {
                inked(&mut table, ink, own.alpha);
                picture.bytes
            },
            Paint::Own(dim) => colour(&mut table, &picture, [own.alpha, dim], Limit::None)?,
        };
        let points_of = nth(points, &picture, frame)?;
        let is_light = picture.entry.format == Format::Light;
        self.columns(own.place, window, |column| {
            let source = line(points_of, &picture, column.from, column.line).unwrap_or_default();
            if is_light {
                column.dots.iter_mut().zip(source).for_each(|(dot, &byte)| add(dot, look(&table, byte)));
            } else {
                lay(column.dots, source, &table);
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
            merge(into, sides, share);
            let skipped = column.y.saturating_sub(first.into()).saturating_cast::<usize>();
            for (dot, &(row, down, part_of)) in column.dots.iter_mut().zip(rows.get(skipped..).unwrap_or_default()) {
                let Some(&[upper, lower]) = mixed.get(usize::from(row)..).and_then(<[_]>::first_chunk) else { break };
                let (rest, part) = (16_u32.wrapping_sub(down.into()), u32::from(down));
                let sum = |one: u32, other: u32| one.wrapping_mul(rest).wrapping_add(other.wrapping_mul(part));
                let low = sum(upper[0], lower[0]).wrapping_shr(8) & PAIR;
                let high = sum(upper[1], lower[1]).wrapping_shr(8) & PAIR;
                let all = if part_of == u8::MAX { cover } else { scale(cover, part_of) };
                put(dot, u32::from_le_bytes(joined([low, high])), all);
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
                put(dot, mean(dots, row), scale(cover, end));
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

    /// Draw a mask with 4 bits of coverage for each point in one colour.
    #[inline(never)]
    pub fn mask(&mut self, place: [i16; 2], size: [u8; 2], points: &[u8], ink: [u8; 3], alpha: u8) {
        let table = shaded(ink, alpha);
        let [width, height] = size.map(u16::from);
        self.columns(place, Window { from: [0; 2], size: [width, height] }, |column| {
            grain(column.dots, pairs_of(points, height, width, column.from), column.line, &table);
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
        // Each row of the display has its row of the picture, and none beside
        // it.
        let first = i32::from(self.area.from[1]).max(place[1].into());
        let mut rows = [u16::MAX; HEIGHT.saturating_cast()];
        for (into, y) in rows.iter_mut().zip(first..).take(size[1].into()) {
            let below = y.saturating_mul(16).saturating_add(8).saturating_sub(own.edge.down());
            if (down.saturating_neg()..down).contains(&below) {
                let row = below.saturating_add(down).saturating_mul(height).checked_div(down.saturating_mul(2));
                *into = row.map_or(u16::MAX, i32::saturating_cast);
            }
        }
        // White and black with the strength of each byte.
        let light = |byte: u8| if byte > 7 { [u8::MAX; 4] } else { [0, 0, 0, u8::MAX] };
        let table: [Dot; 16] = array::from_fn(|number| {
            let byte = number.saturating_cast::<u8>();
            faded(light(byte), scale(byte.abs_diff(7).saturating_mul(36), own.alpha))
        });
        let mut covers = [0; HEIGHT.saturating_cast()];
        let mut plain = [7; HEIGHT.saturating_cast()];
        self.columns(place, Window { from: [0; 2], size }, |column| {
            let inside = column.x.saturating_mul(16).saturating_add(8).saturating_sub(own.edge.across());
            let Some(from) = inside.saturating_add(across).saturating_mul(width).checked_div(across.saturating_mul(2))
            else {
                return;
            };
            let bytes = pairs_of(points, picture.entry.height, picture.entry.width, from);
            let Some(cover) = covers.get_mut(..column.dots.len()) else { return };
            let is_hidden =
                veil.column(column.x, column.y, cover) | Inner::new(own.rim, column.x).hide(column.y, cover);
            for (two, &pair) in plain.as_chunks_mut::<2>().0.iter_mut().zip(bytes) {
                *two = [pair & 0x0F, pair.wrapping_shr(4)];
            }
            for ((dot, &row), &part) in column.dots.iter_mut().zip(&rows).zip(&*cover) {
                let byte = plain.get(usize::from(row)).copied().unwrap_or(7);
                if byte == 7 {
                    continue;
                }
                if is_hidden && part < u8::MAX {
                    let strength = byte.abs_diff(7).saturating_mul(36);
                    over_part(dot, light(byte), scale(strength, scale(own.alpha, part)));
                } else {
                    over(dot, table.get(usize::from(byte)).copied().unwrap_or_default());
                }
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
        let mut table = EMPTY_TABLE;
        let points = colour(&mut table, &picture, [own.alpha, own.dim], Limit::Alpha)?;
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
        // Mixtures of two columns, with an empty row above and below them. With
        // this length no row is looked for in vain.
        let mut mixed = [[0_u32; 2]; 512];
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
            let used = below.partition_point(|&(row, _)| usize::from(row) <= end);
            let dots = column.dots.iter_mut().skip(clear);
            for (dot, &(row, down)) in dots.zip(below.get(clear..used).unwrap_or_default()) {
                let of = |number: u16| mixed.get(usize::from(number & 511)).copied().unwrap_or_default();
                let (upper, lower) = (of(row), of(row.wrapping_add(1)));
                let (rest, part) = (16_u32.wrapping_sub(down.into()), u32::from(down));
                let sum = |one: u32, other: u32| one.wrapping_mul(rest).wrapping_add(other.wrapping_mul(part));
                let low = sum(upper[0], lower[0]).wrapping_shr(8) & PAIR;
                over(dot, (low | sum(upper[1], lower[1]) & !PAIR).to_le_bytes());
            }
        });
        Some(())
    }

    /// Get the number of the points of an area that are in the strip.
    fn seen(&self, place: [i16; 2], size: [u16; 2]) -> u32 {
        let sides = place.into_iter().zip(size).zip(self.area.from.into_iter().zip(self.area.size));
        let lengths = sides.map(|((first, length), (from, count))| {
            let begin = i32::from(first).max(from.into());
            let end = i32::from(first).saturating_add(length.into()).min(i32::from(from).saturating_add(count.into()));
            end.saturating_sub(begin).saturating_cast::<u32>()
        });
        lengths.fold(1, u32::saturating_mul)
    }

    /// Draw the glow of an `area`. The display has its points at other places,
    /// which `place` gets for a direction.
    fn shine<F>(&mut self, own: Glow, area: Window, place: F)
    where
        F: Fn(usize, i32) -> i32,
    {
        let table = colours(own.tint);
        let part = Window { from: [0; 2], size: area.size };
        let first = i32::from(self.area.from[1]);
        let mut rows = [0; HEIGHT.saturating_cast()];
        for (into, y) in rows.iter_mut().zip(first..).take(self.area.size[1].into()) {
            *into = weight(place(1, y), LEVEL, HEIGHT, REACH[1]);
        }
        self.columns(area.from.map(u16::saturating_cast), part, |column| {
            let most = u32::from(weight(place(0, column.x), own.middle, WIDTH, REACH[0]));
            let skipped = column.y.saturating_sub(first).saturating_cast::<usize>();
            if most == 0 {
                column.dots.fill(look(&table, 0));
                return;
            }
            for (dot, &row) in column.dots.iter_mut().zip(rows.iter().skip(skipped)) {
                // It is `scale(most, row)`.
                let sum = most.wrapping_mul(row.into()).wrapping_add(128);
                let share = sum.wrapping_add(sum.wrapping_shr(8)).wrapping_shr(8);
                *dot = look(&table, share.wrapping_cast());
            }
        });
    }

    /// Put the points of a line of the memory, which is a column of the
    /// display, `into` a picture of RGB565, as [`Self::points`] does.
    #[inline(never)]
    pub fn show(&self, line: usize, shades: &Shades, into: &mut [u16]) {
        let ([left, top], [width, height]) = (self.area.from, self.area.size);
        let x = usize::from(left).saturating_add(width.into()).saturating_sub(line.saturating_add(1));
        // nonzero: a maximum of 1.
        let own = self.dots.chunks_exact(usize::from(height).max(1)).nth(line).unwrap_or_default();
        let Some(steps) = shades.0.get(x & 7) else { return };
        let some = |points: &mut [u16], dots: &[Dot], lines: &[Steps]| {
            for ((point, &dot), line_of) in points.iter_mut().zip(dots).zip(lines) {
                *point = shown(dot, line_of);
            }
        };
        // The pattern begins anew with each line that is a multiple of 8.
        let phase = usize::from(top) & 7;
        let count = own.len().min(into.len());
        let (Some(from), Some(to)) = (own.get(..count), into.get_mut(..count)) else { return };
        let lead = (8_usize.wrapping_sub(phase) & 7).min(count);
        let (first, dots) = from.split_at_checked(lead).unwrap_or_default();
        let (begin, points) = to.split_at_mut_checked(lead).unwrap_or_default();
        some(begin, first, steps.get(phase..).unwrap_or_default());
        let ((eights, rest), (targets, end)) = (dots.as_chunks::<8>(), points.as_chunks_mut::<8>());
        // Much of a page is the background, whose next points are the same.
        let mut plain = ([0; 4], [0; 8]);
        some(&mut plain.1, &[plain.0; 8], steps);
        for (target, eight) in targets.iter_mut().zip(eights) {
            if let Some(dot) = only(eight) {
                if dot != plain.0 {
                    plain.0 = dot;
                    some(&mut plain.1, eight, steps);
                }
                *target = plain.1;
            } else {
                some(target, eight, steps);
            }
        }
        some(end, rest, steps);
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
        let mut table = EMPTY_TABLE;
        let points = colour(&mut table, &picture, [own.alpha, own.dim], Limit::Alpha)?;
        // The distances for all depths.
        let steps: [u8; 256] = array::from_fn(|far| {
            let shifted = far.saturating_cast::<i16>().saturating_add(own.far).clamp(0, 254).saturating_cast();
            if far == usize::from(EMPTY) { EMPTY } else { shifted }
        });
        // The largest distance that is still drawn for all nearest ones.
        let limits: [u8; 256] = array::from_fn(|near| {
            let most = near.saturating_cast::<u8>().saturating_add(own.bias);
            if near == usize::from(EMPTY) { EMPTY } else { most.min(254) }
        });
        let is_behind = own.bias == u8::MAX;
        self.columns(own.place, whole(&picture), |column| {
            let source = line(points, &picture, column.from, column.line).unwrap_or_default();
            // No moving part ends at the edge of the display.
            let fading =
                i32::from(WIDTH).saturating_sub(column.x).saturating_mul(255).wrapping_div(FADE).clamp(0_i32, FULL);
            if is_behind && own.wet.is_none() && fading == FULL {
                // Its depth does not count.
                lay(column.dots, source, &table);
                return;
            }
            let depth = line(depths.bytes, &depths, column.from, column.line).unwrap_or_default();
            let below = column.depth.iter_mut().zip(column.dots);
            let points_of = below.zip(source.iter().zip(depth));
            if !is_behind && own.wet.is_none() && fading == FULL {
                for ((near, dot), (&byte, &far)) in points_of {
                    let plain = look(&table, byte);
                    let distance = steps.get(usize::from(far)).copied().unwrap_or(EMPTY);
                    let most = limits.get(usize::from(*near)).copied().unwrap_or(EMPTY);
                    if plain == [0; 4] || distance > most {
                        continue;
                    }
                    over(dot, plain);
                    if plain[3] > 127 {
                        *near = distance.min(*near);
                    }
                }
                return;
            }
            for (((near, dot), (&byte, &far)), row) in points_of.zip(column.line..) {
                let plain = look(&table, byte);
                if plain == [0; 4] {
                    continue;
                }
                let distance = steps.get(usize::from(far)).copied().unwrap_or(EMPTY);
                let is_near =
                    is_behind || distance != EMPTY && distance <= near.saturating_add(own.bias) || distance == *near;
                let is_wet = own.wet.is_none_or(|plane| {
                    let level =
                        row.saturating_mul(16).saturating_add(i32::from(plane.depth).saturating_mul(far.into()));
                    far != EMPTY && level >= plane.edge.into()
                });
                if !is_near || !is_wet {
                    continue;
                }
                let above = if fading == FULL { plain } else { faded(plain, fading.saturating_cast()) };
                over(dot, above);
                let [.., alpha] = above;
                if alpha > 127 && !is_behind {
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
        // Of a sum the highest 8 of 32 bits are its opacity in 1/256. The
        // largest one has room for its half step.
        let strength = parts(own.alpha).saturating_mul(515).wrapping_shr(3);
        let mut table = EMPTY_TABLE;
        for (into, share) in table.iter_mut().zip(0_u32..).take(usize::from(own.alpha).saturating_add(2)) {
            let [red, green, blue] = STEAM;
            let [low, high] = pairs([blue, green, red, u8::MAX]);
            *into = whole_of([low, high].map(|pair| pair.wrapping_mul(share).wrapping_add(HALF))).to_le_bytes();
        }
        let frames = own.frames.map(|frame| nth(picture.bytes, &picture, frame.into()).unwrap_or_default());
        let shares = [u8::MAX.saturating_sub(own.share), own.share].map(u32::from);
        let size = [picture.entry.width, picture.entry.height].map(|length| length.saturating_mul(2));
        let last = i32::from(picture.entry.width).saturating_sub(1);
        // Two columns of the mixture of both pictures, and the place of the
        // left one.
        let mut mixed = [[0_u32; HEIGHT.wrapping_div(2).strict_add(2).saturating_cast()]; 2];
        let mut sides = mixed.each_mut();
        let mut held = None;
        self.columns(own.place, Window { from: [0; 2], size }, |column| {
            // Each row and each column of the picture are two of the display.
            let (left, skipped) = (column.from.wrapping_shr(1), column.line.wrapping_shr(1));
            let count = column.dots.len().wrapping_shr(1).saturating_add(2);
            let mix = |into: &mut [u32], from: i32| {
                // The column behind the last one is the last one.
                let [one, next] =
                    frames.map(|points| line(points, &picture, from.min(last), skipped).unwrap_or_default());
                let rows = one.len().min(count);
                let all = into.get_mut(..count).unwrap_or_default();
                let (used, below) = all.split_at_mut_checked(rows).unwrap_or_default();
                for ((sum, &first), &second) in used.iter_mut().zip(one).zip(next) {
                    *sum = u32::from(first)
                        .wrapping_mul(shares[0])
                        .wrapping_add(u32::from(second).wrapping_mul(shares[1]));
                }
                below.fill(0);
            };
            if held != Some(left) {
                if held == Some(left.saturating_add(1)) {
                    sides.reverse();
                } else {
                    let [_, far] = sides.each_mut();
                    mix(*far, left.saturating_add(1));
                }
                let [near, _] = sides.each_mut();
                mix(*near, left);
                held = Some(left);
            }
            let [near, far] = sides.each_ref();
            let other = if column.from & 1_i32 == 1_i32 { far } else { near };
            let mut sums = near.iter().zip(other.iter()).map(|(&one, &next)| one.wrapping_add(next));
            let put = |dot: &mut Dot, sum: u32| {
                let share = sum.wrapping_mul(strength).wrapping_add(0x80_0000).wrapping_shr(24);
                if share > 0 {
                    let rest = 256_u32.wrapping_sub(share);
                    let below = pairs(*dot).map(|pair| pair.wrapping_mul(rest).wrapping_add(HALF));
                    let above = u32::from_le_bytes(look(&table, share.wrapping_cast()));
                    let (blended, is_whole) = whole_of(below).overflowing_add(above);
                    // Both halves can round up to an alpha of 256.
                    *dot = if is_whole { blended | WHOLE } else { blended }.to_le_bytes();
                }
            };
            let mut upper = sums.next().unwrap_or_default();
            let (lead, dots) =
                column.dots.split_at_mut_checked(usize::from(column.line & 1_i32 == 1_i32)).unwrap_or_default();
            if let Some(dot) = lead.first_mut() {
                let lower = sums.next().unwrap_or_default();
                put(dot, upper.wrapping_add(lower));
                upper = lower;
            }
            let (twos, end) = dots.as_chunks_mut::<2>();
            for (&mut [ref mut first, ref mut second], lower) in twos.iter_mut().zip(sums.by_ref()) {
                // Most of it is clear.
                if upper | lower > 0 {
                    put(first, upper.wrapping_mul(2));
                    put(second, upper.wrapping_add(lower));
                }
                upper = lower;
            }
            if let Some(dot) = end.first_mut() {
                put(dot, upper.wrapping_mul(2));
            }
        });
        Some(())
    }

    /// Draw the surface of a liquid.
    #[inline(never)]
    pub fn surface(&mut self, own: &Surface, album: &Album<'_>) -> Option<()> {
        let mut tables = [EMPTY_TABLE; 2];
        let [low, high] = tables.each_mut();
        let [lower, higher] = own.pictures;
        let one = Sampler::new(lower, own.edge, album, low)?;
        let next = Sampler::new(higher, own.edge, album, high)?;
        let veil = Mesh::new(own.veil, album);
        let (place, size) = own.edge.frame(own.above, own.below);
        let [above, below, soft] =
            [own.above, own.below, own.feather.max(1)].map(|length| i32::from(length).saturating_mul(16));
        let first = i32::from(self.area.from[1]).max(place[1].into());
        let middle = own.edge.down().saturating_sub(8);
        let mut mixed = [Mixture::NONE; HEIGHT.saturating_cast()];
        for (into, y) in mixed.iter_mut().zip(first..).take(size[1].into()) {
            let mixture = Mixture::new([one.row(y), next.row(y)], own.share);
            *into = if own.is_quick { mixture.near() } else { mixture };
        }
        let mut covers = [0; HEIGHT.saturating_cast()];
        let mut blended = [[0; 4]; HEIGHT.saturating_cast()];
        let mut copies = [[0; 256]; 2];
        self.columns(place, Window { from: [0; 2], size }, |column| {
            let Some(arc) = own.edge.arc(column.x) else { return };
            // Where the surface begins, where nothing fades, and where it ends.
            let most = column.dots.len();
            let row = |down: i32| {
                let line_of = down.saturating_add(middle).saturating_add(15).wrapping_shr(4);
                line_of.saturating_sub(column.y).saturating_cast::<usize>().min(most)
            };
            let back = arc.saturating_neg();
            let begin = row(back.saturating_sub(above.max(1_i32)).saturating_add(1_i32));
            let end = row(arc.saturating_add(below).saturating_add(8));
            let whole = row(back).clamp(begin, end);
            let fading = row(arc.saturating_add(below).saturating_add(9).saturating_sub(soft)).clamp(whole, end);
            let (Some(into), Some(rows)) = (blended.get_mut(begin..end), mixed.get(begin..end)) else { return };
            let sides = [&one, &next].map(|sampler| (sampler.column(column.x), sampler.table));
            if own.is_quick {
                stir_near(into, sides, rows, &mut copies);
            } else {
                stir(into, sides, rows, &mut copies);
            }
            let Some(cover) = covers.get_mut(begin..end) else { return };
            let start = column.y.saturating_add(begin.saturating_cast());
            let is_hidden = veil.column(column.x, start, cover) | Inner::new(own.rim, column.x).hide(start, cover);
            // How much both edges leave of a line.
            let edge = |line_of: i32| {
                let down = line_of.saturating_mul(16).saturating_sub(middle);
                let rest = arc.saturating_add(below).saturating_add(8).saturating_sub(down);
                let of = |share: i32, all: i32| {
                    if share < all { share.saturating_mul(FULL).checked_div(all).unwrap_or(0_i32) } else { FULL }
                };
                let behind = back.saturating_sub(down);
                let far = if behind > 0_i32 { of(above.saturating_sub(behind), above) } else { FULL };
                far.min(of(rest, soft)).saturating_cast()
            };
            let mut draw = |range: Range<usize>, has_edge: bool| {
                let source = blended
                    .get(range.clone())
                    .unwrap_or_default()
                    .iter()
                    .zip(covers.get(range.clone()).unwrap_or_default());
                let dots = column.dots.get_mut(range.clone()).unwrap_or_default().iter_mut();
                let lines = column.y.saturating_add(range.start.saturating_cast())..;
                if !has_edge && !is_hidden && own.alpha == u8::MAX {
                    dots.zip(source).for_each(|(dot, (&blend, _))| over(dot, blend));
                    return;
                }
                for ((dot, (&blend, &part)), y) in dots.zip(source).zip(lines) {
                    if !has_edge && part == u8::MAX && own.alpha == u8::MAX {
                        over(dot, blend);
                    } else if part > 0 {
                        let usual = if has_edge { scale(own.alpha, edge(y)) } else { own.alpha };
                        over_part(dot, blend, scale(usual, part));
                    } else {
                        // It is hidden.
                    }
                }
            };
            draw(begin..whole, true);
            draw(whole..fading, false);
            draw(fading..end, true);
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
    /// Get how much is drawn of the column `x` of the display from the line `y`
    /// on `into` bytes, 255 for all. Returns whether it hides something.
    fn column(&self, x: i32, y: i32, into: &mut [u8]) -> bool {
        into.fill(u8::MAX);
        let Some((veil, picture)) = self.own else { return false };
        let [left, top] = home(&picture).map(i32::from);
        let bytes = line(picture.bytes, &picture, x.saturating_sub(left), y.saturating_sub(top).max(0_i32));
        let skipped = top.saturating_sub(y).saturating_cast::<usize>();
        let covers = into.get_mut(skipped..).unwrap_or_default().iter_mut().zip(bytes.unwrap_or_default());
        for (cover, &byte) in covers {
            let below = before(veil.limit, byte);
            *cover = match veil.side {
                Side::Above => u8::MAX.saturating_sub(below),
                Side::Below => below,
            };
        }
        true
    }

    /// Find the bytes of a `veil`.
    fn new(veil: Option<Veil>, album: &Album<'flash>) -> Self {
        Self { own: veil.and_then(|own| Some((own, album.find(own.part)?))) }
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
    /// Take away what is outside from the line `y` of the display on, 255 for
    /// nothing. Returns whether there is a rim.
    fn hide(&self, y: i32, covers: &mut [u8]) -> bool {
        let (arc, middle) = match *self {
            Self::Between(arc, middle) => (arc, middle),
            Self::Nothing => {
                covers.fill(0);
                return true;
            },
            Self::Whole => return false,
        };
        for (cover, line_of) in covers.iter_mut().zip(y..) {
            let down = line_of.wrapping_mul(16).wrapping_add(8).wrapping_sub(middle).saturating_abs();
            let inside = arc.saturating_sub(down).saturating_add(8).saturating_mul(16).clamp(0_i32, FULL);
            if inside < FULL {
                *cover = scale(inside.saturating_cast(), *cover);
            }
        }
        true
    }

    /// Get the column `x` of a `rim`.
    fn new(rim: Option<Ellipse>, x: i32) -> Self {
        rim.map_or(Self::Whole, |own| own.arc(x).map_or(Self::Nothing, |arc| Self::Between(arc, own.down())))
    }
}

/// Most that a byte of a colour may have.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Limit {
    /// Its alpha, so that no sum is above 255.
    Alpha,
    /// Everything, for light that is added.
    None,
}

/// Two rows of a picture for a row of the display.
#[derive(Clone, Copy)]
struct Row {
    /// First one. No surface has more than 256 of them.
    first: u8,
    /// Share of the second one, 255 for all of it.
    share: u8,
}

/// What two pictures give for a row of the display: two rows of each.
#[derive(Clone, Copy)]
struct Mixture {
    /// First rows.
    firsts: [u8; 2],
    /// Shares of the rows of each picture, together 255.
    shares: [[u8; 2]; 2],
}

impl Mixture {
    /// Nothing.
    const NONE: Self = Self { firsts: [0; 2], shares: [[0; 2]; 2] };

    /// Get it with only the nearer row of each picture.
    fn near(self) -> Self {
        let mut own = self;
        for (first, shares) in own.firsts.iter_mut().zip(&mut own.shares) {
            let [one, next] = *shares;
            *first = first.saturating_add((next > one).into());
            *shares = [one.saturating_add(next), 0];
        }
        own
    }

    /// Get it with a `share` of the second picture, 255 for all of it.
    fn new([low, high]: [Row; 2], share: u8) -> Self {
        let split = |row: Row, all: u8| {
            let second = scale(row.share, all);
            [all.saturating_sub(second), second]
        };
        Self {
            firsts: [low.first, high.first],
            shares: [split(low, u8::MAX.saturating_sub(share)), split(high, share)],
        }
    }
}

/// Stored surface that is scaled to the edge of a level.
struct Sampler<'flash, 'table> {
    /// Edge of the level.
    edge:    Ellipse,
    /// Picture.
    picture: Picture<'flash>,
    /// Points.
    points:  &'flash [u8],
    /// Stored surface.
    stored:  Stored,
    /// Colours.
    table:   &'table Table,
}

impl<'flash, 'table> Sampler<'flash, 'table> {
    /// Get the column of the picture for the column `x` of the display.
    fn column(&self, x: i32) -> &'flash [u8] {
        let [own, to] = [self.stored.edge.axes[0], self.edge.axes[0]].map(i32::from);
        let distance = x.saturating_mul(16).saturating_add(8).saturating_sub(self.edge.across());
        let place = distance.saturating_mul(own).checked_div(to).unwrap_or_default();
        let left = place.saturating_add(self.stored.edge.across()).wrapping_shr(4);
        line(self.points, &self.picture, left.saturating_sub(self.picture.entry.x.into()), 0).unwrap_or_default()
    }

    /// Find the picture, whose colours go into a `table`.
    fn new(stored: Stored, edge: Ellipse, album: &Album<'flash>, table: &'table mut Table) -> Option<Self> {
        let picture = album.find(stored.part)?;
        let points = colour(table, &picture, [u8::MAX, u8::MAX], Limit::Alpha)?;
        Some(Self { edge, picture, points, stored, table })
    }

    /// Get the rows of the picture for the row `y` of the display. What is
    /// above and below the edge is not scaled.
    fn row(&self, y: i32) -> Row {
        let [own, to] = [self.stored.edge.axes[1], self.edge.axes[1]].map(i32::from);
        let most = i32::from(self.picture.entry.height).saturating_sub(1);
        let down = y.saturating_mul(16).saturating_add(8).saturating_sub(self.edge.down());
        let inside = down.clamp(to.saturating_neg(), to);
        let scaled = inside.saturating_mul(own).checked_div(to).unwrap_or_default();
        let place = scaled.saturating_add(down).saturating_sub(inside).saturating_add(self.stored.edge.down());
        let row = place.saturating_sub(i32::from(self.picture.entry.y).saturating_mul(16)).saturating_sub(8);
        let first = row.wrapping_shr(4).clamp(0_i32, most);
        if first == most {
            // The last one has none behind it.
            return Row { first: first.saturating_sub(1).saturating_cast(), share: u8::MAX };
        }
        Row { first: first.saturating_cast(), share: (row & 15).saturating_mul(17).saturating_cast() }
    }
}

impl Body {
    /// Get the part of a `window` in which it is a picture without an edge, and
    /// the rest of it above this part. `None` without such a part.
    #[inline]
    #[must_use = "the parts have to be drawn"]
    pub fn split(&self, window: Window) -> Option<(Window, Self)> {
        if self.veil.is_some() {
            return None;
        }
        let Ellipse { axes, middle } = self.edge;
        let [x0, y0] = window.from.map(i32::from);
        let [width, height] = window.size.map(i32::from);
        // Columns that the edge has.
        let ends =
            [i32::from(axes[0]).saturating_neg(), i32::from(axes[0])].map(|way| way.saturating_add(middle[0].into()));
        let left = ends[0].saturating_add(7).wrapping_shr(4).max(x0);
        let right = ends[1].saturating_add(8).wrapping_shr(4).min(x0.saturating_add(width));
        if right <= left {
            return None;
        }
        // The front is lowest in the column next to the middle.
        let low = i32::from(middle[0]).wrapping_shr(4).clamp(left, right.saturating_sub(1));
        let soft = i32::from(self.feather.max(1)).saturating_mul(16);
        let front = self.edge.down().saturating_add(self.edge.arc(low)?).saturating_add(1);
        let top = front.saturating_add(soft).wrapping_shr(4).max(y0);
        let below = self
            .end
            .map_or(i32::MAX, |end| end.down().saturating_add(end.axes[1].into()).saturating_add(15).wrapping_shr(4));
        let bottom = y0.saturating_add(height).min(below);
        let line = Ellipse { axes: [u16::MAX, 0], middle: [middle[0], top.saturating_mul(16).saturating_cast()] };
        (bottom > top).then(|| {
            let from = [left, top].map(i32::saturating_cast);
            let size = [right.saturating_sub(left), bottom.saturating_sub(top)].map(i32::saturating_cast);
            (Window { from, size }, Self { end: Some(line), ..*self })
        })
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
#[inline]
#[must_use = "the colours are only made"]
pub fn colours(tint: Tint) -> Table {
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
    let Some((first, rows)) = into.split_first_mut() else { return };
    *first = [0; 2];
    rows.get_mut(near.len().max(far.len())..).unwrap_or_default().fill([0; 2]);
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

/// Get the fixed place of a picture.
const fn home(picture: &Picture<'_>) -> [i16; 2] { [picture.entry.x, picture.entry.y] }

/// Fill the table of a picture with 8 bits of coverage in one colour.
fn inked(table: &mut Table, [red, green, blue]: [u8; 3], alpha: u8) {
    for (into, number) in table.iter_mut().zip(0..=u8::MAX) {
        *into = faded([blue, green, red, u8::MAX], scale(number, alpha));
    }
}

/// Get the point of two pairs.
const fn joined([low, high]: [u32; 2]) -> Dot { (low | high.wrapping_shl(8)).to_le_bytes() }

/// Draw points whose colours are in a table. Most of a picture is clear or
/// whole.
fn lay(dots: &mut [Dot], source: &[u8], table: &Table) {
    let has_clear = look(table, 0) == [0; 4];
    let count = dots.len().min(source.len());
    let (Some(into), Some(used)) = (dots.get_mut(..count), source.get(..count)) else { return };
    let ((fours, last), (bytes, rest)) = (into.as_chunks_mut::<4>(), used.as_chunks::<4>());
    for (four, own) in fours.iter_mut().zip(bytes) {
        if has_clear && *own == [0; 4] {
            continue;
        }
        for (dot, &byte) in four.iter_mut().zip(own) {
            over(dot, look(table, byte));
        }
    }
    for (dot, &byte) in last.iter_mut().zip(rest) {
        over(dot, look(table, byte));
    }
}

/// Mix a column of two pictures with their tables `into` colours, each of them
/// out of two rows of both.
#[inline(never)]
fn stir(into: &mut [Dot], columns: [(&[u8], &Table); 2], rows: &[Mixture], copies: &mut Copies) {
    let Some((begin, end)) = rows.first().zip(rows.last()) else { return };
    let used = begin.firsts.into_iter().zip(end.firsts);
    for ((copy, (bytes, _)), (first, last)) in copies.iter_mut().zip(columns).zip(used) {
        let range = usize::from(first)..usize::from(last).saturating_add(2);
        let (Some(to), Some(from)) = (copy.get_mut(range.clone()), bytes.get(range)) else { return };
        to.copy_from_slice(from);
    }
    let ([left, right], [(_, one), (_, next)]) = (copies.each_ref(), columns);
    for (dot, row) in into.iter_mut().zip(rows) {
        let of = |copy: &[u8; 256], table: &Table, place: u8| {
            look(table, copy.get(usize::from(place)).copied().unwrap_or_default())
        };
        let ([first, second], [[w, x], [y, z]]) = (row.firsts, row.shares);
        let (mut low, mut high) = (HALF, HALF);
        for (colour, share) in [
            (of(left, one, first), w),
            (of(left, one, first.wrapping_add(1)), x),
            (of(right, next, second), y),
            (of(right, next, second.wrapping_add(1)), z),
        ] {
            let [blue_red, green_alpha] = pairs(colour);
            low = low.wrapping_add(blue_red.wrapping_mul(share.into()));
            high = high.wrapping_add(green_alpha.wrapping_mul(share.into()));
        }
        *dot = whole_of([low, high].map(divided)).to_le_bytes();
    }
}

/// Mix a column as [`stir`] does, with one row of each picture.
#[inline(never)]
fn stir_near(into: &mut [Dot], columns: [(&[u8], &Table); 2], rows: &[Mixture], copies: &mut Copies) {
    let Some((begin, end)) = rows.first().zip(rows.last()) else { return };
    let used = begin.firsts.into_iter().zip(end.firsts);
    for ((copy, (bytes, _)), (first, last)) in copies.iter_mut().zip(columns).zip(used) {
        let range = first.into()..=last.into();
        let (Some(to), Some(from)) = (copy.get_mut(range.clone()), bytes.get(range)) else { return };
        to.copy_from_slice(from);
    }
    let ([left, right], [(_, one), (_, next)]) = (copies.each_ref(), columns);
    for (dot, row) in into.iter_mut().zip(rows) {
        let of = |copy: &[u8; 256], table: &Table, place: u8, share: u8| {
            let byte = copy.get(usize::from(place)).copied().unwrap_or_default();
            pairs(look(table, byte)).map(|pair| pair.wrapping_mul(share.into()))
        };
        let ([first, second], [[low, _], [high, _]]) = (row.firsts, row.shares);
        let ([b0, g0], [b1, g1]) = (of(left, one, first, low), of(right, next, second, high));
        let sums = [b0.wrapping_add(b1), g0.wrapping_add(g1)];
        *dot = whole_of(sums.map(|sum| divided(sum.wrapping_add(HALF)))).to_le_bytes();
    }
}

/// Draw points as [`lay`] does, each with a share of 255.
fn hint(dots: &mut [Dot], source: &[u8], table: &Table, covers: &[u8]) {
    for ((dot, &byte), &cover) in dots.iter_mut().zip(source).zip(covers) {
        if cover == u8::MAX {
            over(dot, look(table, byte));
        } else if cover > 0 {
            over_part(dot, look(table, byte), cover);
        } else {
            // It is hidden.
        }
    }
}

/// Draw points with 4 bits of coverage from a `row` on, whose colours are in a
/// table.
fn grain(dots: &mut [Dot], bytes: &[u8], row: i32, table: &[Dot; 16]) {
    let first = row.saturating_cast::<usize>();
    let used = bytes.get(first.wrapping_shr(1)..).unwrap_or_default();
    let of = |byte: u8| table.get(usize::from(byte & 0x0F)).copied().unwrap_or_default();
    let (lead, rest) = dots.split_at_mut_checked(first & 1).unwrap_or_default();
    for (dot, &pair) in lead.iter_mut().zip(used) {
        over(dot, of(pair.wrapping_shr(4)));
    }
    let (twos, last) = rest.as_chunks_mut::<2>();
    let mut left = used.iter().skip(first & 1);
    for (&mut [ref mut one, ref mut other], &pair) in twos.iter_mut().zip(left.by_ref()) {
        if pair > 0 {
            over(one, of(pair));
            over(other, of(pair.wrapping_shr(4)));
        }
    }
    for (dot, &pair) in last.iter_mut().zip(left) {
        over(dot, of(pair));
    }
}

/// Get the points of a picture from a `row` of a `column` on, `None` outside.
fn line<'flash>(points: &'flash [u8], picture: &Picture<'_>, column: i32, row: i32) -> Option<&'flash [u8]> {
    let [width, height] = [picture.entry.width, picture.entry.height].map(usize::from);
    let from = width.checked_sub(1)?.checked_sub(usize::try_from(column).ok()?)?;
    let own = points.get(from.checked_mul(height)?..)?.get(..height)?;
    own.get(usize::try_from(row).ok()?..)
}

/// Get a colour of a table.
fn look(table: &Table, byte: u8) -> Dot { table.get(usize::from(byte)).copied().unwrap_or_default() }

/// Draw the map of a glow with this `middle`.
#[inline(never)]
pub fn map(into: &mut Map, middle: u16) {
    let mut rows = [0; LINES.end.strict_sub(LINES.start).saturating_cast()];
    for (row, y) in rows.iter_mut().zip(i32::from(LINES.start)..) {
        *row = weight(y, LEVEL, HEIGHT, REACH[1]);
    }
    for (column, x) in into.iter_mut().zip((0_i32..WIDTH.into()).rev()) {
        let most = weight(x, middle, WIDTH, REACH[0]);
        for (byte, &row) in column.iter_mut().zip(&rows) {
            *byte = scale(most, row);
        }
    }
}

/// Mix two bytes, 255 for all of the second one.
fn mix(one: u8, next: u8, share: u8) -> u8 {
    scale(one, u8::MAX.saturating_sub(share)).saturating_add(scale(next, share))
}

/// Get the points of a picture of a loop behind the colours.
fn nth<'flash>(points: &'flash [u8], picture: &Picture<'_>, frame: i32) -> Option<&'flash [u8]> {
    let height =
        if picture.entry.format == Format::Mask { picture.entry.height.div_ceil(2) } else { picture.entry.height };
    let length = usize::from(height).checked_mul(picture.entry.width.into())?;
    points.get(length.checked_mul(usize::try_from(frame).ok()?)?..)?.get(..length)
}

/// Get the channels for a place of the pattern.
fn steps(order: [u8; 8], column: usize) -> Steps {
    let more = order.get(column).copied().map_or(0, u32::from).wrapping_mul(4).wrapping_add(2);
    [5_u32, 6].map(|bits| {
        array::from_fn(|value| {
            let exact = step(value.saturating_cast(), bits);
            exact.wrapping_add(more).wrapping_shr(8).saturating_cast()
        })
    })
}

/// Get both bytes of a pair of products with 255 parts in 1/256.
const fn divided(sum: u32) -> u32 { sum.wrapping_add(sum.wrapping_shr(8) & PAIR) }

/// Get what a colour that is multiplied with its alpha leaves of a point, in
/// 1/256.
fn left(dot: Dot, above: Dot) -> [u32; 2] {
    let [.., alpha] = above;
    let rest = u32::from(u8::MAX.wrapping_sub(alpha));
    pairs(dot).map(|pair| divided(pair.wrapping_mul(rest).wrapping_add(HALF)))
}

/// Draw a colour that is multiplied with its alpha over a point.
fn over(dot: &mut Dot, above: Dot) {
    let own = u32::from_le_bytes(above);
    if own >= WHOLE {
        *dot = own.to_le_bytes();
    } else if own > 0 {
        // No byte is above its alpha, so that no sum is above 255.
        *dot = whole_of(left(*dot, above)).wrapping_add(own).to_le_bytes();
    } else {
        // It is clear.
    }
}

/// Draw a share of 255 of a colour as [`over`] does.
fn over_part(dot: &mut Dot, above: Dot, share: u8) { over(dot, faded(above, share)); }

/// Draw a colour as [`over`] does, but with light whose bytes can be above its
/// alpha.
fn add(dot: &mut Dot, above: Dot) {
    let ([b0, g0], [b1, g1]) = (left(*dot, above).map(|pair| pair.wrapping_shr(8) & PAIR), pairs(above));
    *dot = joined([added(b0, b1), added(g0, g1)]);
}

/// Get the colour that all of these points have, `None` for several.
fn only(dots: &[Dot; 8]) -> Option<Dot> {
    let [first, .., last] = dots.map(u32::from_le_bytes);
    let is_plain = first == last && dots.iter().fold(0, |sum, &dot| sum | (u32::from_le_bytes(dot) ^ first)) == 0;
    is_plain.then_some(first.to_le_bytes())
}

/// Get the bytes of a `column` of a mask with 4 bits, none outside.
fn pairs_of(points: &[u8], height: u16, width: u16, column: i32) -> &[u8] {
    let bytes = usize::from(height.div_ceil(2));
    let from = i32::from(width).saturating_sub(1).saturating_sub(column);
    let start = usize::try_from(from).ok().and_then(|own| own.checked_mul(bytes));
    start.and_then(|own| points.get(own..own.checked_add(bytes)?)).unwrap_or_default()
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

/// Draw a point that is multiplied with its alpha over another one with a share
/// of 255.
fn put(dot: &mut Dot, point: u32, share: u8) {
    if point >= 0xFF00_0000 && share == u8::MAX {
        *dot = point.to_le_bytes();
    } else if point != 0 {
        let above = point.to_le_bytes();
        over(dot, if share == u8::MAX { above } else { faded(above, share) });
    } else {
        // Nothing is there.
    }
}

/// Get the mean of two rows of a column, rounded down, as that of two columns
/// is rounded up. A row outside of the group is empty.
#[inline]
fn mean(group: &[Dot], rows: [u16; 2]) -> u32 {
    let [one, next] = rows.map(|row| group.get(usize::from(row)).map_or(0, |&dot| u32::from_le_bytes(dot)));
    (one & next).wrapping_add(((one ^ next) & 0xFEFE_FEFE).wrapping_shr(1))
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
fn merge(into: &mut [[u32; 2]], [near, far]: [&[Dot]; 2], share: u32) {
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

/// Get a share of 255 in 1/256.
fn parts(share: u8) -> u32 { u32::from(share).wrapping_add(share.wrapping_shr(7).into()) }

/// Get the point of two pairs in 1/256.
const fn whole_of([low, high]: [u32; 2]) -> u32 { low.wrapping_shr(8) & PAIR | high & !PAIR }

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

/// Fill a table with the colours of a picture with this alpha and brightness,
/// and get its points behind them.
fn colour<'flash>(
    table: &mut Table,
    picture: &Picture<'flash>,
    [alpha, dim]: [u8; 2],
    limit: Limit,
) -> Option<&'flash [u8]> {
    let length = usize::from(picture.entry.colours).checked_mul(4)?;
    let (colours, points) = picture.bytes.split_at_checked(length)?;
    for (into, &[blue, green, red, own]) in table.iter_mut().zip(colours.as_chunks::<4>().0) {
        let share = if picture.entry.format == Format::Light { alpha } else { scale(own, alpha) };
        let [b1, g1, r1] =
            if dim == u8::MAX { [blue, green, red] } else { [blue, green, red].map(|part| scale(part, dim)) };
        let [.., last] = faded([0, 0, 0, own], alpha);
        let [low, high, top, _] = faded([b1, g1, r1, 0], share);
        *into = [low, high, top, last];
        if picture.entry.format == Format::Light && limit == Limit::Alpha {
            *into = [low.min(last), high.min(last), top.min(last), last];
        }
    }
    Some(points)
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

/// Get a byte of a colour in 1/256 of a step of 5 or 6 `bits`.
const fn step(value: u32, bits: u32) -> u32 {
    let cut = value.wrapping_shr(8_u32.saturating_sub(bits));
    let whole =
        cut.wrapping_shl(8_u32.saturating_sub(bits)) | cut.wrapping_shr(bits.saturating_mul(2).saturating_sub(8));
    if whole == value {
        return cut.wrapping_shl(8);
    }
    let most = 1_u32.wrapping_shl(bits).saturating_sub(1);
    value.saturating_mul(most).saturating_mul(257).saturating_add(128).wrapping_shr(8)
}

/// Get the colours of a mask with 4 bits of coverage.
fn shaded([red, green, blue]: [u8; 3], alpha: u8) -> [Dot; 16] {
    array::from_fn(|number| {
        let cover = number.saturating_cast::<u8>().saturating_mul(17);
        faded([blue, green, red, u8::MAX], scale(cover, alpha))
    })
}

/// Get the point of a line of the pattern as RGB565.
fn shown([blue, green, red, _]: Dot, line_of: &Steps) -> u16 {
    let [five, six] = line_of.each_ref();
    let of = |table: &[u8; 256], byte: u8| u16::from(table.get(usize::from(byte)).copied().unwrap_or_default());
    (of(five, red).wrapping_shl(6) | of(six, green)).wrapping_shl(5) | of(five, blue)
}

/// Get all of a picture.
const fn whole(picture: &Picture<'_>) -> Window {
    Window { from: [0; 2], size: [picture.entry.width, picture.entry.height] }
}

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
            Steam,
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
    fn steam_leaves_an_opaque_point_opaque() {
        let own = part(Family::Film, 0);
        for byte in 0..=u8::MAX {
            let Some(known) = album(&[(own, Format::Haze, [0; 2], &[byte; 8])]) else { return };
            for alpha in [70, 128, 140, 150, 255] {
                let steam = Steam { alpha, frames: [0; 2], part: own, place: [100, 50], share: 100 };
                let (mut dots, mut depth): ([Dot; 8], _) = ([[255; 4]; 8], [EMPTY; 8]);
                let drawn = Strip::new(AREA, &mut dots, &mut depth).steam(&steam, &known);
                assert_eq!(drawn, Some(()), "it is there");
                assert!(dots.iter().all(|dot| dot[3] == u8::MAX), "{byte} with {alpha}: {dots:?}");
            }
        }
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
        let body = Body { alpha: 255, edge: above, end: None, feather: 1, part: own, veil: None };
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
