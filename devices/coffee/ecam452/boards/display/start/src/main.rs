//! Starter in the flash of the display board: it brings the surface from the
//! external flash into the RAM, or else the packed firmware that it has itself.

#![cfg_attr(target_arch = "arm", no_std, no_main)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl, integer_casts))]
#![deny(unsafe_code)]

/// Program for the chip.
#[cfg(target_arch = "arm")]
mod chip;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
