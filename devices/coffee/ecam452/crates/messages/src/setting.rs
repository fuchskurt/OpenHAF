//! Settings, profiles and beans with their numbers and values, which are those
//! of the parameters in the EEPROM.

use crate::{
    book::ROOM,
    drink::Drink,
    name::Name,
    recipe::{Profile, Shift},
};

/// Number of the water hardness.
pub const HARDNESS: u16 = 5;
/// Number of the temperature of the coffee.
pub const TEMPERATURE: u16 = 16;
/// Number of the time until the machine turns itself off.
pub const AUTO_OFF: u16 = 17;
/// Number of the switches, which has other bits, too.
pub const SWITCHES: u16 = 18;
/// Number of the permission for the radio module.
pub const RADIO: u16 = 27;
/// Number of the active profile and beans, and of the brightness.
pub const CHOICES: u16 = 9_000;
/// First number of the changed recipes.
pub const RECIPES: u16 = 9_001;
/// First number of the profiles.
pub const USERS: u16 = RECIPES.strict_add(ROOM.saturating_cast());
/// First number of the beans.
pub const BEANS: u16 = USERS.strict_add(SHARE.strict_mul(4));
/// Number behind the last one.
pub const END: u16 = BEANS.strict_add(SHARE.strict_mul(4));

/// Values of a profile or of beans, which fill a page of the EEPROM.
const SHARE: u16 = 6;
/// Most values of a setting.
pub const LONGEST: usize = 6;

/// Bit of the switches: tones.
const TONES: u32 = 0x04;
/// Bit of the switches: save energy.
const SAVING: u32 = 0x10;
/// Bit of the switches: a water filter is in the tank.
const FILTER: u32 = 0x80;
/// Bits of the switches that a request sets. All others stay.
pub const SWITCHED: u32 = TONES | SAVING | FILTER;

/// Bit of the permission: the radio module is on.
const ON: u32 = 1;
/// Bit of the permission: it may control the machine.
const REMOTE: u32 = 2;

/// Number from 0 to `MOST`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Level<const MOST: u8>(u8);

impl<const MOST: u8> Level<MOST> {
    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u8 { self.0 }

    /// Create from a valid `number`.
    #[cfg(test)]
    pub(crate) const fn known(number: u8) -> Self { Self(number) }

    /// Create from a `number`, `None` if it is too large.
    #[inline]
    #[must_use = "the level is only made"]
    pub fn new(number: u8) -> Option<Self> { (number <= MOST).then_some(Self(number)) }

    /// Read a `value`, `None` if it is too large.
    fn read(value: u32) -> Option<Self> { Self::new(u8::try_from(value).ok()?) }
}

/// Water hardness, 0 soft to 3 hard.
pub type Hardness = Level<3>;
/// Temperature of the coffee, 0 low to 2 high.
pub type Temperature = Level<2>;
/// Time until the machine turns itself off: 15, 30, 60 and 180 minutes.
pub type AutoOff = Level<3>;
/// Recommended dial of the grinder, 1 to 7, and 0 for none.
pub type Dial = Level<7>;
/// Place of beans, 0 to 3.
pub type Place = Level<3>;

/// Switches of the user.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Switches {
    /// Whether a water filter is in the tank.
    pub has_filter: bool,
    /// Whether the display makes tones.
    pub has_tones:  bool,
    /// Whether the boiler is cooler while the machine waits.
    pub is_saving:  bool,
}

impl Switches {
    /// Read the `value` of an event, which has other bits, too.
    #[inline]
    #[must_use = "the switches are only read"]
    pub const fn from_value(value: u32) -> Self {
        Self { has_filter: value & FILTER != 0, has_tones: value & TONES != 0, is_saving: value & SAVING != 0 }
    }

    /// Get the bits.
    const fn value(self) -> u32 {
        (if self.has_filter { FILTER } else { 0 })
            | (if self.has_tones { TONES } else { 0 })
            | (if self.is_saving { SAVING } else { 0 })
    }
}

/// Permission of the radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Radio {
    /// Turned off, without an alarm if it is silent.
    #[default]
    Off,
    /// On. It reads and changes settings.
    On,
    /// On. It controls the machine, too.
    Remote,
}

impl Radio {
    /// Read the `value` of an event.
    #[inline]
    #[must_use = "the permission is only read"]
    pub const fn from_value(value: u32) -> Self {
        match (value & ON, value & REMOTE) {
            (0, _) => Self::Off,
            (_, 0) => Self::On,
            _ => Self::Remote,
        }
    }

    /// Get the bits.
    const fn value(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::On => ON,
            Self::Remote => ON | REMOTE,
        }
    }
}

/// Brightness of the display in percent, 10 to 100.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Brightness(u8);

impl Brightness {
    /// Least brightness, with which the display can still be read.
    pub const LEAST: Self = Self(10);
    /// Full brightness.
    pub const MOST: Self = Self(100);

    /// Get the percent.
    #[inline]
    #[must_use = "the brightness is only read"]
    pub const fn get(self) -> u8 { self.0 }

    /// Create from `percent`, `None` if they are outside of the limits.
    #[inline]
    #[must_use = "the brightness is only made"]
    pub fn new(percent: u8) -> Option<Self> {
        (Self::LEAST..=Self::MOST).contains(&Self(percent)).then_some(Self(percent))
    }
}

impl Default for Brightness {
    #[inline]
    fn default() -> Self { Self::MOST }
}

/// What is chosen for all drinks, and the brightness.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Choices {
    /// Active beans, `None` for recipes as they are.
    pub beans:      Option<Place>,
    /// Brightness of the display.
    pub brightness: Brightness,
    /// Active profile.
    pub profile:    Profile,
}

impl Choices {
    /// Read the `value`, `None` if it is invalid.
    #[inline]
    #[must_use = "the choices are only read"]
    pub fn from_value(value: u32) -> Option<Self> {
        let [profile, beans, percent, 0] = value.to_le_bytes() else { return None };
        Some(Self {
            beans:      match beans.checked_sub(1) {
                None => None,
                Some(place) => Some(Place::new(place)?),
            },
            brightness: if percent == 0 { Brightness::MOST } else { Brightness::new(percent)? },
            profile:    Profile::new(profile)?,
        })
    }

    /// Get the value.
    fn value(self) -> u32 {
        let beans = self.beans.map_or(0, |place| place.get().saturating_add(1));
        u32::from_le_bytes([self.profile.get(), beans, self.brightness.get(), 0])
    }
}

/// Favourite drinks, a bit for each one, the first drink lowest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Favourites(u64);

impl Favourites {
    /// Get them in the order of their numbers.
    #[inline]
    pub fn all(self) -> impl Iterator<Item = Drink> { Drink::all().filter(move |&drink| self.contains(drink)) }

    /// Whether `drink` is one of them.
    #[inline]
    #[must_use = "the favourites are only read"]
    pub const fn contains(self, drink: Drink) -> bool { self.0 & bit(drink) != 0 }

    /// Read the bits, `None` if one has no drink.
    fn from_bits(bits: u64) -> Option<Self> { (bits.wrapping_shr(Drink::COUNT.into()) == 0).then_some(Self(bits)) }

    /// Add `drink`, or take it away.
    #[inline]
    #[must_use = "the favourites are only computed"]
    pub const fn toggled(self, drink: Drink) -> Self { Self(self.0 ^ bit(drink)) }
}

/// User of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct User {
    /// Favourite drinks.
    pub favourites: Favourites,
    /// Name, empty for the number of the profile.
    pub name:       Name,
}

impl User {
    /// Read the `values`, `None` if one is invalid.
    #[inline]
    #[must_use = "the user is only read"]
    pub fn from_values(values: [u32; LONGEST]) -> Option<Self> {
        let [n0, n1, n2, n3, low, high] = values;
        let bits = u64::from(low) | u64::from(high).wrapping_shl(u32::BITS);
        Some(Self { favourites: Favourites::from_bits(bits)?, name: Name::from_values([n0, n1, n2, n3])? })
    }

    /// Get the values.
    fn values(&self) -> [u32; LONGEST] {
        let [n0, n1, n2, n3] = self.name.values();
        let low = (self.favourites.0 & u64::from(u32::MAX)).saturating_cast();
        [n0, n1, n2, n3, low, self.favourites.0.wrapping_shr(u32::BITS).saturating_cast()]
    }
}

/// Beans and what they change of the recipes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Beans {
    /// Dial of the grinder that the user sets by hand.
    pub dial:        Dial,
    /// Name, empty for a free place.
    pub name:        Name,
    /// Change of the strength.
    pub shift:       Shift,
    /// Temperature of the coffee, `None` for that of the settings.
    pub temperature: Option<Temperature>,
}

impl Beans {
    /// Read the `values`, `None` if one is invalid.
    #[inline]
    #[must_use = "the beans are only read"]
    pub fn from_values(values: [u32; LONGEST]) -> Option<Self> {
        let [n0, n1, n2, n3, adapted, 0] = values else { return None };
        let [dial, heat, shift, 0] = adapted.to_le_bytes() else { return None };
        Some(Self {
            dial:        Dial::new(dial)?,
            name:        Name::from_values([n0, n1, n2, n3])?,
            shift:       match shift {
                0 => Shift::None,
                1 => Shift::Stronger,
                2 => Shift::Weaker,
                _ => return None,
            },
            temperature: match heat.checked_sub(1) {
                None => None,
                Some(level) => Some(Temperature::new(level)?),
            },
        })
    }

    /// Get the values.
    fn values(&self) -> [u32; LONGEST] {
        let [n0, n1, n2, n3] = self.name.values();
        let heat = self.temperature.map_or(0, |level| level.get().saturating_add(1));
        let shift = match self.shift {
            Shift::None => 0,
            Shift::Stronger => 1,
            Shift::Weaker => 2,
        };
        [n0, n1, n2, n3, u32::from_le_bytes([self.dial.get(), heat, shift, 0]), 0]
    }
}

/// Setting that a request changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    /// Time until the machine turns itself off.
    AutoOff(AutoOff),
    /// Beans at a place.
    Beans(Place, Beans),
    /// Active profile and beans, and the brightness.
    Choices(Choices),
    /// Water hardness.
    Hardness(Hardness),
    /// Permission of the radio module.
    Radio(Radio),
    /// Switches.
    Switches(Switches),
    /// Temperature of the coffee.
    Temperature(Temperature),
    /// User of a profile.
    User(Profile, User),
}

impl Setting {
    /// Read the setting with the number of its first value, `None` if there is
    /// no such one or a value is invalid.
    #[inline]
    #[must_use = "the setting is only read"]
    pub fn from_values(first: u16, values: &[u32]) -> Option<Self> {
        match (first, values) {
            (AUTO_OFF, &[value]) => Level::read(value).map(Self::AutoOff),
            (CHOICES, &[value]) => Choices::from_value(value).map(Self::Choices),
            (HARDNESS, &[value]) => Level::read(value).map(Self::Hardness),
            (RADIO, &[value]) => Some(Radio::from_value(value)).filter(|own| own.value() == value).map(Self::Radio),
            (SWITCHES, &[value]) => {
                Some(Switches::from_value(value)).filter(|own| own.value() == value).map(Self::Switches)
            },
            (TEMPERATURE, &[value]) => Level::read(value).map(Self::Temperature),
            (USERS..BEANS, &[n0, n1, n2, n3, n4, n5]) => {
                let user = User::from_values([n0, n1, n2, n3, n4, n5])?;
                Some(Self::User(Profile::new(place(first, USERS)?)?, user))
            },
            (BEANS..END, &[n0, n1, n2, n3, n4, n5]) => {
                let beans = Beans::from_values([n0, n1, n2, n3, n4, n5])?;
                Some(Self::Beans(Place::new(place(first, BEANS)?)?, beans))
            },
            _ => None,
        }
    }

    /// Get the number of the first value, the values, and how many of them
    /// count.
    #[inline]
    #[must_use = "the values are only made"]
    pub fn values(&self) -> (u16, [u32; LONGEST], usize) {
        let (first, value) = match *self {
            Self::AutoOff(level) => (AUTO_OFF, level.get().into()),
            Self::Beans(own, beans) => return (number(BEANS, own.get()), beans.values(), LONGEST),
            Self::Choices(choices) => (CHOICES, choices.value()),
            Self::Hardness(level) => (HARDNESS, level.get().into()),
            Self::Radio(radio) => (RADIO, radio.value()),
            Self::Switches(switches) => (SWITCHES, switches.value()),
            Self::Temperature(level) => (TEMPERATURE, level.get().into()),
            Self::User(profile, user) => return (number(USERS, profile.get()), user.values(), LONGEST),
        };
        (first, [value, 0, 0, 0, 0, 0], 1)
    }
}

/// Get the number of the first value of the beans at a `place`.
#[inline]
#[must_use = "the number is only computed"]
pub fn first_of_beans(place: Place) -> u16 { number(BEANS, place.get()) }

/// Get the bit of `drink`.
const fn bit(drink: Drink) -> u64 { 1_u64.wrapping_shl(drink.number().saturating_sub(1).saturating_cast()) }

/// Get the number of the first value at a `place` behind `first`.
fn number(first: u16, place: u8) -> u16 { first.saturating_add(SHARE.saturating_mul(place.into())) }

/// Get the place whose first value has this `number`, `None` for another value.
fn place(number: u16, first: u16) -> Option<u8> {
    let offset = number.checked_sub(first)?;
    // nonzero: a constant.
    (offset.wrapping_rem(SHARE) == 0).then(|| offset.wrapping_div(SHARE).saturating_cast())
}

#[cfg(test)]
mod tests {
    use super::{
        BEANS,
        Beans,
        Brightness,
        CHOICES,
        Choices,
        Dial,
        END,
        Favourites,
        Level,
        Place,
        Radio,
        SWITCHES,
        Setting,
        Switches,
        USERS,
        User,
    };
    use crate::{
        drink::Drink,
        name::Name,
        recipe::{Profile, Shift},
    };
    use alloc::vec::Vec;

    /// Get a level.
    const fn level<const MOST: u8>(number: u8) -> Level<MOST> { Level::known(number) }

    /// Get beans with all values.
    fn beans() -> Beans {
        Beans {
            dial:        level(7),
            name:        Name::new("R\u{f6}stung").unwrap_or_default(),
            shift:       Shift::Weaker,
            temperature: Some(level(2)),
        }
    }

    #[test]
    fn each_setting_goes_both_ways() {
        let last = Drink::known(50);
        let favourites = Favourites::default().toggled(last).toggled(Drink::known(1));
        let user = User { favourites, name: Name::new("Anna").unwrap_or_default() };
        let profile = Profile::known(3);
        for (setting, first, count) in [
            (Setting::AutoOff(level(3)), 17, 1),
            (Setting::Beans(level(3), beans()), 9_090, 6),
            (Setting::Beans(level(0), Beans::default()), BEANS, 6),
            (Setting::Choices(Choices { beans: Some(level(3)), brightness: Brightness::LEAST, profile }), CHOICES, 1),
            (Setting::Choices(Choices::default()), CHOICES, 1),
            (Setting::Hardness(level(2)), 5, 1),
            (Setting::Radio(Radio::Remote), 27, 1),
            (Setting::Switches(Switches { has_filter: true, has_tones: true, is_saving: true }), SWITCHES, 1),
            (Setting::Temperature(level(2)), 16, 1),
            (Setting::User(profile, user), 9_066, 6),
        ] {
            let (number, values, length) = setting.values();
            assert_eq!((number, length), (first, count), "{setting:?}");
            assert_eq!(
                values.get(..length).and_then(|own| Setting::from_values(number, own)),
                Some(setting),
                "both ways"
            );
        }
        assert_eq!((USERS, BEANS, END), (9_048, 9_072, 9_096), "the numbers of the table");
        assert_eq!(favourites.all().map(Drink::number).collect::<Vec<_>>(), [1, 50], "in their order");
    }

    #[test]
    fn empty_values_are_the_defaults() {
        assert_eq!(Choices::from_value(0), Some(Choices::default()), "choices");
        assert_eq!(User::from_values([0; 6]), Some(User::default()), "a user");
        assert_eq!(Beans::from_values([0; 6]), Some(Beans::default()), "beans");
        assert_eq!(
            Switches::from_value(0x1D),
            Switches { has_filter: false, has_tones: true, is_saving: true },
            "other bits"
        );
        assert_eq!(Radio::from_value(2), Radio::Off, "no permission without the module");
    }

    #[test]
    fn invalid_values_are_refused() {
        for (first, values) in [
            (5, &[4][..]),
            (16, &[3]),
            (17, &[0x100]),
            (18, &[0x01]),
            (27, &[2]),
            (60, &[0]),
            (1_001, &[0]),
            (CHOICES, &[4]),
            (CHOICES, &[0x0500]),
            (CHOICES, &[0x09_0000]),
            (CHOICES, &[0x65_0000]),
            (CHOICES, &[0, 0]),
            (9_001, &[0]),
            (USERS, &[0; 5]),
            (USERS, &[0, 0, 0, 0, 0, 0x0004_0000]),
            (9_049, &[0; 6]),
            (BEANS, &[0, 0, 0, 0, 8, 0]),
            (BEANS, &[0, 0, 0, 0, 0x0400, 0]),
            (BEANS, &[0, 0, 0, 0, 0x0003_0000, 0]),
            (BEANS, &[0, 0, 0, 0, 0, 1]),
            (END, &[0; 6]),
        ] {
            assert_eq!(Setting::from_values(first, values), None, "{first}: {values:X?}");
        }
        assert_eq!((Dial::new(8), Place::new(4)), (None, None), "levels");
    }
}
