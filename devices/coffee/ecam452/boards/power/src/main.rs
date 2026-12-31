//! Firmware for the power board of the ECAM452.

#![cfg_attr(target_arch = "arm", no_std, no_main)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl, integer_casts))]
#![deny(unsafe_code)]

/// Drivers for the hardware of the board.
#[cfg(target_arch = "arm")]
mod board;
/// Setup of the hardware and start of the tasks.
#[cfg(target_arch = "arm")]
mod start;
/// Tasks of the firmware.
#[cfg(target_arch = "arm")]
mod tasks;
/// Channels between the tasks.
#[cfg(target_arch = "arm")]
mod wires;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
