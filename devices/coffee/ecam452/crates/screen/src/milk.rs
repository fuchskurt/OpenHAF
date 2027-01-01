//! Milk in ml. The machine knows only its time.

use ecam_messages::drink::Drink;
use ecam_model::observation::Accessory;

/// Hot milk in ml for 100 s, with the water of its steam, measured with a small
/// hot milk and the knob for the foam in the middle.
const HOT: u32 = 418;

/// Get the milk in ml of a `drink` after a time in `tenths` of a second, `None`
/// for cold foam, whose flow is not known.
pub fn volume(drink: Drink, tenths: u32) -> Option<u32> {
    let is_hot = drink.needs() == Some(Accessory::HotMilk);
    is_hot.then(|| tenths.saturating_mul(HOT).saturating_add(500).wrapping_div(1_000))
}

/// Get the same in steps of 5 ml, as the flow is not the same each time.
pub fn about(drink: Drink, tenths: u32) -> Option<u32> {
    volume(drink, tenths).map(|own| own.saturating_add(2).wrapping_div(5).saturating_mul(5))
}

#[cfg(test)]
mod tests {
    use super::{about, volume};
    use ecam_messages::drink::Drink;
    use ecam_model::observation::Accessory;

    #[test]
    fn a_small_hot_milk_has_what_was_weighed() {
        for drink in Drink::all() {
            let is_hot = drink.needs() == Some(Accessory::HotMilk);
            assert_eq!(volume(drink, 330), is_hot.then_some(138), "{}", drink.number());
            assert_eq!(about(drink, 205), is_hot.then_some(85), "{}", drink.number());
            assert_eq!(volume(drink, 0), is_hot.then_some(0), "{}", drink.number());
        }
    }
}
