//! Link between the display board and the power board, and what the loader of
//! the display board fixes, see `docs/display-update.md`.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(clippy::exhaustive_enums, clippy::exhaustive_structs, reason = "both boards build and match them")]

#[cfg(test)] extern crate alloc;

pub mod checksum;
pub mod exchange;
pub mod firmware;
pub mod loader;
pub mod seal;
pub mod trial;
pub mod unpack;
pub mod update;
