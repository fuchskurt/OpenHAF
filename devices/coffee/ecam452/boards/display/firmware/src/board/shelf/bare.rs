//! External flash as the firmware uses it: only for commands.

use ecam_display::checksum::START;
use ecam_pictures::{
    index::Head,
    sector::{LENGTH, Sector},
};
use ecam452_display_chip::{checksum::Checker, flash::Flash};

/// Words of a sector.
const WORDS: usize = LENGTH.strict_div(4);

/// Words of the head of the index.
const HEAD: usize = 8;

/// Flash, `None` without one.
pub struct Shelf {
    /// Flash.
    flash:   Option<Flash>,
    /// Version of the pictures, `None` without a whole index.
    version: Option<[u8; 3]>,
}

impl Shelf {
    /// Get the flash for commands.
    pub const fn change(&mut self) -> Option<&mut Flash> { self.flash.as_mut() }

    /// Keep the `flash`, and look for an index.
    pub fn new(mut flash: Option<Flash>, mut checker: Checker) -> Self {
        let version = flash.as_mut().and_then(|own| find(own, &mut checker));
        Self { flash, version }
    }

    /// Get the check value of a sector.
    pub fn sum(&mut self, sector: Sector, checker: &mut Checker) -> Option<u32> {
        self.flash.as_mut()?.sum(sector.address(), WORDS, START, checker)
    }

    /// Get the version of the pictures.
    pub const fn version(&self) -> Option<[u8; 3]> { self.version }
}

/// Get the version in a whole index.
fn find(flash: &mut Flash, checker: &mut Checker) -> Option<[u8; 3]> {
    let mut words = [[0; 4]; HEAD];
    flash.read(0, &mut words)?;
    let Head { length, sum, version } = Head::read(words.as_flattened().as_array()?)?;
    let count = length.checked_div(4)?.checked_sub(1)?;
    (flash.sum(4, count, START, checker)? == sum).then_some(version)
}
