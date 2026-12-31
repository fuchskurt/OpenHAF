mod faults;
mod homing;
mod learning;
mod limits;
mod movement;
mod obstacles;
mod supply;

use crate::bench::Bench;
use controller::PROFILE;
use deskshift_model::{legs::Legs, units::Height};

/// Create a level desk at `steps` that knows its position and has run for 0.2
/// s.
fn level(steps: i32) -> Bench {
    let mut bench = Bench::new(&PROFILE, Legs::both(steps.into()), Some(Legs::both(steps)));
    bench.run(200);
    bench
}

/// Get a height in millimetres.
const fn mm(height: u16) -> Height { Height::from_millimetres(height) }
