//! Changed recipes in the values of the EEPROM. All others are those of the
//! firmware.

use crate::recipe::{Key, Order, Recipe};

/// Most changed recipes of all profiles and sizes.
pub const ROOM: usize = 47;

/// Each place has another recipe.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Full;

/// Change of a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    /// Number of the place, from 0 on.
    pub place: usize,
    /// Its new value.
    pub value: u32,
}

/// Get the place and the recipe of `key` in the `values` of all places.
fn find(values: impl Iterator<Item = u32>, key: Key) -> Option<(usize, Recipe)> {
    values.enumerate().find_map(|(place, value)| {
        let found = Order::from_bytes(value.to_le_bytes()).filter(|order| order.key == key);
        found.map(|order| (place, order.recipe))
    })
}

/// Get what has to be written into the `values` of all places to keep `order`,
/// `None` for nothing. The recipe of the firmware frees its place.
///
/// # Errors
///
/// Returns an error if no place is free.
#[inline]
pub fn keep<I>(values: &I, order: Order) -> Result<Option<Entry>, Full>
where
    I: Iterator<Item = u32> + Clone,
{
    let known = find(values.clone(), order.key).map(|(place, _)| place);
    if order.recipe == order.key.drink.given(order.key.size) {
        return Ok(known.map(|place| Entry { place, value: 0 }));
    }
    let value = u32::from_le_bytes(order.bytes());
    // A place with a damaged recipe is free, too.
    let is_free = |own: u32| Order::from_bytes(own.to_le_bytes()).is_none();
    let place = known.or_else(|| values.clone().position(is_free)).ok_or(Full)?;
    Ok(Some(Entry { place, value }))
}

/// Get the recipe of `key` from the `values` of all places or the firmware.
#[inline]
#[must_use = "the recipe is only read"]
pub fn recipe<I>(values: I, key: Key) -> Recipe
where
    I: Iterator<Item = u32>,
{
    find(values, key).map_or_else(|| key.drink.given(key.size), |(_, found)| found)
}

#[cfg(test)]
mod tests {
    use super::{Entry, Full, ROOM, keep, recipe};
    use crate::{
        drink::Drink,
        recipe::{Key, Order, Profile, Recipe, Size},
    };

    /// Get an espresso for a profile with an amount.
    fn espresso(drink: u8, coffee: u8) -> Order {
        let known = Drink::known(drink);
        let key = Key { drink: known, profile: Profile::default(), size: Size::Medium };
        Order { key, recipe: Recipe { coffee, ..known.given(Size::Medium) } }
    }

    /// Keep `order` in `places`.
    fn apply(places: &mut [u32; ROOM], order: Order) -> Result<(), Full> {
        if let Some(Entry { place, value }) = keep(&places.iter().copied(), order)? {
            places.iter_mut().skip(place).take(1).for_each(|into| *into = value);
        }
        Ok(())
    }

    #[test]
    fn only_changes_need_a_place() {
        let mut places = [0; ROOM];
        assert_eq!(apply(&mut places, espresso(1, 40)), Ok(()), "the one of the firmware");
        assert_eq!(places, [0; ROOM], "has no place");
        for coffee in [35, 50] {
            let own = espresso(1, coffee);
            assert_eq!(apply(&mut places, own), Ok(()), "a change");
            assert_eq!(recipe(places.iter().copied(), own.key), own.recipe, "is found");
            assert_eq!(places.iter().filter(|&&value| value != 0).count(), 1, "in the same place");
        }
        assert_eq!(apply(&mut places, espresso(1, 40)), Ok(()), "back to the firmware");
        assert_eq!(places, [0; ROOM], "frees the place");
    }

    #[test]
    fn a_full_book_still_changes_its_recipes() {
        let mut places = [0; ROOM];
        let coffees = || Drink::all().filter(|drink| drink.has_coffee()).map(Drink::number);
        let mut orders = coffees().map(|drink| espresso(drink, 77));
        for order in orders.by_ref() {
            assert_eq!(apply(&mut places, order), Ok(()), "{order:?}");
        }
        let mut others = coffees().map(|drink| {
            let mut order = espresso(drink, 78);
            order.key.size = Size::Large;
            order
        });
        assert!(others.any(|order| apply(&mut places, order) == Err(Full)), "no room at last");
        assert!(places.iter().all(|&value| value != 0), "every place is used");
        assert_eq!(apply(&mut places, espresso(1, 60)), Ok(()), "a known one");
        assert_eq!(recipe(places.iter().copied(), espresso(1, 0).key).coffee, 60, "changes");
    }

    #[test]
    fn a_damaged_place_is_free() {
        let mut places = [u32::MAX; ROOM];
        let own = espresso(3, 200);
        assert_eq!(recipe(places.iter().copied(), own.key).coffee, 180, "that of the firmware");
        assert_eq!(apply(&mut places, own), Ok(()), "room");
        assert_eq!(recipe(places.iter().copied(), own.key).coffee, 200, "the change");
    }
}
