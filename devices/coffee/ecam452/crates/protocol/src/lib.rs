//! Messages between the power board, the display board and the radio module.

#![no_std]
#![forbid(unsafe_code)]
// `integer_casts` provides `saturating_cast`, also in constant functions.
#![feature(const_trait_impl, integer_casts)]

#[cfg(test)] extern crate alloc;

pub mod link;
pub mod machine;
mod message;
pub mod module;
pub mod packet;
mod passage;
mod recipe;
#[cfg(test)] mod test_support;
