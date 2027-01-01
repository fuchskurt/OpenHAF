//! Values that the power board has sent.

use ecam_messages::{
    recipe::{Order, Profile},
    setting::{
        AUTO_OFF,
        AutoOff,
        BEANS,
        Beans,
        CHOICES,
        Choices,
        HARDNESS,
        Hardness,
        LONGEST,
        Place,
        RADIO,
        RECIPES,
        Radio,
        SWITCHES,
        Switches,
        TEMPERATURE,
        Temperature,
        USERS,
        User,
    },
};

/// First number and count of the values that the pages show. The power board
/// sends others, too.
const BLOCKS: [(u16, u16); 13] = [
    (HARDNESS, 1),
    (TEMPERATURE, 7),
    (RADIO, 4),
    (60, 1),
    (1_000, 15),
    (2_000, 5),
    (4_000, 4),
    (7_026, 2),
    (8_000, 6),
    (CHOICES, 1),
    (RECIPES, USERS.strict_sub(RECIPES)),
    (USERS, 24),
    (BEANS, 24),
];

/// Number of these values.
const ROOM: usize = {
    let mut sum = 0_u16;
    let mut rest: &[(u16, u16)] = &BLOCKS;
    while let Some((&(_, count), others)) = rest.split_first() {
        sum = sum.strict_add(count);
        rest = others;
    }
    sum.saturating_cast()
};

/// Values, each `None` before it has come.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Store([Option<u32>; ROOM]);

impl Store {
    /// Get the time until the machine turns itself off.
    pub fn auto_off(&self) -> Option<AutoOff> { AutoOff::new(self.byte(AUTO_OFF)?) }

    /// Get the beans at a `place`.
    pub fn beans(&self, place: Place) -> Option<Beans> { Beans::from_values(self.six(BEANS, place.get())?) }

    /// Get a value of one byte.
    fn byte(&self, number: u16) -> Option<u8> { u8::try_from(self.get(number)?).ok() }

    /// Get the recipes that a `profile` has changed.
    pub fn changes(&self, profile: Profile) -> impl Iterator<Item = Order> {
        let values = (RECIPES..USERS).filter_map(|number| self.get(number));
        let orders = values.filter_map(|value| Order::from_bytes(value.to_le_bytes()));
        orders.filter(move |own| own.key.profile == profile)
    }

    /// Get the active profile and beans, and the brightness.
    pub fn choices(&self) -> Option<Choices> { Choices::from_value(self.get(CHOICES)?) }

    /// Forget all values.
    pub const fn clear(&mut self) { *self = Self::new(); }

    /// Get the value with a `number`.
    pub fn get(&self, number: u16) -> Option<u32> { self.0.get(place(number)?).copied().flatten() }

    /// Get the water hardness.
    pub fn hardness(&self) -> Option<Hardness> { Hardness::new(self.byte(HARDNESS)?) }

    /// Create without a value.
    pub const fn new() -> Self { Self([None; ROOM]) }

    /// Get the permission of the radio module.
    pub fn radio(&self) -> Option<Radio> { self.get(RADIO).map(Radio::from_value) }

    /// Get six values of a profile or of beans.
    fn six(&self, first: u16, place: u8) -> Option<[u32; LONGEST]> {
        let start = first.saturating_add(u16::from(place).saturating_mul(LONGEST.saturating_cast()));
        let mut values = [0; LONGEST];
        for (into, number) in values.iter_mut().zip(start..) {
            *into = self.get(number)?;
        }
        Some(values)
    }

    /// Get the switches.
    pub fn switches(&self) -> Option<Switches> { self.get(SWITCHES).map(Switches::from_value) }

    /// Keep a value. Returns whether it is of a changed recipe.
    pub fn take(&mut self, number: u16, value: u32) -> bool {
        if let Some(own) = place(number).and_then(|own| self.0.get_mut(own)) {
            *own = Some(value);
        }
        (RECIPES..USERS).contains(&number)
    }

    /// Get the temperature of the coffee.
    pub fn temperature(&self) -> Option<Temperature> { Temperature::new(self.byte(TEMPERATURE)?) }

    /// Get the user of a `profile`.
    pub fn user(&self, profile: Profile) -> Option<User> { User::from_values(self.six(USERS, profile.get())?) }
}

/// Get the place of the value with a `number`.
fn place(number: u16) -> Option<usize> {
    let mut before = 0_u16;
    for (first, count) in BLOCKS {
        if let Some(offset) = number.checked_sub(first)
            && offset < count
        {
            return Some(before.saturating_add(offset).saturating_cast());
        }
        before = before.saturating_add(count);
    }
    None
}
