//! State of the machine as the control board and the radio module see it.

use crate::units::Millilitres;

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
    /// Dispensed coffee. The amounts stay until the next command that the ready
    /// machine takes.
    pub coffee:         Millilitres,
    /// Whether changes wait for the EEPROM, because the program is in a step
    /// that must not be delayed.
    pub defers_storage: bool,
    /// Function code: 0x00 start, 0x69 standby, 0x6A switching on, 0x67 ready,
    /// 0x6B switching off, else the program.
    pub function:       u8,
    /// Milk time in tenths of a second.
    pub milk:           u16,
    /// Progress in percent.
    pub progress:       u8,
    /// What the program waits for, `None` while it works.
    pub question:       Option<Question>,
    /// State for the radio module.
    pub state:          u8,
    /// Step code for the control board.
    pub step:           u8,
    /// Step for the radio module.
    pub sub_state:      u8,
    /// Seconds until the machine turns itself off, 0 without such a time.
    pub until_off:      u16,
    /// Dispensed hot water.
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
