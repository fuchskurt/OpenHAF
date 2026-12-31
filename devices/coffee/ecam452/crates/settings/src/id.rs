//! Identifiers of the parameters.

use crate::table::RANGES;

/// Identifier of a parameter inside the firmware. The telegrams use external
/// identifiers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Id(u16);

impl Id {
    /// Code for the time until the machine turns itself off, 0 to 3.
    pub const AUTO_OFF: Self = Self(17);
    /// Edges that the brew unit runs on after a stop on its way to the removal.
    pub const COAST: Self = Self(42);
    /// The same after a missing pressure, down to a position, and up.
    pub const COASTS: [Self; 3] = [Self(43), Self(44), Self(45)];
    /// Coffee temperature, 0 to 2.
    pub const COFFEE_TEMPERATURE: Self = Self(16);
    /// Empty stroke of the brew unit, 0 if unknown.
    pub const EMPTY_STROKE: Self = Self(13);
    /// Last fault.
    pub const FAULT: Self = Self(60);
    /// Bit 0: the next rinse is the first one after filling.
    pub const FILLED: Self = Self(4);
    /// Counter of the water filter.
    pub const FILTER: Self = Self(1005);
    /// Used share of the water filter in percent.
    pub const FILTER_PERCENT: Self = Self(30);
    /// First empty stroke of the brew unit.
    pub const FIRST_STROKE: Self = Self(15);
    /// Flags: bit 4 saves energy, bit 7 stands for a water filter.
    pub const FLAGS: Self = Self(18);
    /// Doses of the last two grindings.
    pub const GRINDING_DOSES: [Self; 2] = [Self(54), Self(55)];
    /// Last grinding rate.
    pub const GRINDING_RATE: Self = Self(59);
    /// Thicknesses of the last two grindings.
    pub const GRINDING_THICKNESSES: [Self; 2] = [Self(50), Self(51)];
    /// Times of the last two grindings.
    pub const GRINDING_TIMES: [Self; 2] = [Self(52), Self(53)];
    /// Content of the grounds container.
    pub const GROUNDS: Self = Self(1001);
    /// Content of the grounds container in percent.
    pub const GROUNDS_PERCENT: Self = Self(20);
    /// Portions that fit into the grounds container.
    pub const GROUNDS_PORTIONS: Self = Self(21);
    /// Water hardness, 0 to 3.
    pub const HARDNESS: Self = Self(5);
    /// Water hardness, and whether it was ever changed.
    pub const HARDNESS_HISTORY: Self = Self(1006);
    /// Identity of the machine.
    pub const IDENTITY: [Self; 5] = [Self(500), Self(501), Self(502), Self(503), Self(504)];
    /// Whether a descaling has not been finished.
    pub const INTERRUPTED: Self = Self(7005);
    /// Radio module: bit 0 turns it on, bit 1 lets it control the machine.
    pub const RADIO: Self = Self(27);
    /// Learned water between the full and the low tank: number and sum.
    pub const RESERVE: Self = Self(19);
    /// Counter of the water since the last descaling.
    pub const SCALE: Self = Self(1000);
    /// Water since the last descaling in percent of the limit.
    pub const SCALE_PERCENT: Self = Self(22);
    /// Bit 0: the machine has never been filled.
    pub const START: Self = Self(3);
    /// Whether switching on rinses with water.
    pub const START_RINSE: Self = Self(26);
    /// Number of strokes and their sum, for the average.
    pub const STROKE_AVERAGE: Self = Self(14);
    /// Tolerance of the brew unit.
    pub const TOLERANCE: Self = Self(12);
    /// Variant of the machine: bit 6 is the default of the energy saving.
    pub const VARIANT: Self = Self(2);

    /// Get the identifier for an `external` one.
    #[inline]
    #[must_use = "the identifier is only looked up"]
    pub fn from_external(external: u16) -> Option<Self> {
        RANGES.into_iter().find_map(|[first, id, count]| {
            let offset = external.checked_sub(first).filter(|&offset| offset < count)?;
            Some(Self(id.saturating_add(offset)))
        })
    }

    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Whether the parameter is part of the identification of the EEPROM.
    pub(crate) const fn is_magic(self) -> bool { self.0 <= 1 }

    /// Create an identifier.
    pub(crate) const fn new(number: u16) -> Self { Self(number) }
}

#[cfg(test)]
mod tests {
    use super::Id;

    #[test]
    fn external_identifiers_find_their_parameter() {
        for (external, id) in [
            (50, Id::HARDNESS),
            (61, Id::COFFEE_TEMPERATURE),
            (62, Id::AUTO_OFF),
            (63, Id::FLAGS),
            (45, Id::RADIO),
            (100, Id::SCALE),
            (101, Id::GROUNDS),
            (109, Id::FILTER),
            (3_089, Id(2_079)),
            (23_046, Id(3_034)),
            (63_005, Id(5_005)),
        ] {
            assert_eq!(Id::from_external(external), Some(id), "{external}");
        }
        for external in [3, 29, 46, 59, 198, 2_999, 3_090, 23_069, 43_006, 63_006, u16::MAX] {
            assert_eq!(Id::from_external(external), None, "{external} is unknown");
        }
    }
}
