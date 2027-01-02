//! Pages of the display of the ECAM452 and its talk with the power board,
//! independent of the chip.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(clippy::exhaustive_enums, clippy::exhaustive_structs, reason = "the firmware matches them")]

#[cfg(test)] extern crate alloc;

pub mod action;
#[cfg(feature = "surface")] mod advice;
pub mod client;
pub mod draw;
pub mod films;
pub mod input;
mod light;
mod pages;
pub mod screen;
mod store;
pub mod tone;
mod topic;
mod words;
