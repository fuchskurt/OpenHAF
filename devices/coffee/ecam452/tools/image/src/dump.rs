//! Check of a dump of the original firmware.

use crate::vectors::{self, FLASH, FLASH_SIZE, RAM};
use core::error::Error;

/// Place of the application behind the bootloader.
const APPLICATION: usize = 0x2000;

/// Place of the checksum of the application.
const SUM: usize = 0x1_FFF8;

/// Start value of the checksum.
const START: u32 = 0xA55A_55AA;

/// Check a dump of the whole flash and return the checksum of its application.
pub fn check(dump: &[u8]) -> Result<u32, Box<dyn Error>> {
    if dump.len() != FLASH_SIZE {
        return Err(format!("{} bytes instead of {FLASH_SIZE}", dump.len()).into());
    }
    let start = FLASH.saturating_add(0x2000);
    let end = FLASH.saturating_add(0x2_0000);
    vectors::check(dump, &RAM, &(FLASH..start))?;
    let application = dump.get(APPLICATION..SUM).unwrap_or_default();
    vectors::check(application, &RAM, &(start..end))?;
    let stored = vectors::word(dump, SUM).unwrap_or_default();
    let sum = checksum(application);
    if stored == sum { Ok(sum) } else { Err(format!("checksum {sum:#010X} instead of {stored:#010X}").into()) }
}

/// Get the checksum that the original bootloader requires.
pub fn checksum(data: &[u8]) -> u32 {
    data.iter().fold(START, |sum, &byte| if byte == 0 { sum.rotate_left(1) } else { sum.wrapping_add(byte.into()) })
}
