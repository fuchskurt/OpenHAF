//! Firmware for the controller of the MITTZON with the STM32G070CB.

#![cfg_attr(target_arch = "arm", no_std, no_main)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl, impl_trait_in_assoc_type, integer_casts))]
#![deny(unsafe_code)]

/// Drivers for the hardware of the board.
#[cfg(target_arch = "arm")]
mod board;
/// Hardware setup and start of the tasks.
#[cfg(target_arch = "arm")]
mod start;
/// Firmware tasks.
#[cfg(target_arch = "arm")]
mod tasks;

/// Empty entry point for the host.
#[cfg(not(target_arch = "arm"))]
const fn main() {}
