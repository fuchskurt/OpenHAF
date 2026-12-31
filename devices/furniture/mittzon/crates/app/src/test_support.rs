//! Hardware of the tests.

use alloc::{vec, vec::Vec};
use core::future::ready;
use embedded_storage_async::nor_flash::{ErrorType, NorFlash, NorFlashError, NorFlashErrorKind, ReadNorFlash};

/// Size of a page.
pub const PAGE: u32 = 0x800;

/// Error of the simulated flash.
#[derive(Debug)]
pub struct Broken;

impl NorFlashError for Broken {
    fn kind(&self) -> NorFlashErrorKind { NorFlashErrorKind::Other }
}

/// Simulated flash of a STM32G0, whose supply can fail.
#[derive(Clone, Debug)]
pub struct Memory {
    /// Content.
    pub bytes:  Vec<u8>,
    /// Number of erases so far.
    pub erased: u32,
    /// Double words and pages that are changed before the supply fails, `None`
    /// for all.
    pub fuel:   Option<u32>,
    /// Page that cannot be written.
    pub worn:   Option<u32>,
}

impl Memory {
    /// Get the bytes from `offset` on.
    fn at(&mut self, offset: u32, length: usize) -> Result<&mut [u8], Broken> {
        let start = usize::try_from(offset).map_err(|_error| Broken)?;
        self.bytes.get_mut(start..start.strict_add(length)).ok_or(Broken)
    }

    /// Take the energy for a change.
    fn burn(&mut self) -> Result<(), Broken> {
        match self.fuel {
            Some(0) => Err(Broken),
            Some(ref mut left) => {
                *left = left.strict_sub(1);
                Ok(())
            },
            None => Ok(()),
        }
    }

    /// Erase whole pages.
    fn clear(&mut self, from: u32, to: u32) -> Result<(), Broken> {
        if !from.is_multiple_of(PAGE) || !to.is_multiple_of(PAGE) {
            return Err(Broken);
        }
        self.burn()?;
        self.erased = self.erased.strict_add(1);
        self.at(from, to.strict_sub(from).saturating_cast())?.fill(0xFF);
        Ok(())
    }

    /// Create an erased flash of `pages`.
    pub fn new(pages: usize) -> Self {
        Self { bytes: vec![0xFF; pages.strict_mul(0x800)], erased: 0, fuel: None, worn: None }
    }

    /// Program double words.
    fn program(&mut self, offset: u32, bytes: &[u8]) -> Result<(), Broken> {
        if !offset.is_multiple_of(8) || !bytes.len().is_multiple_of(8) {
            return Err(Broken);
        }
        if self.worn == offset.checked_div(PAGE) {
            return Err(Broken);
        }
        for (place, word) in (offset..).step_by(8).zip(bytes.chunks(8)) {
            self.burn()?;
            let target = self.at(place, 8)?;
            if target.iter().any(|&byte| byte != 0xFF) {
                return Err(Broken);
            }
            target.copy_from_slice(word);
        }
        Ok(())
    }
}

impl AsRef<Self> for Memory {
    fn as_ref(&self) -> &Self { self }
}

impl ErrorType for Memory {
    type Error = Broken;
}

impl ReadNorFlash for Memory {
    const READ_SIZE: usize = 1;

    fn capacity(&self) -> usize { self.bytes.len() }

    fn read(&mut self, offset: u32, bytes: &mut [u8]) -> impl Future<Output = Result<(), Broken>> {
        ready(self.at(offset, bytes.len()).map(|found| bytes.copy_from_slice(found)))
    }
}

impl NorFlash for Memory {
    const ERASE_SIZE: usize = 0x800;
    const WRITE_SIZE: usize = 8;

    fn erase(&mut self, from: u32, to: u32) -> impl Future<Output = Result<(), Broken>> { ready(self.clear(from, to)) }

    fn write(&mut self, offset: u32, bytes: &[u8]) -> impl Future<Output = Result<(), Broken>> {
        ready(self.program(offset, bytes))
    }
}
