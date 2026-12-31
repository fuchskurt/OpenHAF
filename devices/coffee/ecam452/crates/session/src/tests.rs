//! Tests of the programs on a simple machine.

mod care;
mod faults;
mod machine;
mod programs;
mod safety;
mod steam;
mod waiting;

use machine::{BREW_PATH, Machine, OUTLET_PATH, STEP, are_motors_off, espresso, is_off, is_still};
