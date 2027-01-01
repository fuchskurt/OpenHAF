//! Surface of the display with a simulated machine as a WebAssembly module,
//! which `page.html` shows.

#![cfg_attr(any(target_arch = "wasm32", test), feature(const_trait_impl, integer_casts))]
#![deny(unsafe_code)]

#[cfg(any(target_arch = "wasm32", test))]
mod checksum;
/// Functions that the page calls.
#[cfg(target_arch = "wasm32")]
mod exports;
#[cfg(any(target_arch = "wasm32", test))]
mod file;
/// Display with its machine.
#[cfg(target_arch = "wasm32")]
mod stage;
