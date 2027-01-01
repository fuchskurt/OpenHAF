//! Messages between the radio module and the firmware of the display board. The
//! power board passes them in the kinds 07 and 87 without a look, see
//! `docs/display-module.md`.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(clippy::exhaustive_enums, clippy::exhaustive_structs, reason = "the firmware builds and matches them")]

#[cfg(test)] extern crate alloc;

pub mod answer;
pub mod desk;
pub mod news;
pub mod request;
pub mod text;
pub mod tile;
