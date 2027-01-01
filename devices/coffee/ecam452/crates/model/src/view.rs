//! State of the machine as the display board and the radio module see it.

use crate::{fault::Fault, units::Millilitres};

/// Amounts of a drink.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_structs, reason = "all amounts of a recipe")]
pub struct Amounts {
    /// Coffee.
    pub coffee: Millilitres,
    /// Milk time in tenths of a second.
    pub milk:   u16,
    /// Hot water.
    pub water:  Millilitres,
}

/// Alarm of the state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Alarm {
    /// The water in the tank is low.
    WaterLow        = 0,
    /// The grounds container is full.
    GroundsFull     = 1,
    /// The machine needs descaling.
    Descale         = 2,
    /// The water filter is used up.
    Filter          = 3,
    /// The coffee is ground too fine.
    TooFine         = 4,
    /// No beans.
    BeansEmpty      = 5,
    /// The machine needs service.
    Service         = 6,
    /// The boiler sensor or the boiler is broken.
    BoilerSensor    = 7,
    /// Too much coffee in the brew unit.
    TooMuchCoffee   = 8,
    /// The brew unit does not move as it should.
    BrewUnit        = 9,
    /// No water flows.
    WaterCircuit    = 12,
    /// The tank is missing.
    TankMissing     = 13,
    /// The milk container was used and has to be cleaned.
    MilkDirty       = 14,
    /// The grounds container with the drip tray is missing.
    DrawerMissing   = 15,
    /// Input PB12 is high, its usual level.
    Usual           = 16,
    /// The brew unit is missing.
    BrewUnitMissing = 19,
    /// The program waits for the user.
    Waiting         = 20,
    /// The radio module is missing.
    Module          = 26,
    /// The EEPROM keeps no changes.
    Storage         = 29,
}

/// Set of alarms, four bytes in the order of the state.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Alarms(u32);

impl Alarms {
    /// Get the four bytes of the state.
    #[inline]
    #[must_use = "the alarms are only read"]
    pub const fn bytes(self) -> [u8; 4] { self.0.to_le_bytes() }

    /// Whether `alarm` is set.
    #[inline]
    #[must_use = "the alarms are only read"]
    pub const fn contains(self, alarm: Alarm) -> bool { self.0 & bit(alarm) != 0 }

    /// Create from the four bytes of the state.
    #[inline]
    #[must_use = "the alarms are only read"]
    pub const fn from_bytes(bytes: [u8; 4]) -> Self { Self(u32::from_le_bytes(bytes)) }

    /// Set or clear `alarm`.
    #[inline]
    pub const fn set(&mut self, alarm: Alarm, is_on: bool) {
        if is_on {
            self.0 |= bit(alarm);
        } else {
            self.0 &= !bit(alarm);
        }
    }
}

/// What the machine does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Function {
    /// Waits for the mains after the plug was put in.
    #[default]
    Start     = 0x00,
    /// Makes a drink.
    Drink     = 0x01,
    /// Waits for a drink or a program.
    Ready     = 0x67,
    /// Standby.
    Standby   = 0x69,
    /// Switches on.
    SwitchOn  = 0x6A,
    /// Switches off.
    SwitchOff = 0x6B,
    /// First filling of a new or emptied machine.
    Filling   = 0x6C,
    /// Rinse.
    Rinse     = 0x6D,
    /// Cleaning of the milk container.
    Cleaning  = 0x6E,
    /// Descaling.
    Descaling = 0x6F,
    /// Way out of a blocked brew unit.
    Blocked   = 0x70,
    /// Activation of a new water filter.
    Filter    = 0x71,
    /// Settings of the factory.
    Restore   = 0x72,
    /// Way out of a missing brew unit.
    Missing   = 0x73,
    /// Emptying of the water circuit.
    Emptying  = 0x74,
    /// Way out of a water circuit without water.
    NoWater   = 0x75,
    /// Removal of the brew unit for cleaning.
    Removal   = 0x79,
}

impl Function {
    /// All functions.
    pub const ALL: [Self; 17] = [
        Self::Start,
        Self::Drink,
        Self::Ready,
        Self::Standby,
        Self::SwitchOn,
        Self::SwitchOff,
        Self::Filling,
        Self::Rinse,
        Self::Cleaning,
        Self::Descaling,
        Self::Blocked,
        Self::Filter,
        Self::Restore,
        Self::Missing,
        Self::Emptying,
        Self::NoWater,
        Self::Removal,
    ];

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    #[inline]
    #[must_use = "the code is only read"]
    pub const fn code(self) -> u8 { self as u8 }

    /// Get the function with a `code`, `None` if there is no such one.
    #[inline]
    #[must_use = "the function is only read"]
    pub fn from_code(code: u8) -> Option<Self> { Self::ALL.into_iter().find(|own| own.code() == code) }

    /// Whether a request can start it. The machine begins the others itself.
    #[inline]
    #[must_use = "the function is only read"]
    pub const fn is_program(self) -> bool {
        match self {
            Self::Cleaning
            | Self::Descaling
            | Self::Emptying
            | Self::Filter
            | Self::Removal
            | Self::Restore
            | Self::Rinse
            | Self::SwitchOff
            | Self::SwitchOn => true,
            Self::Blocked
            | Self::Drink
            | Self::Filling
            | Self::Missing
            | Self::NoWater
            | Self::Ready
            | Self::Standby
            | Self::Start => false,
        }
    }
}

/// What the running program does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Step {
    /// No program runs.
    #[default]
    None    = 0,
    /// The boiler heats up.
    Heat    = 1,
    /// The grinder works.
    Grind   = 2,
    /// The brew unit moves.
    Move    = 3,
    /// The first water soaks the coffee.
    Infuse  = 4,
    /// Coffee flows.
    Brew    = 5,
    /// Milk flows.
    Milk    = 6,
    /// Water for the cup flows.
    Water   = 7,
    /// Water rinses or fills the machine.
    Rinse   = 8,
    /// The solution works against the limescale.
    Descale = 9,
    /// The pump blows the water out, or the boiler dries.
    Empty   = 10,
    /// The pressure falls, and the brew unit goes home.
    Finish  = 11,
    /// The program waits for the user, and its question tells for what.
    Wait    = 12,
    /// The last amount has flowed, and the user may have more of it.
    More    = 13,
    /// The EEPROM takes the changes.
    Store   = 14,
}

impl Step {
    /// All steps in the order of their codes.
    pub const ALL: [Self; 15] = [
        Self::None,
        Self::Heat,
        Self::Grind,
        Self::Move,
        Self::Infuse,
        Self::Brew,
        Self::Milk,
        Self::Water,
        Self::Rinse,
        Self::Descale,
        Self::Empty,
        Self::Finish,
        Self::Wait,
        Self::More,
        Self::Store,
    ];

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    #[inline]
    #[must_use = "the code is only read"]
    pub const fn code(self) -> u8 { self as u8 }

    /// Get the step with a `code`, `None` if there is no such one.
    #[inline]
    #[must_use = "the step is only read"]
    pub fn from_code(code: u8) -> Option<Self> { Self::ALL.get(usize::from(code)).copied() }
}

/// Temperature of the brew unit, which follows from the water that passed it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Chamber {
    /// Less than 0 points: a small coffee needs a hot rinse first.
    Cold,
    /// At least 120 points: a cold beverage needs a cold rinse first.
    Hot,
    /// Neither.
    #[default]
    Warm,
}

/// Warmth of the machine, which selects the temperature of the coffee.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Warmth {
    /// Cold.
    Cold,
    /// Hot.
    #[default]
    Hot,
    /// Warm.
    Warm,
}

/// What a program that stands still waits for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Question {
    /// Look for the reason of a blocked or missing brew unit behind the tank.
    BrewUnit,
    /// Beans or ground coffee.
    Coffee,
    /// A confirmation.
    Confirm,
    /// A look at the end of a program that is done.
    Done,
    /// Empty the tank.
    EmptyTank,
    /// Fill the tank with fresh water.
    FillTank,
    /// Place an empty cup.
    PlaceCup,
    /// Put the tank, the grounds container or the accessory back.
    Refit,
    /// Empty the grounds container and refill the tank.
    Refresh,
    /// Take the cup away.
    TakeCup,
}

/// State of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct View {
    /// Alarms.
    pub alarms:         Alarms,
    /// Temperature of the brew unit.
    pub chamber:        Chamber,
    /// Coffee of the drink. The amounts stay until the next one starts.
    pub coffee:         Millilitres,
    /// Whether changes wait for the EEPROM, because the program is in a step
    /// that must not be delayed.
    pub defers_storage: bool,
    /// Number of the drink that runs, else 0.
    pub drink:          u8,
    /// Fault that is present, or that the user has not acknowledged.
    pub fault:          Option<Fault>,
    /// What the machine does.
    pub function:       Function,
    /// Milk time in tenths of a second.
    pub milk:           u16,
    /// Amounts that the drink that runs gets.
    pub ordered:        Amounts,
    /// Progress in percent.
    pub progress:       u8,
    /// What the program waits for, `None` while it works.
    pub question:       Option<Question>,
    /// Step of the program.
    pub step:           Step,
    /// Seconds until the machine turns itself off, 0 without such a time.
    pub until_off:      u16,
    /// Hot water.
    pub water:          Millilitres,
}

/// Get the bit of `alarm`.
#[expect(clippy::as_conversions, reason = "the discriminant is the number of the bit")]
const fn bit(alarm: Alarm) -> u32 { 1_u32.wrapping_shl(alarm as u32) }

#[cfg(test)]
mod tests {
    use super::{Alarm, Alarms};

    #[test]
    fn each_alarm_has_the_bit_of_the_status_frame() {
        let mut alarms = Alarms::default();
        for (alarm, bytes) in [
            (Alarm::WaterLow, [1, 0, 0, 0]),
            (Alarm::BoilerSensor, [0x80, 0, 0, 0]),
            (Alarm::TankMissing, [0, 0x20, 0, 0]),
            (Alarm::MilkDirty, [0, 0x40, 0, 0]),
            (Alarm::DrawerMissing, [0, 0x80, 0, 0]),
            (Alarm::Usual, [0, 0, 1, 0]),
            (Alarm::Waiting, [0, 0, 0x10, 0]),
            (Alarm::Module, [0, 0, 0, 4]),
            (Alarm::Storage, [0, 0, 0, 0x20]),
        ] {
            alarms.set(alarm, true);
            assert_eq!(alarms.bytes(), bytes, "{alarm:?}");
            assert_eq!(Alarms::from_bytes(bytes), alarms, "{alarm:?} from its bytes");
            assert!(alarms.contains(alarm), "{alarm:?} is set");
            alarms.set(alarm, false);
            assert_eq!(alarms, Alarms::default(), "{alarm:?} is cleared");
        }
    }
}
