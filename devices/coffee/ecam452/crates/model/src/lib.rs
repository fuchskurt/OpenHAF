//! Units, measurements, demands and faults of the ECAM452 firmware.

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
pub mod demand;
pub mod fault;
pub mod observation;
pub mod record;
pub mod report;
pub mod settings;
pub mod thermistor;
pub mod time;
pub mod units;
pub mod view;
