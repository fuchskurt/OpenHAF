//! Loader for the display board of the ECAM452, see `docs/display-update.md`.
//!
//! It has no interrupts and no tasks: each pass of its loop does one step, and
//! the watchdog resets it if a step hangs.

#![cfg_attr(target_arch = "arm", no_std, no_main)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl, integer_casts))]
#![deny(unsafe_code)]

/// Program for the chip.
#[cfg(target_arch = "arm")]
mod chip;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
