//! Programs of the machine, from standby to a finished beverage.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, default_field_values, integer_casts)]
#![expect(clippy::pub_use, reason = "the crate has one flat interface")]

#[cfg(test)] extern crate alloc;

mod beverage;
mod chamber;
mod grounds;
mod input;
mod ledger;
mod meter;
mod panel;
mod phase;
mod program;
mod running;
mod session;
mod statistics;
mod steps;
mod supply;

#[cfg(test)] mod tests;

pub use crate::{input::Events, session::Session};
