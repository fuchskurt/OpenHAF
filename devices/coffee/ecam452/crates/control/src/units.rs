//! Quantities of the actuators.

/// Get `value` times `part` by `whole`, saturated.
#[inline(never)]
#[must_use = "the share is only computed"]
pub fn scaled(value: i32, part: i32, whole: i32) -> i32 { value.saturating_mul(part).checked_div(whole).unwrap_or(0) }
