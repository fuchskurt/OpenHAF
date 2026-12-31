//! Volume of the pulses of the flow meter, as the original firmware has it.
//! The guard has a table of its own.

use ecam_model::demand::Pattern;

/// Volume of a pulse with a pump that never pauses in microlitres, 8 ml for 17
/// pulses.
const FULL: u32 = 470;

/// Get the volume of a pulse with `pattern` in microlitres.
pub const fn pulse(pattern: Pattern) -> u32 {
    match pattern {
        Pattern::Chill
        | Pattern::Direct
        | Pattern::Drain
        | Pattern::Filter
        | Pattern::Full
        | Pattern::Prime
        | Pattern::Retry => FULL,
        Pattern::Clean => 421,
        Pattern::Cold => 222,
        Pattern::ColdRinse => 266,
        Pattern::Cool => 390,
        Pattern::Descale => 372,
        Pattern::Fill | Pattern::Pot => 432,
        Pattern::Rinse => 333,
        Pattern::Soak => 290,
        Pattern::Steam => 111,
        Pattern::SteamStart => 571,
        Pattern::Tea => 410,
        Pattern::Trickle => 231,
        Pattern::Water => 380,
        Pattern::WeakTea => 355,
    }
}

#[cfg(test)]
mod tests {
    use super::pulse;
    use crate::rhythm::Rhythm;
    use core::mem::variant_count;
    use ecam_model::{demand::Pattern, units::Millilitres};

    /// All patterns.
    const PATTERNS: [Pattern; variant_count::<Pattern>()] = [
        Pattern::Chill,
        Pattern::Clean,
        Pattern::Cold,
        Pattern::ColdRinse,
        Pattern::Cool,
        Pattern::Descale,
        Pattern::Direct,
        Pattern::Drain,
        Pattern::Fill,
        Pattern::Filter,
        Pattern::Full,
        Pattern::Pot,
        Pattern::Prime,
        Pattern::Retry,
        Pattern::Rinse,
        Pattern::Soak,
        Pattern::Steam,
        Pattern::SteamStart,
        Pattern::Tea,
        Pattern::Trickle,
        Pattern::Water,
        Pattern::WeakTea,
    ];

    #[test]
    fn guard_and_pump_agree() {
        for pattern in PATTERNS {
            let litre = pulse(pattern).strict_mul(Rhythm::new(pattern, None).count(Millilitres::new(1_000)));
            assert!((995_000..=1_000_000).contains(&litre), "{pattern:?}: {litre} µl");
        }
    }
}
