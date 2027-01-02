//! Drawing of the firmware: the DMA2D makes each shape in the picture.

use crate::board::{memory::Half, unit::Unit};
use ecam_screen::draw::{
    face::Glyph,
    scene::{Area, Colour, HEIGHT, Shape, WIDTH},
};
use embassy_stm32::{
    Peri,
    pac::{
        self,
        dma2d::vals::{BgpfccrCm, FgpfccrCm, Mode, OpfccrCm},
    },
    peripherals::DMA2D,
};

/// Bytes of a point.
const POINT: usize = 2;

/// Painter.
pub struct Painter {
    /// Points of all masks.
    points: &'static [u8],
    /// DMA2D.
    unit:   Unit,
}

impl Painter {
    /// Draw `shapes` into a picture that the display does not show.
    #[expect(clippy::needless_pass_by_ref_mut, reason = "one owner draws")]
    pub async fn draw(&mut self, half: Half, shapes: &[Shape]) {
        for shape in shapes {
            let mode = match *shape {
                Shape::Fill(area, colour) => fill(half, area, colour),
                Shape::Mask(place, glyph, colour) => blend(half, place, glyph, colour, self.points),
            };
            if let Some(own) = mode {
                self.unit.start(own);
                let _is_reset = self.unit.end().await;
            }
        }
    }

    /// Turn the unit on.
    pub fn new(unit: Peri<'static, DMA2D>, points: &'static [u8]) -> Self {
        Self { points, unit: Unit::new(unit, formats) }
    }
}

/// Cover a part of the picture with a colour as a mask says, `None` outside of
/// it.
fn blend(half: Half, [left, top]: [u16; 2], glyph: Glyph, colour: Colour, points: &[u8]) -> Option<Mode> {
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
    Some(Mode::MemoryToMemoryPfcBlending)
}

/// Fill a part of the picture, `None` outside of it.
fn fill(half: Half, area: Area, colour: Colour) -> Option<Mode> {
    let _place = target(half, area)?;
    pac::DMA2D.ocolr().write(|own| own.set_color(colour.bits().into()));
    Some(Mode::RegisterToMemory)
}

/// Set the formats of the points.
fn formats() {
    pac::DMA2D.bgpfccr().write(|format| format.set_cm(BgpfccrCm::Rgb565));
    pac::DMA2D.fgpfccr().write(|format| format.set_cm(FgpfccrCm::A4));
    pac::DMA2D.opfccr().write(|format| format.set_cm(OpfccrCm::Rgb565));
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
