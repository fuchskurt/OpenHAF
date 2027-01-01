//! Drawing of the surface: only the boxes that changed, each in strips with
//! points of ARGB8888, which then become RGB565 with a pattern.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]
#![expect(unsafe_code, reason = "the cache of the strip has to be kept up")]

use crate::{
    board::{
        memory::{DOTS, Dots, Half},
        unit::Unit,
    },
    logic::boxes::{Boxes, points},
};
use core::sync::atomic::{AtomicBool, Ordering};
use cortex_m::peripheral::SCB;
use ecam_pictures::{
    album::Album,
    canvas::{Shades, Strip},
    index::Format,
    layer::{Layer, Paint, Window},
};
use ecam_screen::scene::{Scene, Shape};
use embassy_futures::yield_now;
use embassy_stm32::{
    Peri,
    pac::{
        self,
        dma2d::{
            regs::Clut,
            vals::{Am, BgpfccrCm, FgpfccrCm, Mode, OpfccrCm},
        },
    },
    peripherals::DMA2D,
};
use static_cell::ConstStaticCell;

/// Bytes of a point in the strip.
const DOT: usize = size_of::<[u8; 4]>();

/// Points of a picture from which on the DMA2D is quicker than the processor.
const MANY: u32 = 2_000;

/// Most shapes whose areas are kept.
const KEPT: usize = 512;

/// Areas of the shapes.
static AREAS: ConstStaticCell<[Option<Window>; KEPT]> = ConstStaticCell::new([None; KEPT]);

/// Depth of each point of the strip.
static DEPTH: ConstStaticCell<[u8; DOTS]> = ConstStaticCell::new([0; DOTS]);

/// Who has written the strip last.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Writer {
    /// Processor.
    Processor,
    /// DMA2D.
    Unit,
}

/// Painter.
pub struct Painter {
    /// Areas of the shapes of the scene that is drawn.
    areas:  &'static mut [Option<Window>; KEPT],
    /// Depth of each point of the strip.
    depth:  &'static mut [u8; DOTS],
    /// Strip.
    dots:   &'static mut Dots,
    /// Points of all masks.
    points: &'static [u8],
    /// Caches.
    scb:    SCB,
    /// Steps of the colours.
    shades: Shades,
    /// DMA2D.
    unit:   Unit,
}

impl Painter {
    /// Blend a picture into the strip of a `window`. Returns whether the DMA2D
    /// could do it.
    async fn blend(&mut self, window: Window, own: &Layer, album: &Album<'_>, writer: &mut Writer) -> bool {
        let base = self.dots.as_mut_ptr().expose_provenance();
        if set_layer(window, own, album, base).is_none() {
            return false;
        }
        if *writer == Writer::Processor {
            self.scb.clean_invalidate_dcache_by_address(base, bytes(window));
            *writer = Writer::Unit;
        }
        self.unit.run(Mode::MemoryToMemoryPfcBlending).await;
        true
    }

    /// Draw the `boxes` of a scene into a picture that the display does not
    /// show. Returns whether it is whole, as it is given up when `is_late`.
    pub async fn draw(
        &mut self,
        half: Half,
        scene: &Scene,
        boxes: &Boxes,
        album: Option<&Album<'_>>,
        is_late: &AtomicBool,
    ) -> bool {
        for (into, shape) in self.areas.iter_mut().zip(scene.shapes()) {
            *into = shape.bounds(album).map(Window::from);
        }
        for own in boxes.iter() {
            let Window { from: [left, top], size: [width, height] } = own;
            let most = DOTS.saturating_cast::<u16>().checked_div(height).unwrap_or(1).max(1);
            // nonzero: at least 1.
            for x in (left..left.saturating_add(width)).step_by(most.into()) {
                let columns = left.saturating_add(width).saturating_sub(x).min(most);
                self.part(half, Window { from: [x, top], size: [columns, height] }, scene, album).await;
                // The link goes on between two strips.
                yield_now().await;
                if is_late.load(Ordering::Relaxed) {
                    return false;
                }
            }
        }
        true
    }

    /// Create with the `memory` of the strip.
    pub fn new(unit: Peri<'static, DMA2D>, dots: &'static mut Dots, points: &'static [u8], scb: SCB) -> Self {
        Self {
            areas: AREAS.take(),
            depth: DEPTH.take(),
            dots,
            points,
            scb,
            shades: Shades::new(),
            unit: Unit::new(unit, formats),
        }
    }

    /// Draw a part that fits into the strip.
    async fn part(&mut self, half: Half, window: Window, scene: &Scene, album: Option<&Album<'_>>) {
        let mut writer = Writer::Processor;
        for (number, shape) in scene.shapes().iter().enumerate() {
            let area = self.areas.get(number).copied().flatten();
            if !area.is_some_and(|own| Boxes::do_overlap(own, window)) {
                continue;
            }
            if let (Shape::Layer(own), Some(open)) = (*shape, album)
                && self.blend(window, &own, open, &mut writer).await
            {
                continue;
            }
            self.take_back(&mut writer, window);
            let mut strip = Strip::new(window, self.dots, self.depth);
            let _is_missing = shape.draw(&mut strip, self.points, album);
        }
        self.take_back(&mut writer, window);
        let strip = Strip::new(window, self.dots, self.depth);
        half.write(window, |line, column| strip.show(line, &self.shades, column));
    }

    /// Let the processor see what the DMA2D has written.
    fn take_back(&mut self, writer: &mut Writer, window: Window) {
        if *writer == Writer::Unit {
            // SAFETY: the processor has written nothing since the cache was
            // cleaned, and nothing else is in its lines.
            unsafe { self.scb.invalidate_dcache_by_address(self.dots.as_ptr().addr(), bytes(window)) }
            *writer = Writer::Processor;
        }
    }
}

/// Get the bytes of a `window` in the strip.
fn bytes(window: Window) -> usize { points(window).saturating_cast::<usize>().saturating_mul(DOT) }

/// Get what differs between the scene before and the next one.
pub fn changes(before: &Scene, next: &Scene, album: Option<&Album<'_>>) -> Boxes {
    let (mut old, mut new) = (before.shapes(), next.shapes());
    while let (Some((one, rest)), Some((other, others))) = (old.split_first(), new.split_first())
        && one == other
    {
        (old, new) = (rest, others);
    }
    while let (Some((one, rest)), Some((other, others))) = (old.split_last(), new.split_last())
        && one == other
    {
        (old, new) = (rest, others);
    }
    let mut boxes = Boxes::default();
    let mut add = |shape: &Shape| shape.bounds(album).into_iter().for_each(|area| boxes.add(area.into()));
    if old.len() == new.len() {
        for (one, other) in old.iter().zip(new).filter(|&(one, other)| one != other) {
            add(one);
            add(other);
        }
    } else {
        old.iter().chain(new).for_each(add);
    }
    boxes
}

/// Set the formats of the points.
fn formats() {
    pac::DMA2D.bgpfccr().write(|format| format.set_cm(BgpfccrCm::Argb8888));
    pac::DMA2D.opfccr().write(|format| format.set_cm(OpfccrCm::Argb8888));
}

/// Set the blending of a picture into the strip at `base`, `None` if the
/// processor has to do it or is quicker.
fn set_layer(window: Window, own: &Layer, album: &Album<'_>, base: usize) -> Option<()> {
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
    let points_of = picture.bytes.get(colours.len().checked_add(first)?..)?;
    let high = usize::from(window.size[1]);
    let before = usize::from(window.size[0]).checked_sub(usize::from(left).checked_add(columns.into())?)?;
    let place = before.checked_mul(high)?.checked_add(top.into())?.checked_mul(DOT)?;
    let target = base.checked_add(place)?.saturating_cast::<u32>();
    let gap = window.size[1].checked_sub(lines)?;
    let unit = pac::DMA2D;
    for (number, &[blue, green, red, alpha]) in colours.as_chunks::<DOT>().0.iter().enumerate() {
        let dimmed = [blue, green, red].map(|channel| {
            // nonzero: a constant.
            u16::from(channel).saturating_mul(dim.into()).wrapping_div(255).saturating_cast::<u8>()
        });
        unit.fgclut(number).write_value(Clut(u32::from_le_bytes([dimmed[0], dimmed[1], dimmed[2], alpha])));
    }
    unit.fgpfccr().write(|format| {
        format.set_alpha(own.alpha);
        format.set_am(Am::Multiply);
        format.set_cm(FgpfccrCm::L8);
    });
    unit.fgmar().write(|from| from.set_ma(points_of.as_ptr().expose_provenance().saturating_cast()));
    unit.fgor().write(|offset| offset.set_lo(picture.entry.height.saturating_sub(lines)));
    unit.bgmar().write(|from| from.set_ma(target));
    unit.bgor().write(|offset| offset.set_lo(gap));
    unit.omar().write(|into| into.set_ma(target));
    unit.oor().write(|offset| offset.set_lo(gap));
    unit.nlr().write(|size| {
        size.set_nl(columns);
        size.set_pl(lines);
    });
    Some(())
}
