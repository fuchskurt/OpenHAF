//! Registers of the DMA2D for the transfers of the surface. Each function sets
//! one of them while no other one runs.

use crate::board::memory::Half;
use ecam_pictures::{
    album::Album,
    canvas::{self, LINES, Map, WIDTH},
    index::Format,
    layer::{Body, Layer, Paint, Tint, Window},
    part::Part,
};
use ecam_screen::draw::boxes::points;
use embassy_stm32::pac::{
    self,
    dma2d::{
        regs::{Clut, Ocolr},
        vals::{Am, BgpfccrCm, FgpfccrCm, Mode, OpfccrCm},
    },
};

/// Bytes of a point in the strip.
pub const DOT: usize = size_of::<[u8; 4]>();

/// Points of a picture from which on the DMA2D is quicker than the processor.
const MANY: u32 = 1_000;

/// Colours of the DMA2D.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Colours {
    /// Those of a part, multiplied with this brightness and this opacity.
    Copy(Part, [u8; 2]),
    /// Those of a glow.
    Glow(Tint),
    /// Those of a part with this brightness.
    Part(Part, u8),
}

/// How the DMA2D draws a picture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shading {
    /// Over what is there.
    Blend,
    /// Instead of clear points, with colours that are multiplied with their
    /// alpha.
    Copy,
}

/// Blending of a picture into a strip.
pub struct Blend<'flash> {
    /// Opacity.
    alpha:   u8,
    /// Points of the strip before its first one.
    before:  usize,
    /// Colours of the picture.
    colours: &'flash [u8],
    /// Brightness.
    dim:     u8,
    /// Points between two lines of the strip.
    gap:     u16,
    /// Part with the picture.
    part:    Part,
    /// Points of the picture from the first one on.
    points:  &'flash [u8],
    /// How it is drawn.
    shading: Shading,
    /// Width and height.
    size:    [u16; 2],
    /// Points between two lines of the picture.
    skipped: u16,
}

impl<'flash> Blend<'flash> {
    /// Get the mode of its transfer.
    pub const fn mode(&self) -> Mode {
        match self.shading {
            Shading::Blend => Mode::MemoryToMemoryPfcBlending,
            Shading::Copy => Mode::MemoryToMemoryPfc,
        }
    }

    /// Get that of a picture into the strip of a `window`, `None` if the
    /// processor has to do it or is quicker.
    pub fn new(window: Window, own: &Layer, shading: Shading, album: &Album<'flash>) -> Option<Self> {
        let Paint::Own(dim) = own.paint else { return None };
        let picture = album.find(own.part)?;
        if picture.entry.format != Format::Colours {
            return None;
        }
        let whole = Window { from: [0; 2], size: [picture.entry.width, picture.entry.height] };
        let part = own.window.unwrap_or(whole);
        let clip = |index: usize| -> Option<[u16; 3]> {
            let (place, first) = (i32::from(*own.place.get(index)?), i32::from(*part.from.get(index)?));
            let (begin, count) = (i32::from(*window.from.get(index)?), i32::from(*window.size.get(index)?));
            let size = i32::from(*part.size.get(index)?);
            let from = place.max(begin);
            let length = place.saturating_add(size).min(begin.saturating_add(count)).saturating_sub(from);
            (length > 0_i32).then(|| {
                [from.saturating_sub(begin), from.saturating_sub(place).saturating_add(first), length]
                    .map(i32::saturating_cast)
            })
        };
        let ([left, column, columns], [top, line, lines]) = (clip(0)?, clip(1)?);
        if points(Window { from: [0; 2], size: [columns, lines] }) < MANY {
            return None;
        }
        let [width, height] = whole.size.map(usize::from);
        let colours = picture.bytes.get(..usize::from(picture.entry.colours).checked_mul(DOT)?)?;
        // A line of the memory is a column, and the rightmost one comes first.
        let skipped = width.checked_sub(usize::from(column).checked_add(columns.into())?)?;
        let frame = width.checked_mul(height)?.checked_mul(own.frame.into())?;
        let first = frame.checked_add(skipped.checked_mul(height)?)?.checked_add(line.into())?;
        let after = usize::from(window.size[0]).checked_sub(usize::from(left).checked_add(columns.into())?)?;
        Some(Self {
            alpha: own.alpha,
            before: after.checked_mul(window.size[1].into())?.checked_add(top.into())?,
            colours,
            dim,
            gap: window.size[1].checked_sub(lines)?,
            part: own.part,
            points: picture.bytes.get(colours.len().checked_add(first)?..)?,
            shading,
            size: [columns, lines],
            skipped: picture.entry.height.checked_sub(lines)?,
        })
    }

    /// Set it for the strip at `base`. The colours are set if they are not the
    /// `known` ones.
    pub fn set(&self, base: usize, known: &mut Option<Colours>) {
        let unit = pac::DMA2D;
        let scaled = |byte: u8, share: u8| {
            // nonzero: a constant.
            u16::from(byte).saturating_mul(share.into()).wrapping_div(255).saturating_cast::<u8>()
        };
        let wanted = Some(match self.shading {
            Shading::Blend => Colours::Part(self.part, self.dim),
            Shading::Copy => Colours::Copy(self.part, [self.dim, self.alpha]),
        });
        if *known != wanted {
            *known = wanted;
            for (number, &[blue, green, red, alpha]) in self.colours.as_chunks::<DOT>().0.iter().enumerate() {
                let (share, seen) = match self.shading {
                    Shading::Blend => (self.dim, alpha),
                    Shading::Copy => (scaled(self.dim, scaled(alpha, self.alpha)), scaled(alpha, self.alpha)),
                };
                let [b1, g1, r1] = if share == u8::MAX {
                    [blue, green, red]
                } else {
                    [blue, green, red].map(|own| scaled(own, share))
                };
                unit.fgclut(number).write_value(Clut(u32::from_le_bytes([b1, g1, r1, seen])));
            }
        }
        unit.fgpfccr().write(|format| {
            format.set_alpha(self.alpha);
            format.set_am(if self.shading == Shading::Copy { Am::NoModify } else { Am::Multiply });
            format.set_cm(FgpfccrCm::L8);
        });
        let target = base.saturating_add(self.before.saturating_mul(DOT)).saturating_cast::<u32>();
        unit.fgmar().write(|from| from.set_ma(self.points.as_ptr().expose_provenance().saturating_cast()));
        unit.fgor().write(|offset| offset.set_lo(self.skipped));
        unit.bgmar().write(|from| from.set_ma(target));
        unit.bgor().write(|offset| offset.set_lo(self.gap));
        unit.omar().write(|into| into.set_ma(target));
        unit.oor().write(|offset| offset.set_lo(self.gap));
        set_size(self.size);
    }
}

/// Get the points that two boxes have in common, `None` without one.
pub fn common(one: Window, other: Window) -> Option<Window> {
    let span = |index: usize| {
        let of = |own: Window| Some((*own.from.get(index)?, *own.size.get(index)?));
        let ((begin, count), (start, most)) = (of(one)?, of(other)?);
        let first = begin.max(start);
        let length = begin.saturating_add(count).min(start.saturating_add(most)).checked_sub(first)?;
        (length > 0).then_some((first, length))
    };
    let ((x, width), (y, height)) = (span(0)?, span(1)?);
    Some(Window { from: [x, y], size: [width, height] })
}

/// Get the `part` of the content of a glass as a picture, `None` if it is not
/// there.
pub fn cut(own: &Body, part: Window, album: &Album<'_>) -> Option<Layer> {
    let entry = album.find(own.part)?.entry;
    let home = [entry.x, entry.y].map(i16::saturating_cast);
    let whole = Window { from: home, size: [entry.width, entry.height] };
    let Window { from: [x, y], size } = common(part, whole)?;
    let from = [x.saturating_sub(home[0]), y.saturating_sub(home[1])];
    let place = [x, y].map(u16::saturating_cast);
    Some(Layer {
        alpha: own.alpha,
        frame: 0,
        paint: Paint::Own(u8::MAX),
        part: own.part,
        place,
        window: Some(Window { from, size }),
    })
}

/// Set the formats of the points.
pub fn formats() {
    pac::DMA2D.bgpfccr().write(|format| format.set_cm(BgpfccrCm::Argb8888));
    pac::DMA2D.opfccr().write(|format| format.set_cm(OpfccrCm::Argb8888));
}

/// Set the copy of a `window` of the picture `from` into the other one, `None`
/// outside of it.
pub fn set_copy(from: Half, window: Window) -> Option<()> {
    let ((source, gap), (target, _)) = (from.place(window)?, from.other().place(window)?);
    let unit = pac::DMA2D;
    unit.fgpfccr().write(|format| format.set_cm(FgpfccrCm::Rgb565));
    unit.fgmar().write(|own| own.set_ma(source.saturating_cast()));
    unit.fgor().write(|offset| offset.set_lo(gap));
    unit.omar().write(|own| own.set_ma(target.saturating_cast()));
    unit.oor().write(|offset| offset.set_lo(gap));
    set_size(window.size);
    Some(())
}

/// Set the first colour of a glow for a `part` of the strip of a `window` at
/// `base`.
pub fn set_fill(window: Window, part: Window, base: usize) -> Option<()> {
    let [red, green, blue] = Tint::BASE;
    set_target(window, part, base)?;
    pac::DMA2D.ocolr().write_value(Ocolr(u32::from_le_bytes([blue, green, red, u8::MAX])));
    Some(())
}

/// Set the colours of a glow.
pub fn set_colours(tint: Tint) {
    for (number, &colour) in canvas::colours(tint).iter().enumerate() {
        pac::DMA2D.fgclut(number).write_value(Clut(u32::from_le_bytes(colour)));
    }
}

/// Set the glow of a `part` of the strip of a `window` at `base`.
pub fn set_glow(window: Window, part: Window, map: &Map, base: usize) -> Option<()> {
    let ([left, top], [width, height]) = (part.from, part.size);
    let line = WIDTH.checked_sub(left.checked_add(width)?)?;
    let bytes = map.get(usize::from(line))?.get(usize::from(top.checked_sub(LINES.start)?)..)?;
    set_target(window, part, base)?;
    let unit = pac::DMA2D;
    unit.fgpfccr().write(|format| format.set_cm(FgpfccrCm::L8));
    unit.fgmar().write(|from| from.set_ma(bytes.as_ptr().expose_provenance().saturating_cast()));
    unit.fgor().write(|offset| offset.set_lo(LINES.end.saturating_sub(LINES.start).saturating_sub(height)));
    Some(())
}

/// Set the lines of the memory and the points in each of them, as a line of the
/// memory is a column.
fn set_size([width, height]: [u16; 2]) {
    pac::DMA2D.nlr().write(|size| {
        size.set_nl(width);
        size.set_pl(height);
    });
}

/// Set a `part` of the strip of a `window` at `base` as what is written. `None`
/// if it is not in it.
fn set_target(window: Window, part: Window, base: usize) -> Option<()> {
    let end = |own: Window| own.from[0].saturating_add(own.size[0]);
    let before = end(window).checked_sub(end(part))?;
    let high = window.size[1];
    let below = part.from[1].checked_sub(window.from[1])?;
    let first = usize::from(before).checked_mul(high.into())?.checked_add(below.into())?;
    let unit = pac::DMA2D;
    unit.omar().write(|into| into.set_ma(base.saturating_add(first.saturating_mul(DOT)).saturating_cast()));
    unit.oor().write(|offset| offset.set_lo(high.saturating_sub(part.size[1])));
    set_size(part.size);
    Some(())
}
