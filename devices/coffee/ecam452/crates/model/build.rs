//! Computes the readings of the boiler thermistor.
#![expect(clippy::float_arithmetic, reason = "the PC computes the curve with floating-point numbers")]

use core::error::Error;
use std::{env, fs, io, io::Write as _, path::Path};

/// Hottest temperature in °C.
const HOTTEST: u8 = 200;
/// Kelvin at 0 °C.
const ICE: f64 = 273.15;
/// Resistor from the sensor to ground in kΩ.
const DIVIDER: u8 = 10;
/// Sum of 16 conversions with 12 bits at the voltage of the supply.
const WHOLE: f64 = 65_536.0;
/// Coefficients `a` to `d` of `ln R = a + b / T + c / T² + d / T³`, the
/// extended equation of Steinhart and Hart, with `R` in kΩ and `T` in 1000 K.
const CURVE: [f64; 4] = [-10.2452, 5.0607, -0.2291, 0.0119];

/// Get the sum of 16 conversions at `celsius`.
fn sum(celsius: u8) -> f64 {
    let inverse = 1_000.0_f64 / (f64::from(celsius) + ICE);
    let [constant, first, second, third] = CURVE;
    let resistance = third.mul_add(inverse, second).mul_add(inverse, first).mul_add(inverse, constant).exp();
    WHOLE / (resistance / f64::from(DIVIDER) + 1.0)
}

/// Write the readings at 0 to 200 °C in steps of 1 K, two bytes each.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a sum is between 0 and that of the supply"
)]
fn main() -> Result<(), Box<dyn Error>> {
    writeln!(io::stdout().lock(), "cargo::rerun-if-changed=build.rs")?;
    let bytes: Vec<u8> = (0..=HOTTEST).flat_map(|celsius| (sum(celsius).round() as u16).to_le_bytes()).collect();
    fs::write(Path::new(&env::var("OUT_DIR")?).join("thermistor"), bytes)?;
    Ok(())
}
