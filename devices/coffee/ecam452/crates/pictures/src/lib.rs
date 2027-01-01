//! Pictures of the display in its external flash: their places, their index,
//! and how they arrive, see `docs/display-pictures.md`.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(
    clippy::exhaustive_enums,
    clippy::exhaustive_structs,
    reason = "the firmware and the tool for the pictures build and match them"
)]

#[cfg(test)] extern crate alloc;

pub mod album;
pub mod canvas;
pub mod inbox;
pub mod index;
pub mod layer;
pub mod lz4;
pub mod names;
pub mod part;
pub mod sector;
