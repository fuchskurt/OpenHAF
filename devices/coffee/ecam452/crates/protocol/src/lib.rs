//! Messages between the power board, the display board and the radio module.

#![no_std]
#![forbid(unsafe_code)]
// `integer_casts` provides `saturating_cast`, also in constant functions.
#![feature(const_trait_impl, integer_casts)]

#[cfg(test)] extern crate alloc;

mod check;
mod client;
pub mod link;
pub mod machine;
pub mod module;
pub mod packet;
mod passage;
#[cfg(test)] mod test_support;
