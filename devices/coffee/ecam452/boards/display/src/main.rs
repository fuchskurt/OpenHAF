//! Firmware for the display board of the ECAM452.
//!
//! Its loader starts it in the flash. One loop exchanges blocks with the power
//! board, reads the touch panel and answers the messages of an update.

#![cfg_attr(target_arch = "arm", no_std, no_main)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl, integer_casts))]
#![deny(unsafe_code)]

/// Loop and start.
#[cfg(target_arch = "arm")]
mod chip;
/// Content of the display.
#[cfg(target_arch = "arm")]
mod page;
/// Display and its timing.
#[cfg(target_arch = "arm")]
mod panel;
/// Picture in the RAM.
#[cfg(target_arch = "arm")]
mod picture;
/// Touch panel.
#[cfg(target_arch = "arm")]
mod touch;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
