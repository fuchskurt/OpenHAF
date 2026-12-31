//! Journal of records in a ring of flash pages, see `docs/storage.md`.
//!
//! The newest record stays readable whenever the supply is lost.

use deskshift_model::checksum::{Checksum, crc32};
use embedded_storage_async::nor_flash::NorFlash;

/// Length of the mark behind a record, which stays erased until the record is
/// marked. The flash takes each double word only once.
const MARK: usize = 8;

/// Length of the sequence number and the checksum behind the content.
const TAIL: usize = 8;

/// Error of a journal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    /// The flash failed.
    Flash,
    /// The page is full; [`Journal::prepare`] makes room.
    Full,
}

/// Place of a record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Place {
    /// Page.
    page: u32,
    /// Index in the page.
    slot: u32,
}

/// Newest record with its sequence number.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Newest<const SIZE: usize> {
    /// Record.
    bytes:     [u8; SIZE],
    /// Whether it is marked.
    is_marked: bool,
    /// Place.
    place:     Place,
    /// Sequence number.
    sequence:  u32,
}

/// Content of a slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    /// Erased.
    Blank,
    /// Complete record with its sequence number.
    Record(u32),
    /// Anything else, such as an interrupted write.
    Spoiled,
}

/// Journal of records with `SIZE` bytes, the last eight of which are its own. A
/// record can be marked once.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Journal<const SIZE: usize> {
    /// Page that was used last, also if it could not be written.
    last:   u32,
    /// Newest record.
    newest: Option<Newest<SIZE>>,
    /// Next free place, `None` if the page is full.
    next:   Option<Place>,
    /// Offset of the first page.
    offset: u32,
    /// Size of a page.
    page:   u32,
    /// Number of pages, at least two.
    pages:  u32,
}

impl<const SIZE: usize> Journal<SIZE> {
    /// Size of a record with its mark.
    const STRIDE: u32 = SIZE.strict_add(MARK).strict_cast();

    /// Get the address of `place`.
    const fn address(&self, place: Place) -> u32 {
        self.offset.wrapping_add(place.page.wrapping_mul(self.page)).wrapping_add(place.slot.wrapping_mul(Self::STRIDE))
    }

    /// Get the place behind `place` in the same page.
    fn after(&self, place: Place) -> Option<Place> {
        let slot = place.slot.wrapping_add(1);
        (slot < self.slots()).then_some(Place { slot, ..place })
    }

    /// Write `content`, which the record takes without its tail.
    ///
    /// # Errors
    /// If the page is full or the flash fails; the last record then stays.
    #[inline]
    #[optimize(size)]
    pub async fn append<F, C>(&mut self, flash: &mut F, checksum: &mut C, content: &[u8]) -> Result<(), Failure>
    where
        F: NorFlash,
        C: Checksum,
    {
        let sequence = self.newest.map_or(0, |newest| newest.sequence.wrapping_add(1));
        let bytes = Self::record(checksum, content, sequence);
        // A slot that cannot be written is left out.
        while let Some(place) = self.next {
            self.next = self.after(place);
            let at = self.address(place);
            let mut check = [0; SIZE];
            if flash.write(at, &bytes).await.is_ok() && flash.read(at, &mut check).await.is_ok() && check == bytes {
                self.newest = Some(Newest { bytes, is_marked: false, place, sequence });
                return Ok(());
            }
        }
        Err(Failure::Full)
    }

    /// Get the page behind `page` in the ring.
    const fn behind(&self, page: u32) -> u32 {
        let after = page.saturating_add(1);
        if after < self.pages { after } else { 0 }
    }

    /// Whether the page has room for a record.
    #[inline]
    #[must_use = "the room is only read"]
    pub const fn has_room(&self) -> bool { self.next.is_some() }

    /// Whether the newest record is marked.
    #[inline]
    #[must_use = "the mark is only read"]
    pub fn is_marked(&self) -> bool { self.newest.is_some_and(|newest| newest.is_marked) }

    /// Get the content of a slot with these `bytes`.
    fn judge<C>(checksum: &mut C, bytes: &[u8; SIZE]) -> Slot
    where
        C: Checksum,
    {
        if bytes.iter().all(|&byte| byte == 0xFF) {
            return Slot::Blank;
        }
        let Some((body, sum)) = bytes.split_last_chunk::<4>() else { return Slot::Spoiled };
        let Some((_, sequence)) = body.split_last_chunk::<4>() else { return Slot::Spoiled };
        if crc32(checksum, body).to_le_bytes() == *sum {
            Slot::Record(u32::from_le_bytes(*sequence))
        } else {
            Slot::Spoiled
        }
    }

    /// Mark the newest record, if there is one.
    ///
    /// # Errors
    /// If the flash fails.
    #[inline]
    #[optimize(size)]
    pub async fn mark<F>(&mut self, flash: &mut F) -> Result<(), Failure>
    where
        F: NorFlash,
    {
        let Some(newest) = self.newest else { return Ok(()) };
        if newest.is_marked {
            return Ok(());
        }
        let at = self.address(newest.place).wrapping_add(SIZE.saturating_cast());
        // The mark counts as soon as a bit of it has changed, so its content
        // decides and not the answer to the write.
        let _written = flash.write(at, &[0; MARK]).await;
        let mut check = [0xFF; MARK];
        flash.read(at, &mut check).await.map_err(|_error| Failure::Flash)?;
        if check != [0; MARK] {
            return Err(Failure::Flash);
        }
        self.newest = Some(Newest { is_marked: true, ..newest });
        Ok(())
    }

    /// Get the content of the newest record.
    #[inline]
    #[must_use = "the record is only read"]
    pub fn newest(&self) -> Option<&[u8]> { self.newest.as_ref()?.bytes.get(..SIZE.saturating_sub(TAIL)) }

    /// Read `pages` at `offset` with `page` bytes each.
    #[inline]
    #[optimize(size)]
    pub async fn open<F, C>(flash: &mut F, checksum: &mut C, offset: u32, page: u32, pages: u32) -> Self
    where
        F: NorFlash,
        C: Checksum,
    {
        // Without a record the first page is next.
        let mut journal = Self { last: pages.saturating_sub(1), newest: None, next: None, offset, page, pages };
        for number in 0..pages {
            let mut first_blank = None;
            let mut is_newest = false;
            for slot in 0..journal.slots() {
                let place = Place { page: number, slot };
                let mut bytes = [0; SIZE];
                let mut mark = [0; MARK];
                let at = journal.address(place);
                let is_read = flash.read(at, &mut bytes).await.is_ok()
                    && flash.read(at.wrapping_add(SIZE.saturating_cast()), &mut mark).await.is_ok();
                let is_marked = mark != [0xFF; MARK];
                let found = match Self::judge(checksum, &bytes) {
                    _ if !is_read => Slot::Spoiled,
                    Slot::Blank if is_marked => Slot::Spoiled,
                    known @ (Slot::Blank | Slot::Record(_) | Slot::Spoiled) => known,
                };
                match found {
                    Slot::Blank => {
                        first_blank.get_or_insert(place);
                    },
                    Slot::Record(sequence) => {
                        first_blank = None;
                        if journal.newest.is_none_or(|known| is_newer(sequence, known.sequence)) {
                            journal.newest = Some(Newest { bytes, is_marked, place, sequence });
                            is_newest = true;
                        }
                    },
                    Slot::Spoiled => first_blank = None,
                }
            }
            // Without a record a page may come from another firmware, so only a
            // blank one is used.
            let is_blank = journal.newest.is_none() && first_blank.is_some_and(|place| place.slot == 0);
            if is_newest || is_blank {
                journal.last = number;
                journal.next = first_blank;
            }
        }
        journal
    }

    /// Erase the next page if this one is full. The core stands still
    /// meanwhile, so the motors have to be off. The page of the newest record
    /// stays, and a page that fails is followed by the next one.
    ///
    /// # Errors
    /// If the flash fails.
    #[inline]
    #[optimize(size)]
    pub async fn prepare<F>(&mut self, flash: &mut F) -> Result<(), Failure>
    where
        F: NorFlash,
    {
        if self.has_room() {
            return Ok(());
        }
        let mut page = self.behind(self.last);
        if self.newest.is_some_and(|newest| newest.place.page == page) {
            page = self.behind(page);
        }
        self.last = page;
        let from = self.address(Place { page, slot: 0 });
        flash.erase(from, from.saturating_add(self.page)).await.map_err(|_error| Failure::Flash)?;
        self.next = Some(Place { page, slot: 0 });
        Ok(())
    }

    /// Create the record of `content`.
    fn record<C>(checksum: &mut C, content: &[u8], sequence: u32) -> [u8; SIZE]
    where
        C: Checksum,
    {
        let mut bytes = [0; SIZE];
        for (into, &byte) in bytes.iter_mut().take(SIZE.saturating_sub(TAIL)).zip(content) {
            *into = byte;
        }
        if let Some((body, sum)) = bytes.split_last_chunk_mut::<4>() {
            if let Some((_, number)) = body.split_last_chunk_mut::<4>() {
                *number = sequence.to_le_bytes();
            }
            *sum = crc32(checksum, body).to_le_bytes();
        }
        bytes
    }

    /// Get the number of records in a page.
    fn slots(&self) -> u32 { self.page.checked_div(Self::STRIDE).unwrap_or(0) }
}

/// Whether `sequence` comes after `other`, with wrap-around.
const fn is_newer(sequence: u32, other: u32) -> bool { sequence.wrapping_sub(other).cast_signed().is_positive() }

#[cfg(test)] mod tests;
