//! Units, commands, measurements and faults of a standing desk.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(
    clippy::exhaustive_enums,
    clippy::exhaustive_structs,
    reason = "the crates of the firmware build and match these types: a new field concerns each of them"
)]

pub mod checksum;
pub mod command;
pub mod fault;
pub mod legs;
pub mod observation;
pub mod settings;
pub mod time;
pub mod units;
