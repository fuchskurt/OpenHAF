//! Places in the AXI SRAM, which the DMA reaches. The linker leaves it out.
#![expect(unsafe_code, reason = "the buffers have a fixed place in the RAM")]

use core::{
    ptr::with_exposed_provenance_mut,
    sync::atomic::{AtomicBool, Ordering},
};
use ecam_display::exchange::Block;
use ecam_screen::{
    face::{POINTS, unpack},
    scene::{HEIGHT, WIDTH},
};

/// Start of the AXI SRAM with the first picture.
const START: usize = 0x2400_0000;
/// End of the AXI SRAM.
const END: usize = 0x2410_0000;
/// Bytes of a picture with two bytes for each point.
const PICTURE: usize = {
    let [width, height]: [usize; 2] = [WIDTH.saturating_cast(), HEIGHT.saturating_cast()];
    width.strict_mul(height).strict_mul(2)
};
/// Place of the buffers behind both pictures.
const BUFFERS: usize = START.strict_add(PICTURE.strict_mul(2));

const _: () = assert!(BUFFERS.strict_add(size_of::<Buffers>()) <= END, "the RAM has room for all");

/// Whether the buffers have an owner.
static IS_TAKEN: AtomicBool = AtomicBool::new(false);

/// Blocks of an exchange.
pub struct Blocks {
    /// From the power board.
    pub received: Block,
    /// To the power board.
    pub sent:     Block,
}

/// Buffers of the DMA.
pub struct Buffers {
    /// Blocks of an exchange.
    pub blocks: Blocks,
    /// Points of all masks.
    pub points: [u8; POINTS],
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
}

/// Get the buffers with the points of the masks, once.
pub fn take() -> Option<&'static mut Buffers> {
    if IS_TAKEN.swap(true, Ordering::Relaxed) {
        return None;
    }
    let place = with_exposed_provenance_mut::<Buffers>(BUFFERS);
    // SAFETY: the address is in the AXI SRAM behind the pictures, where nothing
    // else is.
    unsafe { place.write_bytes(0, 1) }
    // SAFETY: all fields are bytes, for which zeros are valid.
    let buffers = unsafe { place.as_mut()? };
    unpack(&mut buffers.points);
    Some(buffers)
}
