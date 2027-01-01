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

#[cfg(test)]
mod tests {
    use super::volume;
    use ecam_messages::drink::Drink;
    use ecam_model::observation::Accessory;

    #[test]
    fn a_small_hot_milk_has_what_was_weighed() {
        for drink in Drink::all() {
            let is_hot = drink.needs() == Some(Accessory::HotMilk);
            assert_eq!(volume(drink, 330), is_hot.then_some(138), "{}", drink.number());
            assert_eq!(volume(drink, 205), is_hot.then_some(86), "{}", drink.number());
            assert_eq!(volume(drink, 0), is_hot.then_some(0), "{}", drink.number());
        }
    }
}
