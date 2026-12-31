//! Protocol between the desk and its remote control, see `docs/protocol.md`.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, const_try, integer_casts)]
#![expect(clippy::exhaustive_enums, clippy::exhaustive_structs, reason = "both sides build and match the messages")]

mod codec;
pub mod frame;
pub mod reply;
pub mod request;

/// Version of the protocol, which changes with the meaning of a message.
pub const VERSION: u8 = 1;

/// Baud rate of the serial port, which clocks of 64 MHz and 80 MHz divide
/// without a remainder.
pub const BAUD: u32 = 500_000;
