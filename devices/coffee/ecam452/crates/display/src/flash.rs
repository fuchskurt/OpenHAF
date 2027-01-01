//! External flash of the display board.

use crate::time::{Clock, Span};

/// Bytes of a page, over whose end a program cannot go.
pub const PAGE: usize = 0x100;

/// Bytes of the smallest part that an erase turns to `FF`.
pub const SECTOR: u32 = 0x1000;

/// Bytes of a large part that one erase turns to `FF`.
pub const BLOCK: u32 = 0x1_0000;

/// Value of an erased byte.
pub const ERASED: u8 = 0xFF;

/// Bytes that one step reads, so that it takes less than a ms.
pub const CHUNK: usize = 0x400;

/// [`CHUNK`] as a distance.
pub const CHUNK_U32: u32 = CHUNK.saturating_cast();

/// Longest time of a program.
const PROGRAM: Span = Span::millis(20);

/// Times that a page is programmed until it has its content.
const ATTEMPTS: usize = 3;

const _: () = {
    assert!(CHUNK_U32.saturating_cast::<usize>() == CHUNK, "a word has the distance");
    assert!(SECTOR.is_multiple_of(CHUNK_U32), "steps do not cross a sector");
};

/// Part of the flash for one erase.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    /// 64 KiB.
    Block,
    /// 4 KiB.
    Sector,
}

impl Area {
    /// Get the longest time of its erase.
    #[inline]
    #[must_use = "the time is only read"]
    pub const fn limit(self) -> Span {
        match self {
            Self::Block => Span::millis(4_000),
            Self::Sector => Span::millis(1_500),
        }
    }

    /// Get its bytes.
    #[inline]
    #[must_use = "the size is only read"]
    pub const fn size(self) -> u32 {
        match self {
            Self::Block => BLOCK,
            Self::Sector => SECTOR,
        }
    }
}

/// The flash does not answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fault;

/// Flash. Its changes only begin, and nothing else may come before they end.
pub trait Flash {
    /// Begin to erase the part at `address`.
    ///
    /// # Errors
    ///
    /// [`Fault`] if the flash refuses it.
    fn erase(&mut self, area: Area, address: u32) -> Result<(), Fault>;

    /// Whether a change runs.
    ///
    /// # Errors
    ///
    /// [`Fault`] if the flash does not answer.
    fn is_busy(&mut self) -> Result<bool, Fault>;

    /// Set the flash up, in whatever state it is.
    ///
    /// # Errors
    ///
    /// [`Fault`] if there is none.
    fn open(&mut self) -> Result<(), Fault>;

    /// Begin to program `bytes` within a page. Bits only turn to 0.
    ///
    /// # Errors
    ///
    /// [`Fault`] if the flash refuses it.
    fn program(&mut self, address: u32, bytes: &[u8]) -> Result<(), Fault>;

    /// Read `bytes` from `address`.
    ///
    /// # Errors
    ///
    /// [`Fault`] if the flash does not answer.
    fn read(&mut self, address: u32, bytes: &mut [u8]) -> Result<(), Fault>;
}

/// Whether a flash answers with this identification, and not only the lines.
#[inline]
#[must_use = "the identification is only checked"]
pub const fn is_chip([maker, kind, size]: [u8; 3]) -> bool { maker != kind || kind != size }

/// Program `bytes`, at most a page, until the flash has them. `false` if it
/// does not take them.
///
/// # Errors
///
/// [`Fault`] if the flash does not answer.
#[inline]
pub fn write<F, C>(flash: &mut F, clock: &mut C, address: u32, bytes: &[u8]) -> Result<bool, Fault>
where
    F: Flash,
    C: Clock,
{
    let mut buffer = [0; PAGE];
    for _ in 0..ATTEMPTS {
        let Some(stored) = buffer.get_mut(..bytes.len()) else { return Ok(false) };
        flash.read(address, stored)?;
        if stored == bytes {
            return Ok(true);
        }
        if stored.iter().zip(bytes).any(|(&old, &new)| old & new != new) {
            return Ok(false);
        }
        let mut rest = bytes;
        let mut place = address;
        while !rest.is_empty() {
            let inside: usize = place.checked_rem(PAGE.saturating_cast()).unwrap_or_default().saturating_cast();
            let (part, others) = rest.split_at(rest.len().min(PAGE.saturating_sub(inside)));
            flash.program(place, part)?;
            settle(flash, clock, PROGRAM)?;
            place = place.saturating_add(part.len().saturating_cast());
            rest = others;
        }
    }
    let Some(stored) = buffer.get_mut(..bytes.len()) else { return Ok(false) };
    flash.read(address, stored)?;
    Ok(stored == bytes)
}

/// Wait until the change has ended, at most this long.
fn settle<F, C>(flash: &mut F, clock: &mut C, limit: Span) -> Result<(), Fault>
where
    F: Flash,
    C: Clock,
{
    let end = clock.now().after(limit);
    while flash.is_busy()? {
        if end.is_reached(clock.now()) {
            return Err(Fault);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_chip;

    #[test]
    fn a_line_that_stays_is_no_flash() {
        for (id, is_flash) in
            [([0xEF, 0x40, 0x18], true), ([0x01, 0x60, 0x18], true), ([0xFF; 3], false), ([0; 3], false)]
        {
            assert_eq!(is_chip(id), is_flash, "{id:X?}");
        }
    }
}
