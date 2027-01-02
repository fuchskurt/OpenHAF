//! Version in the seal of the starter, which the loader has checked.
#![expect(unsafe_code, reason = "the seal has a fixed place in the flash")]

use core::ptr::with_exposed_provenance;
use ecam_display::seal::{FIRMWARE, Label, SEAL, Word};

/// Get the version, `None` without a seal.
#[inline]
#[must_use = "the version is only read"]
pub fn read() -> Option<[u8; 3]> {
    let place = with_exposed_provenance::<Word>(FIRMWARE.saturating_add(SEAL).saturating_cast());
    // SAFETY: the address is in the flash of the processor.
    Label::from_seal(unsafe { place.read() }).map(Label::version)
}
