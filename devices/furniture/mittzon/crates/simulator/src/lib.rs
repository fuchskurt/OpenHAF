//! Simulated desk for the tests of movement and protections.

#![forbid(unsafe_code)]
#![feature(integer_casts)]
#![expect(clippy::exhaustive_enums, reason = "the tests know each defect")]

pub mod bench;
pub mod leg;
#[cfg(test)] mod tests;
