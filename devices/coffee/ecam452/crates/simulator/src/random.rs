//! Numbers that look random and are the same in each run.

/// Generator of numbers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Random(u64);

impl Random {
    /// Get a number from `low` to `high`.
    pub fn between(&mut self, low: u32, high: u32) -> u32 {
        let count = u64::from(high.saturating_sub(low)).saturating_add(1);
        low.saturating_add(self.next().checked_rem(count).unwrap_or(0).saturating_cast())
    }

    /// Create a generator, whose numbers follow from `seed`.
    pub fn new(seed: u32) -> Self { Self(seed.into()) }

    /// Get the next number.
    pub const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let first = (self.0 ^ self.0.wrapping_shr(30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let second = (first ^ first.wrapping_shr(27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        second ^ second.wrapping_shr(31)
    }
}
