//! Firmware in the flash of the processor, which the loader starts.

#![cfg_attr(target_arch = "arm", no_std, no_main)]

use ecam452_display as _;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
