//! Actuators, boiler control and protections of the power board.

#![no_std]
#![forbid(unsafe_code)]
// `integer_casts` provides `saturating_cast`, also in constant functions.
#![feature(const_trait_impl, integer_casts)]
#![cfg_attr(test, feature(variant_count))]
#![expect(
    clippy::exhaustive_enums,
    clippy::exhaustive_structs,
    reason = "the board builds the measurements and takes the outputs apart: a new field concerns it"
)]

#[cfg(test)] extern crate alloc;

pub mod brew;
mod evaporation;
mod flow;
pub mod fresh;
pub mod grinder;
pub mod guard;
mod heater;
pub mod inputs;
mod job;
pub mod liveness;
pub mod machinery;
pub mod mains;
pub mod mean;
pub mod pulses;
mod pump;
pub mod rhythm;
mod tank;
#[cfg(test)] mod test_support;
pub mod units;
pub mod waves;
