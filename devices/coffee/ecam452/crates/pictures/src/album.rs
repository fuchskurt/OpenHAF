//! Parts of the flash, each of which is checked when it is used for the first
//! time.

use crate::{
    index::{Entry, Index, MOST},
    part::Part,
};
use core::{
    cell::{Cell, RefCell},
    fmt,
};
use ecam_model::checksum::Checksum;

/// What is known of a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Check {
    /// Its check value is wrong.
    Damaged,
    /// It was not used yet.
    Open,
    /// Its check value is right.
    Whole,
}

/// Part with its bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Picture<'flash> {
    /// Bytes.
    pub bytes: &'flash [u8],
    /// Entry of the index.
    pub entry: Entry,
}

/// Parts of a flash with a whole index.
pub struct Album<'flash> {
    /// What is known of each part, in the order of the index.
    checks:   [Cell<Check>; MOST],
    /// Calculator of the check values.
    checksum: RefCell<&'flash mut dyn Checksum>,
    /// Flash.
    flash:    &'flash [u8],
    /// Index.
    index:    Index<'flash>,
}

impl<'flash> Album<'flash> {
    /// Get a `part`, `None` if it is not there or damaged.
    #[inline]
    #[must_use = "the part is only sought"]
    pub fn find(&self, part: Part) -> Option<Picture<'flash>> {
        let (number, entry) = self.index.seek(part)?;
        let place = entry.place.saturating_cast::<usize>();
        let bytes = self.flash.get(place..place.checked_add(entry.length.saturating_cast())?)?;
        let check = self.checks.get(number)?;
        if check.get() == Check::Open {
            let is_whole = self.checksum.try_borrow_mut().ok()?.crc32(bytes) == entry.sum;
            check.set(if is_whole { Check::Whole } else { Check::Damaged });
        }
        (check.get() == Check::Whole).then_some(Picture { bytes, entry })
    }

    /// Open the `flash`, `None` without a whole index.
    #[inline]
    #[must_use = "the album is only made"]
    pub fn open(flash: &'flash [u8], checksum: &'flash mut dyn Checksum) -> Option<Self> {
        let index = Index::read(flash.first_chunk()?, checksum)?;
        let checks = [const { Cell::new(Check::Open) }; MOST];
        Some(Self { checks, checksum: RefCell::new(checksum), flash, index })
    }

    /// Get the version.
    #[inline]
    #[must_use = "the version is only read"]
    pub const fn version(&self) -> [u8; 3] { self.index.version() }
}

impl fmt::Debug for Album<'_> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Album").field("version", &self.version()).finish_non_exhaustive()
    }
}
