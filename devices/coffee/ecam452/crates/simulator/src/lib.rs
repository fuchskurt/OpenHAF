//! Runs the firmware with a simulated machine: in tests with its faults, and
//! for a display that a person uses.

#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![cfg_attr(not(test), expect(dead_code, reason = "only the tests break the machine and check it"))]

extern crate alloc;

mod bench;
mod board;
mod boiler;
mod defect;
mod eeprom;
mod example;
mod home;
mod loads;
mod machine;
mod monitor;
pub mod play;
mod random;
#[cfg(test)] mod tests;
mod unit;
mod water;
