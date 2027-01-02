//! Loader for the power board of the ECAM452, see `docs/update.md`.
//!
//! It has no interrupts and no tasks: it waits for one byte after the other,
//! and the watchdog resets it if a peripheral hangs. The chip runs with its
//! 16 MHz after a reset.

#![cfg_attr(target_arch = "arm", no_std, no_main)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl, integer_casts))]
#![deny(unsafe_code)]

/// Hardware of the chip.
#[cfg(target_arch = "arm")]
mod chip;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
