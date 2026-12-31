//! Content of the flash and the file for the remote control, see
//! `docs/update.md`.

use core::error::Error;
use deskshift_loader::{FIRMWARE, SEAL, VERSION};
use deskshift_model::checksum::{Software, crc32};

/// Begin of the file for the remote control.
const MAGIC: [u8; 4] = *b"DSKU";

/// Value of erased flash.
const ERASED: u8 = 0xFF;

/// Unit of the flash, to which the firmware is filled up.
const UNIT: usize = 8;

/// Firmware with its seal.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Update {
    /// Content.
    firmware: Vec<u8>,
    /// Length and checksum.
    seal:     [u8; 8],
}

impl Update {
    /// Get the file for the remote control: the begin, the version, a zero, the
    /// seal and the firmware.
    pub fn file(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut file = MAGIC.to_vec();
        for number in VERSION {
            file.push(number.parse()?);
        }
        file.push(0);
        file.extend_from_slice(&self.seal);
        file.extend_from_slice(&self.firmware);
        Ok(file)
    }

    /// Get the content of the flash with this `loader`, up to the seal.
    pub fn flash(&self, loader: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
        if loader.len() > FIRMWARE {
            return Err("the loader is too large".into());
        }
        let mut flash = loader.to_vec();
        flash.resize(FIRMWARE, ERASED);
        flash.extend_from_slice(&self.firmware);
        flash.resize(FIRMWARE.saturating_add(SEAL), ERASED);
        flash.extend_from_slice(&self.seal);
        Ok(flash)
    }

    /// Get the length of the firmware.
    pub const fn len(&self) -> usize { self.firmware.len() }

    /// Seal a `firmware`.
    pub fn new(mut firmware: Vec<u8>) -> Result<Self, Box<dyn Error>> {
        firmware.resize(firmware.len().checked_next_multiple_of(UNIT).ok_or("too large")?, ERASED);
        if firmware.is_empty() || firmware.len() > SEAL {
            return Err("the firmware does not fit before its seal".into());
        }
        let length = u32::try_from(firmware.len())?;
        let mut seal = [0; 8];
        for (part, number) in
            seal.as_chunks_mut::<4>().0.iter_mut().zip([length, crc32(&mut Software::default(), &firmware)])
        {
            *part = number.to_le_bytes();
        }
        Ok(Self { firmware, seal })
    }
}
