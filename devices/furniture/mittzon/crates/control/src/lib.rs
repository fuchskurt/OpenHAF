//! Movement and protections of a standing desk.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, default_field_values, integer_casts)]
#![expect(
    clippy::exhaustive_enums,
    clippy::exhaustive_structs,
    reason = "the board builds the profile and the tasks build the evidence: a new field concerns them"
)]

#[cfg(test)] extern crate alloc;

pub mod budget;
pub mod desk;
pub mod guard;
pub mod hall;
pub mod liveness;
pub mod obstacle;
pub mod pace;
pub mod profile;
mod run;
pub mod sensors;
pub mod speed;
pub mod stage;
mod window;
