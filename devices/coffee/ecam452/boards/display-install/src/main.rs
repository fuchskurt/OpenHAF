//! Writes the loader of the display board, see `docs/display-update.md`.
//!
//! A probe starts it in the RAM. It tells each step over RTT.

#![cfg_attr(target_arch = "arm", no_std, no_main)]
#![deny(unsafe_code)]

/// Steps of the installation.
#[cfg(target_arch = "arm")]
mod chip;
/// Flash of the processor.
#[cfg(target_arch = "arm")]
mod flash;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
