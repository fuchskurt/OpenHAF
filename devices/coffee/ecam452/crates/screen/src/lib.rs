//! Pages of the display of the ECAM452 and its talk with the power board,
//! independent of the chip.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(clippy::exhaustive_enums, clippy::exhaustive_structs, reason = "the firmware matches them")]

#[cfg(test)] extern crate alloc;

pub mod action;
pub mod client;
pub mod face;
pub mod keys;
mod light;
mod line;
mod pages;
#[cfg(feature = "surface")] pub mod paint;
pub mod scene;
pub mod screen;
mod store;
mod symbol;
pub mod touch;
mod words;
