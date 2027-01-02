//! Tasks of the program.

pub mod light;
pub mod link;
pub mod screen;
#[cfg_attr(feature = "surface", path = "tasks/sound/soft.rs")]
#[cfg_attr(not(feature = "surface"), path = "tasks/sound/usual.rs")]
pub mod sound;
pub mod store;
pub mod supervisor;
pub mod touch;
