//! What a page is made of: shapes, texts and symbols, and the places that
//! change.

#[cfg(feature = "surface")] pub mod boxes;
pub mod face;
pub(crate) mod font;
pub(crate) mod line;
#[cfg(feature = "surface")] pub mod paint;
pub mod scene;
pub(crate) mod symbol;
