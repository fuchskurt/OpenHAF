//! Both programs of the display board of the ECAM452: the firmware, which its
//! loader starts in the flash, and with the feature `surface` the program with
//! pictures, which the firmware starts in the RAM.

#![cfg_attr(target_arch = "arm", no_std)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl))]
#![cfg_attr(any(target_arch = "arm", test), feature(integer_casts))]
#![deny(unsafe_code)]

/// Drivers for the hardware of the board.
#[cfg(target_arch = "arm")]
mod board;
#[cfg(any(all(feature = "surface", target_arch = "arm"), test))]
mod logic;
/// Setup of the hardware and start of the tasks.
#[cfg(target_arch = "arm")]
mod start;
/// Tasks of the program.
#[cfg(target_arch = "arm")]
mod tasks;
/// What the tasks share.
#[cfg(target_arch = "arm")]
mod wires;
