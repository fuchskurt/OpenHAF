//! Telegrams between the power board, the control board and the radio module.

#![no_std]
#![forbid(unsafe_code)]
// `integer_casts` provides `saturating_cast`, also in constant functions.
#![feature(const_trait_impl, integer_casts)]

#[cfg(test)] extern crate alloc;

mod answer;
pub mod check;
pub mod exchange;
pub mod frame;
pub mod link;
pub mod machine;
pub mod module;
mod notice;
pub mod packet;
mod radio;
mod recipe;
mod request;
mod status;
#[cfg(test)] mod test_support;
mod tunnel;
