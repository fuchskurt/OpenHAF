//! Stack pointer and vectors of an image.

use core::{error::Error, ops::Range};
use deskshift_loader::{FIRMWARE_U32, MEMORY_U32, SEAL_U32};

/// Start of the flash.
pub const FLASH: u32 = MEMORY_U32;

/// Part of the flash for the loader.
pub const LOADER: Range<u32> = FLASH..FLASH.strict_add(FIRMWARE_U32);

/// Part of the flash for the firmware, before its seal and the records.
pub const ROOM: Range<u32> = LOADER.end..LOADER.end.strict_add(SEAL_U32);

/// Start of the RAM.
pub const MEMORY: u32 = 0x2000_0000;

/// Size of the RAM.
pub const SIZE: u32 = 0x9000;

/// Addresses that the stack pointer may have, the end of the RAM included.
const RAM: Range<u32> = MEMORY.strict_add(8)..MEMORY.strict_add(SIZE).strict_add(1);

/// Length of the stack pointer and the 15 vectors of the core.
pub const CORE: usize = 64;

/// Size of a vector.
const WORD: usize = 4;

/// Error of an image without its vectors.
const BROKEN: &str = "the vectors are not whole";

/// Check that the `table` bytes of vectors of an `image` have a stack pointer
/// in the RAM and only handlers behind them within `code`.
pub fn check(image: &[u8], code: &Range<u32>, table: usize) -> Result<(), Box<dyn Error>> {
    let (words, odd) = image.get(..table).filter(|_| table >= CORE).ok_or(BROKEN)?.as_chunks::<WORD>();
    let mut vectors = words.iter().map(|word| u32::from_le_bytes(*word));
    let (Some(stack), Some(reset), true) = (vectors.next(), vectors.next(), odd.is_empty()) else {
        return Err(BROKEN.into());
    };
    if !RAM.contains(&stack) || !stack.is_multiple_of(8) {
        return Err(format!("the stack pointer {stack:#010X} is not in the RAM").into());
    }
    let handlers = code.start.saturating_add(u32::try_from(table)?)..code.end;
    let is_code = |vector: u32| handlers.contains(&vector) && !vector.is_multiple_of(2);
    if !is_code(reset) {
        return Err(format!("the reset vector {reset:#010X} is not in the image").into());
    }
    if let Some(vector) = vectors.find(|&vector| vector != 0 && !is_code(vector)) {
        return Err(format!("the vector {vector:#010X} is not in the image").into());
    }
    Ok(())
}
