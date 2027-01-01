//! Advice for beans from the time and the taste of a test espresso.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use crate::words::Words;
use core::num::{NonZeroU16, NonZeroU32};
use ecam_messages::{
    recipe::Shift,
    setting::{Beans, Cup, Level, Temperature},
};

/// Time in 0.1 s below which a coffee flows fast.
const FAST: u16 = 200;
/// Time in 0.1 s above which it flows slowly.
const SLOW: u16 = 300;

/// How the test espresso tasted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Taste {
    /// Bitter.
    Bitter,
    /// As it should be.
    Fits,
    /// Sour.
    Sour,
    /// Too strong.
    Strong,
    /// Thin.
    Thin,
}

impl Taste {
    /// All of them in the order of their page.
    pub const ALL: [Self; 5] = [Self::Fits, Self::Sour, Self::Bitter, Self::Thin, Self::Strong];

    /// Get its name.
    pub const fn words(self) -> Words {
        match self {
            Self::Bitter => Words("bitter", "bitter"),
            Self::Fits => Words("passt", "just right"),
            Self::Sour => Words("sauer", "sour"),
            Self::Strong => Words("zu stark", "too strong"),
            Self::Thin => Words("dünn", "thin"),
        }
    }
}

/// What to change before the next test. Only one thing at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Advice {
    /// Turn the grinder to a coarser step.
    Coarser,
    /// Brew less hot.
    Cooler,
    /// Turn the grinder to a finer step.
    Finer,
    /// Brew hotter.
    Hotter,
    /// Nothing, it is a good cup.
    Keep,
    /// More coffee.
    Stronger,
    /// Less coffee.
    Weaker,
}

impl Advice {
    /// Get the beans with this advice, `None` if there is no further step or
    /// the user has to do it by hand.
    pub fn changed(self, beans: &Beans, temperature: Temperature) -> Option<Beans> {
        let heat = beans.temperature.unwrap_or(temperature).get();
        let heated = |own| Level::new(own).map(|level| Beans { temperature: Some(level), ..*beans });
        match self {
            Self::Coarser | Self::Finer | Self::Keep => None,
            Self::Cooler => heated(heat.checked_sub(1)?),
            Self::Hotter => heated(heat.checked_add(1)?),
            Self::Stronger => {
                let shift = match beans.shift {
                    Shift::None => Shift::Stronger,
                    Shift::Stronger => return None,
                    Shift::Weaker => Shift::None,
                };
                Some(Beans { shift, ..*beans })
            },
            Self::Weaker => {
                let shift = match beans.shift {
                    Shift::None => Shift::Weaker,
                    Shift::Stronger => Shift::None,
                    Shift::Weaker => return None,
                };
                Some(Beans { shift, ..*beans })
            },
        }
    }

    /// Whether the user has to do it, or nothing has to be done.
    const fn is_by_hand(self) -> bool { matches!(self, Self::Coarser | Self::Finer | Self::Keep) }

    /// Get the advice for a `taste` after the coffee has flowed for a `time`.
    /// The machine has a `temperature` for beans without their own.
    pub fn of(taste: Taste, time: NonZeroU16, is_too_fine: bool, beans: &Beans, temperature: Temperature) -> Self {
        let (is_fast, is_slow) = (time.get() < FAST, time.get() > SLOW);
        let all: &[Self] = match taste {
            _ if is_too_fine => &[Self::Coarser],
            Taste::Bitter if is_slow => &[Self::Coarser],
            Taste::Bitter => &[Self::Cooler, Self::Coarser],
            Taste::Fits => &[Self::Keep],
            Taste::Sour | Taste::Thin if is_fast => &[Self::Finer],
            Taste::Sour if is_slow => &[Self::Hotter, Self::Stronger],
            Taste::Sour => &[Self::Hotter, Self::Finer],
            Taste::Strong if is_slow => &[Self::Coarser, Self::Weaker],
            Taste::Strong => &[Self::Weaker, Self::Coarser],
            Taste::Thin if is_slow => &[Self::Stronger, Self::Coarser],
            Taste::Thin => &[Self::Stronger, Self::Finer],
        };
        let possible = all.iter().find(|own| own.is_by_hand() || own.changed(beans, temperature).is_some());
        possible.copied().unwrap_or(Self::Coarser)
    }

    /// Get what to do.
    pub const fn words(self) -> Words {
        match self {
            Self::Coarser => Words(
                "Mühle gröber stellen, während sie mahlt. Dann noch einmal testen",
                "Set the grinder coarser while it grinds. Then test again",
            ),
            Self::Cooler => Words("Weniger heiß brühen und noch einmal testen", "Brew less hot and test again"),
            Self::Finer => Words(
                "Mühle feiner stellen, während sie mahlt. Dann noch einmal testen",
                "Set the grinder finer while it grinds. Then test again",
            ),
            Self::Hotter => Words("Heißer brühen und noch einmal testen", "Brew hotter and test again"),
            Self::Keep => {
                Words("Zeit und Menge werden als gute Tasse gemerkt", "Time and amount are kept as the good cup")
            },
            Self::Stronger => Words("Mehr Kaffee nehmen und noch einmal testen", "Use more coffee and test again"),
            Self::Weaker => Words("Weniger Kaffee nehmen und noch einmal testen", "Use less coffee and test again"),
        }
    }
}

/// How the last cups differ from the good one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drift {
    /// They flow faster.
    Faster,
    /// They flow slower.
    Slower,
}

impl Drift {
    /// Compare the last three cups with the good one. They differ only if all
    /// do so in the same way by more than a quarter.
    pub fn of(good: Cup, last: [Option<Cup>; 3]) -> Option<Self> {
        let usual = NonZeroU32::from(good.time).get();
        let all = |differs: &dyn Fn(u32) -> bool| {
            last.iter().all(|cup| cup.is_some_and(|own| differs(NonZeroU32::from(own.time).get().saturating_mul(4))))
        };
        if all(&|time| time < usual.saturating_mul(3)) {
            Some(Self::Faster)
        } else if all(&|time| time > usual.saturating_mul(5)) {
            Some(Self::Slower)
        } else {
            None
        }
    }

    /// Get what the user can do.
    pub const fn words(self) -> Words {
        match self {
            Self::Faster => Words(
                "Fließt schneller als die gute Tasse: feiner mahlen",
                "Flows faster than the good cup: grind finer",
            ),
            Self::Slower => Words(
                "Fließt langsamer als die gute Tasse: gröber mahlen",
                "Flows slower than the good cup: grind coarser",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Advice, Drift, Taste};
    use core::num::NonZeroU16;
    use ecam_messages::{
        recipe::Shift,
        setting::{Beans, Cup, Level},
    };

    /// Get a cup whose coffee flowed for this time in 0.1 s.
    fn cup(time: u16) -> Option<Cup> { NonZeroU16::new(time).map(|own| Cup { thickness: 90, time: own }) }

    #[test]
    fn one_thing_is_changed_at_a_time() {
        let usual = Beans::default();
        let most = Beans { shift: Shift::Stronger, temperature: Level::new(2), ..usual };
        let least = Beans { shift: Shift::Weaker, temperature: Level::new(0), ..usual };
        for (taste, time, beans, expected) in [
            (Taste::Sour, 150, usual, Advice::Finer),
            (Taste::Sour, 250, usual, Advice::Hotter),
            (Taste::Sour, 250, most, Advice::Finer),
            (Taste::Sour, 350, most, Advice::Coarser),
            (Taste::Bitter, 250, usual, Advice::Cooler),
            (Taste::Bitter, 250, least, Advice::Coarser),
            (Taste::Bitter, 350, usual, Advice::Coarser),
            (Taste::Thin, 150, usual, Advice::Finer),
            (Taste::Thin, 250, usual, Advice::Stronger),
            (Taste::Thin, 250, most, Advice::Finer),
            (Taste::Strong, 250, usual, Advice::Weaker),
            (Taste::Strong, 250, least, Advice::Coarser),
            (Taste::Fits, 350, usual, Advice::Keep),
        ] {
            let Some(own) = NonZeroU16::new(time) else { continue };
            let temperature = Level::new(1).unwrap_or_default();
            assert_eq!(Advice::of(taste, own, false, &beans, temperature), expected, "{taste:?} after {time}");
            assert_eq!(Advice::of(taste, own, true, &beans, temperature), Advice::Coarser, "too fine");
        }
    }

    #[test]
    fn a_single_cup_tells_no_drift() {
        let Some(good) = cup(240) else { return };
        for (last, expected) in [
            ([cup(170), cup(175), cup(160)], Some(Drift::Faster)),
            ([cup(310), cup(305), cup(400)], Some(Drift::Slower)),
            ([cup(170), cup(240), cup(160)], None),
            ([cup(170), cup(310), cup(160)], None),
            ([cup(170), cup(175), None], None),
        ] {
            assert_eq!(Drift::of(good, last), expected, "{last:?}");
        }
    }
}
