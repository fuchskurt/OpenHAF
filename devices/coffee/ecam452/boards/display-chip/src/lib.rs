//! Drivers for the display board of the ECAM452, which its loader and its
//! programs use.

#![cfg_attr(target_arch = "arm", no_std)]
#![cfg_attr(target_arch = "arm", feature(const_trait_impl, integer_casts))]
#![deny(unsafe_code)]
#![cfg_attr(
    target_arch = "arm",
    expect(clippy::exhaustive_enums, clippy::exhaustive_structs, reason = "both programs use them")
)]

#[cfg(target_arch = "arm")] pub mod checksum;
#[cfg(target_arch = "arm")] pub mod clock;
#[cfg(target_arch = "arm")] pub mod flash;
#[cfg(target_arch = "arm")] pub mod link;
#[cfg(target_arch = "arm")] pub mod mark;
#[cfg(target_arch = "arm")] pub mod parts;
#[cfg(target_arch = "arm")] pub mod pins;
#[cfg(target_arch = "arm")] pub mod supply;
#[cfg(target_arch = "arm")] pub mod version;
#[cfg(target_arch = "arm")] pub mod watchdog;
