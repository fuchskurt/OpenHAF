//! Pages of the display of the ECAM452 and its talk with the power board,
//! independent of the chip.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(clippy::exhaustive_enums, clippy::exhaustive_structs, reason = "the firmware matches them")]

#[cfg(test)] extern crate alloc;

pub mod action;
#[cfg(feature = "surface")] mod advice;
#[cfg(feature = "surface")] pub mod boxes;
#[cfg(feature = "surface")] mod brew;
#[cfg(feature = "surface")] mod camera;
pub mod client;
pub mod face;
#[cfg(feature = "surface")] mod film;
mod font;
mod gesture;
mod hand;
pub mod keys;
mod light;
mod line;
mod milk;
#[cfg(feature = "surface")] pub mod pace;
mod pages;
#[cfg(feature = "surface")] pub mod paint;
mod roll;
pub mod scene;
pub mod screen;
mod store;
mod symbol;
pub mod tone;
mod topic;
pub mod touch;
#[cfg(feature = "surface")] pub mod turns;
#[cfg(feature = "surface")] mod vessel;
mod words;
