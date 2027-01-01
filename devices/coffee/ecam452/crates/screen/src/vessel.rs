//! Pictures of the drinks.

use ecam_messages::drink::Drink;
use ecam_pictures::part::{Part, Size};

/// Distance of the foot of a drink from the top of its picture, in points.
pub const fn foot(size: Size) -> u16 {
    match size {
        Size::Large => 238,
        Size::Middle => 193,
        Size::Small => 148,
        Size::Tile => 105,
    }
}

/// Get the largest picture of a `drink` that fits below the head of a page.
pub const fn fitting(drink: Drink) -> Size {
    match drink.number() {
        1..=3 | 5 | 8 | 10..=12 | 15 | 18 => Size::Large,
        6 | 13 | 14 | 16 | 17 | 20 | 26 => Size::Middle,
        _ => Size::Small,
    }
}

/// Get half of the width of a picture in points.
pub const fn middle(size: Size) -> u16 {
    match size {
        Size::Large => 100,
        Size::Middle => 81,
        Size::Small => 62,
        Size::Tile => 60,
    }
}

/// Get the picture of a `drink`.
pub const fn part(drink: Drink, size: Size) -> Option<Part> {
    macro_rules! drinks {
        ($($number:pat => $name:literal,)*) => {
            match (drink.number(), size) {
                $(
                    ($number, Size::Large) => const { Part::drink($name, Size::Large) },
                    ($number, Size::Middle) => const { Part::drink($name, Size::Middle) },
                    ($number, Size::Small) => const { Part::drink($name, Size::Small) },
                    ($number, Size::Tile) => const { Part::drink($name, Size::Tile) },
                )*
            }
        };
    }
    drinks! {
        1 => "espresso",
        2 => "espresso2",
        3 => "coffee",
        4 => "coffee_long",
        5 => "doppio",
        6 => "americano",
        7 => "pot",
        8 => "cappuccino",
        9 => "latte",
        10 => "milkcoffee",
        11 => "flatwhite",
        12 => "macchiato",
        13 => "cappudoppio",
        14 => "cappumix",
        15 => "cortado",
        16 => "hotmilk",
        17 => "hotwater",
        18 => "tea",
        19 => "coffee_ice",
        20 => "espresso_ice",
        21 => "americano_ice",
        22 => "cappu_ice",
        23 => "cappumix_ice",
        24 => "latte_ice",
        25 => "milkcoffee_ice",
        26 => "flatwhite_ice",
        27 => "coldmilk",
        28 => "brew",
        29 => "brew_espresso",
        30 => "brew_pot",
        31 => "brew_latte",
        32 => "brew_cappu",
        33 => "togo_americano",
        34 => "togo_cappuccino",
        35 => "togo_cappumix",
        36 => "togo_latte",
        37 => "togo_milkcoffee",
        38 => "togo_flatwhite",
        39 => "togo_hotmilk",
        _ => "togo_cold",
    }
}
