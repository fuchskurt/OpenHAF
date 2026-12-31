//! Tasks, channels and storage of a standing desk.

#![no_std]
#![forbid(unsafe_code)]
#![feature(array_try_from_fn, const_trait_impl, integer_casts)]
#![expect(
    clippy::exhaustive_enums,
    clippy::exhaustive_structs,
    reason = "the board crate builds the parts and takes the ports apart: a new field concerns it"
)]

#[cfg(test)] extern crate alloc;

pub mod board;
pub mod channels;
mod office;
pub mod storage;
pub mod tasks;
#[cfg(test)] mod test_support;
