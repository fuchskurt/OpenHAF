//! Places in the AXI SRAM, which the DMA reaches. The linker leaves it out.
#![expect(unsafe_code, reason = "the buffers have a fixed place in the RAM")]

#[cfg(feature = "surface")] use core::slice;
use core::{
    ptr::with_exposed_provenance_mut,
    sync::atomic::{AtomicBool, Ordering},
};
use ecam_display::exchange::Block;
use ecam_pictures::sector::Content;
#[cfg(feature = "surface")]
use ecam_pictures::{
    canvas::{Dot, Map, Shades},
    layer::Window,
};
use ecam_screen::draw::{
    face::{POINTS, unpack},
    scene::{HEIGHT, WIDTH},
};
use ecam452_display_chip::mark;
#[cfg(feature = "surface")]
use embassy_stm32::pac::RCC;

/// Start of the AXI SRAM with the first picture.
const START: usize = 0x2400_0000;
/// Bytes of a picture with two bytes for each point.
const PICTURE: usize = {
    let [width, height]: [usize; 2] = [WIDTH.saturating_cast(), HEIGHT.saturating_cast()];
    width.strict_mul(height).strict_mul(2)
};
/// Place of the buffers behind both pictures.
const BUFFERS: usize = START.strict_add(PICTURE.strict_mul(2));
/// Place of the points of all masks. The surface has them before its strips.
const MASKS: usize = if cfg!(feature = "surface") { 0x2409_A000 } else { 0x240B_0000 };

const _: () = {
    assert!(MASKS.strict_add(POINTS) <= mark::PLACE, "the masks end before the mark");
    assert!(BUFFERS.strict_add(size_of::<Buffers>()) <= MASKS, "the buffers end before the masks");
    #[cfg(feature = "surface")]
    assert!(MASKS.strict_add(POINTS) <= STRIPS[0], "the masks end before the strips");
    #[cfg(feature = "surface")]
    assert!(STRIPS[0].strict_add(size_of::<Dots>()) <= STRIPS[1], "the first strip ends before the second one");
    #[cfg(feature = "surface")]
    assert!(STRIPS[1].strict_add(size_of::<Dots>()) <= mark::PLACE, "the second strip ends before the mark");
    #[cfg(feature = "surface")]
    assert!(STEPS.strict_add(size_of::<Shades>()) <= ITCM, "the steps end with the ITCM");
    #[cfg(feature = "surface")]
    assert!(size_of::<Map>() <= AHB, "the map has room");
};

/// Whether the buffers have an owner.
static IS_TAKEN: AtomicBool = AtomicBool::new(false);

/// Places of both strips, which are the only parts with a cache.
#[cfg(feature = "surface")]
const STRIPS: [usize; 2] = [0x240A_0000, 0x240B_0000];

/// Place of the steps of the colours in the ITCM, which needs no cache and has
/// nothing else.
#[cfg(feature = "surface")]
const STEPS: usize = 0x8000;

/// Bytes of the ITCM.
#[cfg(feature = "surface")]
const ITCM: usize = 0x1_0000;

/// Place of the map of the glow in both AHB SRAM, which have nothing else.
#[cfg(feature = "surface")]
const MAP: usize = 0x3000_0000;

/// Bytes of both AHB SRAM.
#[cfg(feature = "surface")]
const AHB: usize = 0x2_0000;

/// Points of a strip: 48 columns of the display.
#[cfg(feature = "surface")]
pub const DOTS: usize = 15_360;

/// Most ms of a tone.
#[cfg(feature = "surface")]
pub const TONE: usize = 1_024;

/// Strip in which the surface draws.
#[cfg(feature = "surface")]
pub type Dots = [Dot; DOTS];

/// Tables of a tone for its two registers.
#[cfg(feature = "surface")]
pub struct Tones {
    /// Periods.
    pub periods: [u32; TONE],
    /// Widths of the pulse.
    pub widths:  [u32; TONE],
}

/// Blocks of an exchange.
pub struct Blocks {
    /// From the power board.
    pub received: Block,
    /// To the power board.
    pub sent:     Block,
}

/// Buffers of the DMA, without a cache.
pub struct Buffers {
    /// Blocks of an exchange.
    pub blocks:  Blocks,
    /// Sector that is written into the external flash.
    pub content: Content,
    /// Tables of a tone.
    #[cfg(feature = "surface")]
    pub tones:   Tones,
}

/// Memories of the DMA.
pub struct Memory {
    /// Buffers.
    pub buffers: &'static mut Buffers,
    /// Strips.
    #[cfg(feature = "surface")]
    pub dots:    [&'static mut Dots; 2],
    /// Map of the glow.
    #[cfg(feature = "surface")]
    pub map:     &'static mut Map,
    /// Points of all masks.
    pub points:  &'static mut [u8; POINTS],
    /// Steps of the colours.
    #[cfg(feature = "surface")]
    pub shades:  &'static Shades,
}

/// One of the two pictures.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Half {
    /// First one.
    #[default]
    First,
    /// Second one.
    Second,
}

impl Half {
    /// Get the address of its first point.
    pub const fn address(self) -> usize {
        match self {
            Self::First => START,
            Self::Second => START.saturating_add(PICTURE),
        }
    }

    /// Get the other one.
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    /// Get the address of the first point of a `window` in the order of the
    /// scan, and the points between the end of one of its lines of the memory
    /// and the next one. `None` if it is not in the picture.
    #[cfg(feature = "surface")]
    pub fn place(self, Window { from: [x, y], size: [width, height] }: Window) -> Option<(usize, u16)> {
        let gap = HEIGHT.checked_sub(height)?;
        let line = WIDTH.checked_sub(x.checked_add(width)?).filter(|_| y <= gap)?;
        let first = usize::from(line).saturating_mul(HEIGHT.into()).saturating_add(y.into());
        Some((self.address().saturating_add(first.saturating_mul(2)), gap))
    }

    /// Call `write` for each column of a `window` with its number from the
    /// right and its points: a line of the memory is a column of the display,
    /// and the rightmost one comes first.
    #[cfg(feature = "surface")]
    pub fn write<F>(self, window: Window, mut write: F)
    where
        F: FnMut(usize, &mut [u16]),
    {
        let Window { from: [x, y], size: [width, height] } = window;
        if x.saturating_add(width) > WIDTH || y.saturating_add(height) > HEIGHT {
            return;
        }
        let line = WIDTH.saturating_sub(x.saturating_add(width));
        for number in 0..usize::from(width) {
            let first = number.saturating_add(line.into()).saturating_mul(HEIGHT.into()).saturating_add(y.into());
            let place = with_exposed_provenance_mut::<u16>(self.address().saturating_add(first.saturating_mul(2)));
            // SAFETY: the window is in the picture, and only the painter writes
            // it.
            write(number, unsafe { slice::from_raw_parts_mut(place, height.into()) });
        }
    }
}

/// Erase the memory at an `address`, and get it.
///
/// # Safety
///
/// The place is in the AXI SRAM, in the ITCM or in an AHB SRAM that is on,
/// nothing else is there, and zeros are valid for `T`.
const unsafe fn clear<T>(address: usize) -> Option<&'static mut T> {
    let place = with_exposed_provenance_mut::<T>(address);
    // SAFETY: the caller promises it.
    unsafe { place.write_bytes(0, 1) }
    // SAFETY: as before.
    unsafe { place.as_mut() }
}

/// Turn the clocks of both AHB SRAM on.
#[cfg(feature = "surface")]
fn turn_on() {
    RCC.ahb2enr().modify(|clocks| {
        clocks.set_sram1en(true);
        clocks.set_sram2en(true);
    });
    // The first access has to wait for the clock.
    let _enabled = RCC.ahb2enr().read();
}

/// Get the memories with the points of the masks, once.
pub fn take() -> Option<Memory> {
    if IS_TAKEN.swap(true, Ordering::Relaxed) {
        return None;
    }
    // SAFETY: nothing else is at the place of the masks, which have only
    // numbers.
    let points = unsafe { clear::<[u8; POINTS]>(MASKS)? };
    unpack(points);
    // SAFETY: the buffers are behind the pictures, and have only numbers.
    let buffers = unsafe { clear(BUFFERS)? };
    // SAFETY: nothing else is in the ITCM, and the steps have only numbers.
    #[cfg(feature = "surface")]
    let shades = unsafe { clear::<Shades>(STEPS)? };
    #[cfg(feature = "surface")]
    shades.fill();
    Some(Memory {
        buffers,
        // SAFETY: nothing else is at the places of the strips, which have only
        // numbers.
        #[cfg(feature = "surface")]
        dots: [unsafe { clear(STRIPS[0])? }, unsafe { clear(STRIPS[1])? }],
        #[cfg(feature = "surface")]
        map: {
            turn_on();
            // SAFETY: the map is alone in these memories, and has only numbers.
            unsafe { clear(MAP)? }
        },
        points,
        #[cfg(feature = "surface")]
        shades,
    })
}
