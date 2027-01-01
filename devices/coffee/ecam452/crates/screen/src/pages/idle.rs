//! What moves at the large drink in the middle while nobody touches it: steam
//! above hot ones, water drops at cold glasses, and light over all others.

use crate::{scene::Scene, vessel};
use ecam_messages::drink::Drink;
use ecam_pictures::{
    layer::{Layer, Paint, Steam, Window},
    part::{Family, Part, Size},
};

/// Time in ms after the last touch until everything rests, so that the display
/// does not work for nobody.
pub const LASTS: u32 = 60_000;
/// Time in ms in which the movement begins and ends.
const SOFT: u32 = 1_500;
/// Distance of the picture from the left of the display.
const LEFT: i32 = 140;
/// Distance of the picture from the top of the display.
const TOP: i32 = -2_i32;
/// Lowest point of a drop in the picture.
const LOWEST: i32 = 205;
/// Time in ms from one light to the next one, and that of its way.
const LIGHT: [u32; 2] = [6_000, 1_300];
/// Width in points of each step of the light.
const STEP: u16 = 14;
/// Brightness of its steps around the middle.
const STEPS: [u8; 7] = [226, 234, 245, 255, 245, 234, 226];

/// Drops.
const DROPS: [Drop; 7] = [
    Drop { across: 52, begin: 500, high: 14, period: 7_900 },
    Drop { across: 196, begin: 1_300, high: 30, period: 9_700 },
    Drop { across: 118, begin: 2_400, high: 6, period: 8_600 },
    Drop { across: 232, begin: 3_500, high: 58, period: 11_300 },
    Drop { across: 84, begin: 4_300, high: 72, period: 10_100 },
    Drop { across: 160, begin: 5_600, high: 48, period: 9_200 },
    Drop { across: 22, begin: 6_400, high: 40, period: 12_100 },
];

/// Drop that runs down again and again.
struct Drop {
    /// Place across the glass, 255 for its right edge.
    across: u8,
    /// Time in ms until it comes first.
    begin:  u32,
    /// Distance from the upper edge of the drink.
    high:   u8,
    /// Time in ms of its way, with that in which it grows and hangs.
    period: u32,
}

/// Glass with something cold.
struct Glass {
    /// Left edge in the picture.
    left:  u8,
    /// Right edge in the picture.
    right: u8,
    /// Upper edge of the drink in the picture.
    top:   u8,
}

/// Get the glass of a cold `drink`.
const fn glass(drink: Drink) -> Option<Glass> {
    let (top, left, right) = match drink.number() {
        19 | 21 | 25 | 31 | 32 => (34, 50, 150),
        20 | 26 => (102, 46, 154),
        22 => (64, 47, 153),
        23 => (64, 34, 140),
        24 => (26, 54, 147),
        27 => (50, 54, 145),
        28 => (64, 50, 149),
        30 => (104, 48, 124),
        40 => (46, 55, 145),
        _ => return None,
    };
    Some(Glass { left, right, top })
}

/// Get the rim of a cup that steams: its height and its middle in the picture.
const fn rim(drink: Drink) -> Option<(u8, u8)> {
    Some(match drink.number() {
        1 => (131, 99),
        2 => (127, 72),
        3 => (100, 95),
        5 => (103, 99),
        8 => (109, 95),
        10 => (92, 99),
        11 => (109, 88),
        12 => (136, 99),
        13 => (82, 99),
        15 => (88, 99),
        _ => return None,
    })
}

/// Draw a `drink` in the middle that rests for a `time` in ms.
pub fn draw(drink: Drink, time: u32, scene: &mut Scene) {
    let Some(part) = vessel::part(drink, Size::Large) else { return };
    let whole = [200, 260];
    let strength = time.min(LASTS.saturating_sub(time)).min(SOFT).saturating_mul(255).checked_div(SOFT);
    let alpha = strength.unwrap_or_default().saturating_cast::<u8>();
    let (cup, cold) = (rim(drink), glass(drink));
    let [every, length] = LIGHT;
    let passed = time.checked_rem(every).unwrap_or_default();
    if cup.is_none() && cold.is_none() && passed < length && alpha > 0 {
        light(part, whole, passed, scene);
        return;
    }
    let place = [LEFT, TOP].map(i32::saturating_cast);
    scene.picture(Layer { alpha: u8::MAX, frame: 0, paint: Paint::Own(u8::MAX), part, place, window: None });
    if alpha == 0 {
        return;
    }
    if let Some((top, middle)) = cup {
        steam([middle, top].map(i32::from), time, alpha, scene);
    }
    if let Some(own) = cold {
        for drop in &DROPS {
            run(drop, &own, time, alpha, scene);
        }
    }
}

/// Draw a picture with a light that goes over it, in columns beside each other.
fn light(part: Part, [width, height]: [u16; 2], passed: u32, scene: &mut Scene) {
    let all = u32::from(STEP).saturating_mul(STEPS.len().saturating_cast());
    let way = u32::from(width).saturating_add(all);
    let front = passed.saturating_mul(way).checked_div(LIGHT[1]).unwrap_or_default();
    let usual = STEPS[0];
    // Around the light everything is a little darker, which comes and goes.
    let share = passed.min(LIGHT[1].saturating_sub(passed)).saturating_mul(4).min(LIGHT[1]);
    let faded = |step: u8| {
        let lost = u32::from(u8::MAX.saturating_sub(step)).saturating_mul(share).checked_div(LIGHT[1]);
        255_u32.saturating_sub(lost.unwrap_or_default()).saturating_cast::<u8>()
    };
    let mut column = |from: u32, to: u32, step: u8| {
        let (begin, end) = (from.saturating_sub(all).min(width.into()), to.saturating_sub(all).min(width.into()));
        if end > begin {
            let window = Window {
                from: [begin.saturating_cast(), 0],
                size: [end.saturating_sub(begin).saturating_cast(), height],
            };
            let place = [LEFT.saturating_add(begin.saturating_cast()), TOP].map(i32::saturating_cast);
            let paint = Paint::Own(faded(step));
            scene.picture(Layer { alpha: u8::MAX, frame: 0, paint, part, place, window: Some(window) });
        }
    };
    column(0, front, usual);
    let mut edge = front;
    for step in STEPS {
        let next = edge.saturating_add(STEP.into());
        column(edge, next, step);
        edge = next;
    }
    column(edge, way.saturating_add(all), usual);
}

/// Draw a drop at the `time` since the drink rests. It grows, hangs, runs down
/// in two parts and goes at the foot of the glass.
fn run(drop: &Drop, glass: &Glass, time: u32, strength: u8, scene: &mut Scene) {
    let Some(own) = time.checked_sub(drop.begin).and_then(|since| since.checked_rem(drop.period)) else { return };
    let (grown, hangs, gone) = (1_000, 2_400, 500);
    let way = drop.period.saturating_sub(hangs);
    let moved = own.saturating_sub(hangs).saturating_mul(1_000).checked_div(way).unwrap_or_default();
    // It stops for a while in the middle.
    let first = soft(moved.min(380).saturating_mul(1_000).wrapping_div(380)).saturating_mul(38).wrapping_div(100);
    let rest = moved.saturating_sub(520).saturating_mul(1_000).wrapping_div(480);
    let fallen = first.saturating_add(soft(rest).saturating_mul(62).wrapping_div(100)).saturating_cast::<i32>();
    let top = i32::from(glass.top).saturating_add(drop.high.into());
    let y = top.saturating_add(LOWEST.saturating_sub(top).saturating_mul(fallen).wrapping_div(1_000));
    let [left, right] = [glass.left, glass.right].map(i32::from);
    let wide = right.saturating_sub(left);
    let begin = left.saturating_add(wide.saturating_mul(drop.across.into()).wrapping_div(255));
    // A glass gets narrower towards its foot.
    let middle = left.saturating_add(wide.wrapping_shr(1));
    let x = begin.saturating_add(middle.saturating_sub(begin).saturating_mul(fallen).wrapping_div(8_000));
    let share = |part: u32, all: u32| part.min(all).saturating_mul(strength.into()).checked_div(all);
    let left_over = drop.period.saturating_sub(own);
    let alpha = share(own, grown).min(share(left_over, gone)).unwrap_or_default().saturating_cast();
    let frame = if moved > 0 {
        0
    } else if own > grown {
        1
    } else {
        2
    };
    // The drop is below the middle of its picture, as its trail is above it.
    let place = [LEFT.saturating_add(x), TOP.saturating_add(y).saturating_sub(15)];
    let part = const { Part::named(Family::Film, "dew") };
    scene.sprite(part, frame, Paint::Own(u8::MAX), alpha, place);
}

/// Get a way of 1000 that begins and ends slowly.
const fn soft(share: u32) -> u32 {
    let own = if share > 1_000 { 1_000 } else { share };
    own.saturating_mul(own).saturating_mul(3_000_u32.saturating_sub(own.saturating_mul(2))).wrapping_div(1_000_000)
}

/// Draw steam above the middle of a rim in the picture.
fn steam([middle, top]: [i32; 2], time: u32, strength: u8, scene: &mut Scene) {
    let Some(part) = (const { Part::named(Family::Film, "dampf_cup") }) else { return };
    let Some(entry) = scene.album().and_then(|album| album.find(part)).map(|picture| picture.entry) else { return };
    // 10 pictures for a second, 255 steps between two.
    let first = time.wrapping_div(100).checked_rem(entry.count.into()).unwrap_or_default();
    let next = first.saturating_add(1).checked_rem(entry.count.into()).unwrap_or_default();
    let share = time.wrapping_rem(100).saturating_mul(255).wrapping_div(100).saturating_cast();
    let x = LEFT.saturating_add(middle).saturating_sub(entry.width.into());
    // It begins within the rim.
    let y = TOP.saturating_add(top).saturating_add(10).saturating_sub(i32::from(entry.height).saturating_mul(2));
    let alpha = u32::from(strength).saturating_mul(110).wrapping_div(255).saturating_cast();
    scene.steam(Steam {
        alpha,
        frames: [first, next].map(u32::saturating_cast),
        part,
        place: [x, y].map(i32::saturating_cast),
        share,
    });
}

#[cfg(test)]
mod tests {
    use super::{DROPS, LASTS, glass, rim, soft};
    use ecam_messages::drink::Drink;

    #[test]
    fn no_drink_is_hot_and_cold() {
        for drink in Drink::all() {
            assert!(rim(drink).is_none() || glass(drink).is_none(), "{}", drink.number());
        }
    }

    #[test]
    fn a_drop_never_runs_up() {
        assert!((0..1_200).all(|share| soft(share) <= soft(share.strict_add(1))), "the way");
        assert_eq!([soft(0), soft(500), soft(1_000), soft(2_000)], [0, 500, 1_000, 1_000], "its ends");
        assert!(DROPS.iter().all(|drop| drop.begin.strict_add(drop.period) < LASTS), "each one comes");
    }
}
