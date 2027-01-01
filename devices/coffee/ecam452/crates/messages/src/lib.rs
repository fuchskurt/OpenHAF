//! Drinks, recipes, settings, state and requests that the power board and the
//! display board share.

#![no_std]
#![forbid(unsafe_code)]
// `integer_casts` provides `saturating_cast`, also in constant functions.
#![feature(const_trait_impl, integer_casts)]
#![expect(
    clippy::exhaustive_enums,
    clippy::exhaustive_structs,
    reason = "both boards build and match these types: a new field concerns each of them"
)]
#![expect(clippy::pub_use, reason = "function and step are parts of the state")]

#[cfg(test)] extern crate alloc;

pub mod book;
pub mod drink;
pub mod name;
pub mod recipe;
pub mod request;
pub mod setting;
pub mod state;
pub mod values;
