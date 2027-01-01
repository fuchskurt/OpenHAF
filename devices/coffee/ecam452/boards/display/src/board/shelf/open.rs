//! External flash as the surface uses it: first as memory with the pictures,
//! and from the first changed sector on for commands.
#![expect(unsafe_code, reason = "the pictures have a fixed place in the memory")]

use crate::board::areas;
use core::{ptr::with_exposed_provenance, slice};
use cortex_m::peripheral::MPU;
use ecam_display::checksum::START;
use ecam_model::checksum::Checksum as _;
use ecam_pictures::{
    album::Album,
    sector::{COUNT, LENGTH, Sector},
};
use ecam452_display_chip::{checksum::Checker, flash::Flash};
use static_cell::StaticCell;

/// Place of the flash in the memory.
const PLACE: usize = 0x9000_0000;

/// Bytes of the flash.
const SIZE: usize = LENGTH.strict_mul(COUNT.saturating_cast());

/// Words of a sector.
const WORDS: usize = LENGTH.strict_div(4);

/// Pictures.
static ALBUM: StaticCell<Album<'static>> = StaticCell::new();

/// Calculator of the check values of the pictures.
static CHECKER: StaticCell<Checker> = StaticCell::new();

/// Pictures with the memory that has them.
struct Open {
    /// Pictures.
    album: &'static Album<'static>,
    /// Flash.
    bytes: &'static [u8],
}

/// Flash, and its pictures while they are open.
pub struct Shelf {
    /// Flash, `None` without one.
    flash: Option<Flash>,
    /// Areas of the memory.
    mpu:   MPU,
    /// Pictures, `None` without whole ones and during their installation.
    open:  Option<Open>,
}

impl Shelf {
    /// Get the pictures. Only the owner of the lock of the shelf uses them.
    pub fn album(&self) -> Option<&'static Album<'static>> { self.open.as_ref().map(|own| own.album) }

    /// Close the pictures for good, and get the flash for commands.
    pub fn change(&mut self) -> Option<&mut Flash> {
        if self.open.take().is_some() {
            self.close();
        }
        self.flash.as_mut()
    }

    /// End the use of the flash as memory.
    fn close(&mut self) {
        areas::close_flash(&self.mpu);
        if self.flash.as_mut().and_then(Flash::unmap).is_none() {
            self.flash = None;
        }
    }

    /// Open the pictures of a `flash`.
    pub fn new(mut flash: Option<Flash>, checker: Checker, mpu: MPU) -> Self {
        let is_mapped = flash.as_mut().and_then(Flash::map).is_some();
        let mut own = Self { flash, mpu, open: None };
        if is_mapped {
            areas::open_flash(&own.mpu);
            // SAFETY: the flash is a part of the memory until `change` has
            // taken the album away, and nothing writes it until then.
            let bytes: &'static [u8] = unsafe { slice::from_raw_parts(with_exposed_provenance(PLACE), SIZE) };
            own.open =
                Album::open(bytes, CHECKER.init(checker)).map(|own_album| Open { album: ALBUM.init(own_album), bytes });
            if own.open.is_none() {
                own.close();
            }
        }
        own
    }

    /// Get the check value of a sector.
    pub fn sum(&mut self, sector: Sector, checker: &mut Checker) -> Option<u32> {
        if let Some(own) = self.open.as_ref() {
            let (sectors, _) = own.bytes.as_chunks::<LENGTH>();
            return sectors.get(usize::from(sector.get())).map(|content| checker.crc32(content));
        }
        self.flash.as_mut()?.sum(sector.address(), WORDS, START, checker)
    }

    /// Get the version of the pictures.
    pub fn version(&self) -> Option<[u8; 3]> { self.album().map(Album::version) }
}
