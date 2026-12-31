//! Numbers of the values in the original firmware.

use ecam_model::record::Parameter;

/// Variant of the machine: bit 6 saves energy.
pub const VARIANT: Parameter = Parameter::new(2);
/// Whether the machine has never been filled.
pub const NEW: Parameter = Parameter::new(3);
/// Whether the first rinse is due.
pub const FIRST_RINSE: Parameter = Parameter::new(4);
/// Switches: bit 4 saves energy, bit 7 is the water filter.
pub const SWITCHES: Parameter = Parameter::new(0x12);
/// Fill level of the grounds container in percent.
pub const GROUNDS_SHARE: Parameter = Parameter::new(0x14);
/// Coffees until the grounds container is full.
pub const GROUNDS_LEFT: Parameter = Parameter::new(0x15);
/// Limescale in percent.
pub const SCALE_SHARE: Parameter = Parameter::new(0x16);
/// Switches of the radio module.
pub const RADIO: Parameter = Parameter::new(0x1B);
/// Use of the water filter in percent.
pub const FILTER_SHARE: Parameter = Parameter::new(0x1E);
/// Limescale since the last descaling.
pub const SCALE: Parameter = Parameter::new(1_000);
/// Content of the grounds container.
pub const GROUNDS: Parameter = Parameter::new(1_001);
/// Descalings.
pub const DESCALINGS: Parameter = Parameter::new(1_002);
/// Pulses of all water.
pub const WATER: Parameter = Parameter::new(1_003);
/// Changes of the water filter.
pub const FILTERS: Parameter = Parameter::new(1_004);
/// Pulses through the water filter.
pub const FILTER: Parameter = Parameter::new(1_005);
/// Hardness with a mark if it was ever changed.
pub const HARDNESS: Parameter = Parameter::new(1_006);
/// Beverages with a due descaling.
pub const OVERDUE: Parameter = Parameter::new(1_007);
/// Cleanings of the milk circuit.
pub const CLEANINGS: Parameter = Parameter::new(1_010);
/// Rinses.
pub const RINSES: Parameter = Parameter::new(1_013);
/// Cleanings of the brew unit.
pub const BREW_CLEANINGS: Parameter = Parameter::new(1_014);
/// Whether a descaling is not finished.
pub const DESCALING: Parameter = Parameter::new(7_005);
/// Brewings since the last cleaning of the brew unit.
pub const BREWINGS: Parameter = Parameter::new(7_026);
/// Cold brewings since the last cleaning of the brew unit.
pub const COLD_BREWINGS: Parameter = Parameter::new(7_027);
/// Energy of the boiler in watt hours.
pub const ENERGY: Parameter = Parameter::new(8_000);
/// Coffee from the grinder in 0.1 g.
pub const BEANS: Parameter = Parameter::new(8_001);
/// Minutes in which the machine was on.
pub const MINUTES: Parameter = Parameter::new(8_002);
/// How often the machine was switched on.
pub const STARTS: Parameter = Parameter::new(8_003);
/// Pulses of the water for rinses and cleaning.
pub const RINSED: Parameter = Parameter::new(8_004);
/// Cups that were brewed with cold water.
pub const COLD_BREWS: Parameter = Parameter::new(8_005);
