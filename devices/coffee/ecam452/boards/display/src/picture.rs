//! Picture in the RAM, which the LTDC reads all the time.
#![expect(unsafe_code, reason = "the picture is at a fixed place of the RAM")]

use core::{convert::Infallible, ptr::with_exposed_provenance_mut};
use embedded_graphics::{
    Pixel,
    draw_target::DrawTarget,
    geometry::{Dimensions as _, OriginDimensions, Point, Size},
    pixelcolor::{IntoStorage as _, Rgb565, RgbColor as _},
    primitives::{PointsIter as _, Rectangle},
};

/// Address, behind the firmware and up to the end of the AXI SRAM.
pub const ADDRESS: u32 = 0x240B_5000;

/// Points in a line of the picture in landscape.
pub const WIDTH: u32 = 480;

/// Its lines, which the LTDC takes as points of one line.
pub const HEIGHT: u32 = 320;

/// Bytes of a point.
pub const POINT: u32 = 2;

const _: () = {
    let end = ADDRESS.strict_add(WIDTH.strict_mul(HEIGHT).strict_mul(POINT));
    assert!(end == 0x2410_0000, "the picture ends with the RAM");
};

/// Picture.
pub struct Picture(());

impl Picture {
    /// Create a black picture. There is one.
    pub fn new() -> Self {
        let mut picture = Self(());
        let Ok(()) = picture.clear(Rgb565::BLACK);
        picture
    }

    /// Change a point, if it is in the picture.
    #[expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "one owner changes the picture")]
    fn put(&mut self, point: Point, colour: u16) {
        let [Ok(x), Ok(y)] = [point.x, point.y].map(u32::try_from) else { return };
        if x >= WIDTH || y >= HEIGHT {
            return;
        }
        // The display is scanned from the right, column by column.
        let column = WIDTH.saturating_sub(1).saturating_sub(x);
        let place = column.saturating_mul(HEIGHT).saturating_add(y);
        let address = ADDRESS.saturating_add(place.saturating_mul(POINT));
        let target = with_exposed_provenance_mut::<u16>(address.saturating_cast());
        // SAFETY: the address is in the RAM for the picture, which the linker
        // leaves out.
        unsafe { target.write_volatile(colour) }
    }
}

impl DrawTarget for Picture {
    type Color = Rgb565;
    type Error = Infallible;

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> { self.fill_solid(&self.bounding_box(), color) }

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, colour) in pixels {
            self.put(point, colour.into_storage());
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.draw_iter(area.points().zip(colors).map(|(point, colour)| Pixel(point, colour)))
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        for point in area.points() {
            self.put(point, color.into_storage());
        }
        Ok(())
    }
}

impl OriginDimensions for Picture {
    fn size(&self) -> Size { Size::new(WIDTH, HEIGHT) }
}
