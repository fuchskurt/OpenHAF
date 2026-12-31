//! Runs the firmware on the PC with a simulated machine and with its faults.

#![forbid(unsafe_code)]
#![cfg_attr(test, feature(const_trait_impl, integer_casts))]

#[cfg(test)] extern crate alloc;

#[cfg(test)] mod bench;
#[cfg(test)] mod board;
#[cfg(test)] mod boiler;
#[cfg(test)] mod defect;
#[cfg(test)] mod eeprom;
#[cfg(test)] mod loads;
#[cfg(test)] mod machine;
#[cfg(test)] mod monitor;
#[cfg(test)] mod random;
#[cfg(test)] mod tests;
#[cfg(test)] mod unit;
#[cfg(test)] mod water;
