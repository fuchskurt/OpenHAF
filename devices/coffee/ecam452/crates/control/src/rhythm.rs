//! Rhythms of the pump, the table 0x0801AC30 of the original firmware.

use ecam_model::{demand::Pattern, units::Millilitres};

/// Longest half wave in µs of a mains of 60 Hz.
const FAST: u16 = 9_089;
/// Water that the tank still holds when its level is low.
const RESERVE: Millilitres = Millilitres::new(160);
/// The same for the slow end of the descaling and for emptying the machine.
const LAST_RESERVE: Millilitres = Millilitres::new(360);

/// Flow that a job needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Check {
    /// Flow meter pulses that each window needs.
    pub pulses: u32,
    /// Length of the windows in milliseconds.
    pub window: u32,
}

/// Properties of a pattern.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rhythm {
    /// Flow that the job needs, `None` for a circuit that is still empty.
    pub check:  Option<Check>,
    /// Half waves with the pump on, at the start of each period. Even, as the
    /// pump works on half waves of one polarity.
    pub on:     u16,
    /// Half waves of a period.
    pub period: u16,
    /// Pulses of the flow meter for a volume in millilitres. The meter misses
    /// water at low flow.
    pub pulses: (u16, u16),
}

impl Rhythm {
    /// Create a pattern whose windows of `window` ms need `least` pulses.
    const fn checked(on: u16, period: u16, pulses: (u16, u16), least: u32, window: u32) -> Self {
        Self { check: Some(Check { pulses: least, window }), on, period, pulses }
    }

    /// Get the pulses of `volume`.
    #[inline]
    #[must_use = "the count is only computed"]
    pub fn count(self, volume: Millilitres) -> u32 {
        let (pulses, millilitres) = self.pulses;
        // nonzero: the table has no volume of 0.
        u32::from(volume.get()).saturating_mul(pulses.into()).checked_div(millilitres.into()).unwrap_or(0)
    }

    /// Create a pattern with every half wave and without a check.
    const fn filling() -> Self { Self { check: None, on: 4, period: 4, pulses: (17, 8) } }

    /// Whether the pump never pauses.
    #[inline]
    #[must_use = "the rhythm is only read"]
    pub const fn is_continuous(self) -> bool { self.on >= self.period }

    /// Get the volume of `pulses` in microlitres.
    #[inline]
    #[must_use = "the volume is only computed"]
    pub fn microlitres(self, pulses: u32) -> i32 {
        let (count, millilitres) = self.pulses;
        let whole = pulses.saturating_mul(millilitres.into()).saturating_mul(1_000);
        // nonzero: the table has no pulse count of 0.
        whole.checked_div(count.into()).unwrap_or(0).saturating_cast()
    }

    /// Get the properties of `pattern` with half waves of `half_wave` µs.
    #[inline]
    #[must_use = "the rhythm is only made"]
    pub const fn new(pattern: Pattern, half_wave: Option<u16>) -> Self {
        match pattern {
            Pattern::Chill | Pattern::Filter => Self::checked(4, 4, (17, 8), 3, 5_000),
            Pattern::Clean => Self::checked(126, 250, (19, 8), 3, 2_000),
            Pattern::Cold => Self::checked(4, 22, (18, 4), 3, 2_353),
            Pattern::ColdRinse => Self::checked(6, 20, (15, 4), 3, 2_000),
            Pattern::Cool => Self::checked(16, 32, (41, 16), 3, 2_000),
            Pattern::Descale => Self::checked(12, 26, (43, 16), 3, 2_000),
            Pattern::Direct => Self::checked(4, 4, (17, 8), 2, 1_250),
            Pattern::Drain | Pattern::Prime | Pattern::Retry => Self::filling(),
            Pattern::Fill => Self::checked(32, 40, (37, 16), 3, 2_000),
            Pattern::Full => Self::checked(4, 4, (17, 8), 2, 3_500),
            Pattern::Pot => match half_wave {
                Some(..=FAST) => Self::checked(250, 625, (37, 16), 2, 5_000),
                Some(_) | None => Self::checked(200, 500, (37, 16), 2, 5_000),
            },
            Pattern::Rinse => Self::checked(10, 20, (6, 2), 3, 2_000),
            Pattern::Soak => Self::checked(12, 50, (55, 16), 3, 2_000),
            Pattern::Steam => Self::checked(4, 60, (9, 1), 2, 4_000),
            Pattern::SteamStart => Self::checked(16, 26, (7, 4), 2, 2_000),
            Pattern::Tea => Self::checked(12, 20, (39, 16), 3, 2_000),
            // A weak pump does not reach the 2 s of the original.
            Pattern::Trickle => Self::checked(8, 90, (69, 16), 3, 4_000),
            Pattern::Water => Self::checked(10, 20, (21, 8), 3, 2_000),
            Pattern::WeakTea => Self::checked(8, 20, (45, 16), 3, 2_000),
        }
    }

    /// Get the volume of `pulses`.
    #[inline(never)]
    #[must_use = "the volume is only computed"]
    pub fn volume(self, pulses: u32) -> Millilitres {
        let (count, millilitres) = self.pulses;
        // nonzero: the table has no pulse count of 0.
        Millilitres::new(
            pulses.saturating_mul(millilitres.into()).checked_div(count.into()).unwrap_or(0).saturating_cast(),
        )
    }
}

/// Get the water that a job with `pattern` may take below the low level.
/// `is_last` tells whether it empties the tank.
#[inline]
#[must_use = "the reserve is only read"]
pub const fn reserve(pattern: Pattern, is_last: bool) -> Millilitres {
    match (pattern, is_last) {
        (Pattern::Drain, _) | (Pattern::Trickle, true) => LAST_RESERVE,
        _ => RESERVE,
    }
}

#[cfg(test)]
mod tests {
    use super::{Rhythm, reserve};
    use ecam_model::{demand::Pattern, units::Millilitres};

    #[test]
    fn amounts_are_whole_pulses() {
        for (pattern, volume, pulses, back) in [
            (Pattern::Clean, 100, 237, 99),
            (Pattern::Cold, 1_000, 4_500, 1_000),
            (Pattern::Tea, 1_000, 2_437, 999),
            (Pattern::Full, 11, 23, 10),
            (Pattern::Retry, 38, 80, 37),
        ] {
            let rhythm = Rhythm::new(pattern, None);
            assert_eq!(rhythm.count(Millilitres::new(volume)), pulses, "{pattern:?}");
            assert_eq!(rhythm.volume(pulses), Millilitres::new(back), "{pattern:?}, as the original shows it");
        }
        assert_eq!(Rhythm::new(Pattern::Full, None).volume(u32::MAX), Millilitres::new(u16::MAX), "saturated");
    }

    #[test]
    fn the_coffee_pot_has_a_rhythm_for_each_mains() {
        for (half_wave, period) in [(8_333, 625), (9_089, 625), (9_090, 500), (10_000, 500)] {
            assert_eq!(Rhythm::new(Pattern::Pot, Some(half_wave)).period, period, "{half_wave} µs");
        }
    }

    #[test]
    fn only_the_end_of_the_tank_has_the_large_reserve() {
        assert_eq!(reserve(Pattern::Trickle, false).get(), 160, "descaling in drops");
        assert_eq!(reserve(Pattern::Trickle, true).get(), 360, "its end");
        assert_eq!(reserve(Pattern::Drain, false).get(), 360, "emptying the machine");
        assert_eq!(reserve(Pattern::Prime, true).get(), 160, "the first filling");
    }
}
