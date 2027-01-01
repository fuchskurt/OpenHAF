//! DMA2D, which draws the shapes of a page into a picture.
#![expect(unsafe_code, reason = "its interrupt has to be enabled")]

use crate::board::memory::Half;
use core::sync::atomic::{Ordering, fence};
use ecam_screen::{
    face::Glyph,
    scene::{Area, Colour, HEIGHT, Shape, WIDTH},
};
use embassy_stm32::{
    Peri,
    interrupt,
    interrupt::InterruptExt as _,
    pac::{
        self,
        dma2d::vals::{BgpfccrCm, FgpfccrCm, Mode, OpfccrCm},
    },
    peripherals::DMA2D,
    rcc,
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, with_timeout};

/// Longest time of a shape. The whole display takes a few ms.
const LIMIT: Duration = Duration::from_millis(50);

/// Bytes of a point.
const POINT: usize = 2;

/// End of a transfer.
static ENDED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// DMA2D.
pub struct Painter {
    /// Unit.
    _unit:  Peri<'static, DMA2D>,
    /// Points of all masks.
    points: &'static [u8],
}

impl Painter {
    /// Draw `shapes` into a picture that the display does not show.
    #[expect(clippy::needless_pass_by_ref_mut, reason = "one owner draws")]
    pub async fn draw(&mut self, half: Half, shapes: &[Shape]) {
        for shape in shapes {
            ENDED.reset();
            let has_begun = match *shape {
                Shape::Fill(area, colour) => fill(half, area, colour),
                Shape::Mask(place, glyph, colour) => blend(half, place, glyph, colour, self.points),
            };
            if has_begun.is_some() && with_timeout(LIMIT, ENDED.wait()).await.is_err() {
                set_up();
            }
        }
    }

    /// Turn the unit on.
    pub fn new(unit: Peri<'static, DMA2D>, points: &'static [u8]) -> Self {
        set_up();
        // SAFETY: the handler only clears the flags and sets a signal.
        unsafe { interrupt::DMA2D.enable() }
        Self { _unit: unit, points }
    }
}

/// Handle the end of a transfer.
#[interrupt]
fn DMA2D() {
    pac::DMA2D.ifcr().write(|flags| {
        flags.set_cceif(true);
        flags.set_ctcif(true);
        flags.set_cteif(true);
    });
    ENDED.signal(());
}

/// Cover a part of the picture with a colour as a mask says, `None` outside of
/// it.
fn blend(half: Half, [left, top]: [u16; 2], glyph: Glyph, colour: Colour, points: &[u8]) -> Option<()> {
    let [width, height] = glyph.size().map(u16::from);
    let unit = pac::DMA2D;
    let place = target(half, Area { height, width, x: left, y: top })?;
    let mask = points.get(glyph.points())?;
    unit.fgmar().write(|from| from.set_ma(mask.as_ptr().expose_provenance().saturating_cast()));
    let [red, green, blue] = colour.parts();
    unit.fgcolr().write(|own| {
        own.set_blue(blue);
        own.set_green(green);
        own.set_red(red);
    });
    unit.bgmar().write(|from| from.set_ma(place));
    unit.bgor().write(|offset| offset.set_lo(HEIGHT.saturating_sub(height)));
    start(Mode::MemoryToMemoryPfcBlending);
    Some(())
}

/// Fill a part of the picture, `None` outside of it.
fn fill(half: Half, area: Area, colour: Colour) -> Option<()> {
    let _place = target(half, area)?;
    pac::DMA2D.ocolr().write(|own| own.set_color(colour.bits().into()));
    start(Mode::RegisterToMemory);
    Some(())
}

/// Reset the unit, and set the formats of the points.
fn set_up() {
    rcc::enable_and_reset::<DMA2D>();
    pac::DMA2D.bgpfccr().write(|format| format.set_cm(BgpfccrCm::Rgb565));
    pac::DMA2D.fgpfccr().write(|format| format.set_cm(FgpfccrCm::A4));
    pac::DMA2D.opfccr().write(|format| format.set_cm(OpfccrCm::Rgb565));
}

/// Start a transfer.
fn start(mode: Mode) {
    // The unit sees what the program has written before.
    fence(Ordering::SeqCst);
    pac::DMA2D.cr().write(|control| {
        control.set_ceie(true);
        control.set_mode(mode);
        control.set_start(true);
        control.set_tcie(true);
        control.set_teie(true);
    });
}

/// Set the area that changes, and get the address of its first point. `None`
/// outside of the picture. The display is scanned from the right, column by
/// column, so a column is a line of the picture.
fn target(half: Half, area: Area) -> Option<u32> {
    let Area { height, width, x, y } = area;
    let line = WIDTH.checked_sub(x.checked_add(width)?)?;
    let rest = HEIGHT.checked_sub(height)?;
    let first = usize::from(line).checked_mul(HEIGHT.into())?.checked_add(y.into())?;
    if y > rest {
        return None;
    }
    let address = half.address().checked_add(first.checked_mul(POINT)?)?.saturating_cast();
    pac::DMA2D.omar().write(|into| into.set_ma(address));
    pac::DMA2D.oor().write(|offset| offset.set_lo(rest));
    pac::DMA2D.nlr().write(|size| {
        size.set_nl(width);
        size.set_pl(height);
    });
    Some(address)
}
