//! Records in the flash, see `docs/storage.md`.

pub mod journal;
pub mod record;

#[cfg(test)]
use crate::test_support::Memory as Chip;
use deskshift_control::desk::{Experience, Note};
use deskshift_model::{checksum::Checksum, settings::Settings};
use embedded_storage_async::nor_flash::NorFlash;
use journal::{Failure, Journal};

/// Place of the records in the flash.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layout {
    /// Offset of the first page.
    pub offset: u32,
    /// Size of a page.
    pub page:   u32,
    /// Number of the pages.
    pub pages:  u32,
}

/// All that outlasts a loss of the supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Memory {
    /// What the desk has learned.
    pub experience: Experience,
    /// Position and counts, one without a position if there is no record.
    pub note:       Note,
    /// Settings.
    pub settings:   Settings,
}

/// Flash with the journal of the records.
#[derive(Debug)]
pub struct Store<F, C> {
    /// Calculator of the checksums.
    checksum: C,
    /// Flash.
    flash:    F,
    /// Records.
    journal:  Journal<{ record::SIZE }>,
}

impl<F, C> Store<F, C>
where
    F: NorFlash,
    C: Checksum,
{
    /// Get the number of erases.
    #[cfg(test)]
    pub(crate) fn erased(&self) -> u32
    where
        F: AsRef<Chip>,
    {
        self.flash.as_ref().erased
    }

    /// Get a copy of the flash.
    #[cfg(test)]
    pub(crate) fn flash(&self) -> F
    where
        F: Clone,
    {
        self.flash.clone()
    }

    /// Get the last record, the defaults if there is none.
    #[inline]
    #[must_use = "the values are only read"]
    pub fn memory(&self) -> Memory {
        let mut memory = self.journal.newest().and_then(record::to_memory).unwrap_or_default();
        if self.journal.is_marked() {
            memory.note.place = None;
        }
        memory
    }

    /// Read the journal.
    #[inline]
    pub async fn open(mut flash: F, mut checksum: C, layout: Layout) -> Self {
        let Layout { offset, page, pages } = layout;
        let journal = Journal::open(&mut flash, &mut checksum, offset, page, pages).await;
        Self { checksum, flash, journal }
    }

    /// Make room for the next record. This may stop the core for some ten
    /// milliseconds, so the motors have to be off.
    ///
    /// # Errors
    /// If the flash fails.
    #[inline]
    pub async fn prepare(&mut self) -> Result<(), Failure> { self.journal.prepare(&mut self.flash).await }

    /// Forget the position of the last record. That takes only a double word.
    ///
    /// # Errors
    /// If the flash fails.
    #[inline]
    pub async fn unsettle(&mut self) -> Result<(), Failure> { self.journal.mark(&mut self.flash).await }

    /// Write a record.
    ///
    /// # Errors
    /// If there is no room or the flash fails.
    #[inline]
    pub async fn write(&mut self, memory: &Memory) -> Result<(), Failure> {
        self.journal.append(&mut self.flash, &mut self.checksum, &record::from_memory(memory)).await
    }
}
