//! Access to the parameters in the EEPROM of the machine.

#![no_std]
#![forbid(unsafe_code)]
// `integer_casts` provides `saturating_cast`, also in constant functions.
#![feature(const_trait_impl, integer_casts)]

#[cfg(test)] extern crate alloc;

pub mod groups;
pub mod id;
pub mod image;
mod limits;
pub mod page;
pub mod parameters;
mod table;
pub mod writer;
