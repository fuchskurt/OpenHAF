//! Stack pointer and reset vector of an image.

use core::{error::Error, ops::Range};
use ecam_loader::{FIRMWARE_U32, MEMORY_U32, SEAL_U32};

/// Start of the flash.
pub const FLASH: u32 = MEMORY_U32;

/// Part of the flash for the loader.
pub const LOADER: Range<u32> = FLASH..FLASH.strict_add(FIRMWARE_U32);

/// Part of the flash for the firmware, before its seal.
pub const ROOM: Range<u32> = LOADER.end..LOADER.end.strict_add(SEAL_U32);

/// Size of the flash in bytes.
pub const FLASH_SIZE: usize = 0x2_0000;

/// Addresses that the stack pointer may have, the end of the RAM included.
pub const RAM: Range<u32> = 0x2000_0008..0x2000_9001;

/// Check that `image` starts with a stack pointer in `ram` and a reset vector
/// within `code`.
pub fn check(image: &[u8], ram: &Range<u32>, code: &Range<u32>) -> Result<(), Box<dyn Error>> {
    let [stack, reset] = [0, 4].map(|place| word(image, place).unwrap_or_default());
    if !ram.contains(&stack) || !stack.is_multiple_of(8) {
        return Err(format!("the stack pointer {stack:#010X} is not in the RAM").into());
    }
    if reset < code.start.saturating_add(8) || !code.contains(&reset) || reset.is_multiple_of(2) {
        return Err(format!("the reset vector {reset:#010X} is not in the image").into());
    }
    Ok(())
}

/// Get the word at `place`.
pub fn word(image: &[u8], place: usize) -> Option<u32> {
    let bytes = image.get(place..)?.first_chunk()?;
    Some(u32::from_le_bytes(*bytes))
}
