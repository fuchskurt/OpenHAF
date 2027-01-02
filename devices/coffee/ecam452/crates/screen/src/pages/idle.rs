//! What moves at the large drink in the middle while nobody touches it: steam
//! above hot ones, water drops at cold glasses, and light over a closed cup.

use crate::{draw::scene::Scene, films::vessel};
use ecam_messages::drink::Drink;
use ecam_pictures::{
    layer::{Layer, Paint, Steam, Window},
    part::{Family, Part, Size},
};

/// Time in ms after the last touch until everything rests, so that the display
/// does not work for nobody.
pub const LASTS: u32 = 60_000;
/// Time in ms from one light to the next one, and that of its way.
const LIGHT: [u32; 2] = [6_000, 1_300];
/// Width in points of each step of the light.
const STEP: u16 = 14;
/// Brightness of its steps around the middle.
const STEPS: [u8; 7] = [226, 234, 245, 255, 245, 234, 226];
/// Size of the picture of a drop.
const DEW: [u16; 2] = [17, 56];
/// Row of it with the middle of the drop.
const BELOW: i32 = 46;
/// Height of a drop above its middle.
const HEAD: i32 = 8;
/// Beads of water at a cold glass.
const BEADS: i32 = 13;
/// Time in ms in which the movement begins and ends.
const SOFT: u32 = 1_500;
/// Distance of the picture from the left of the display.
const LEFT: i32 = 140;
/// Distance of the picture from the top of the display.
const TOP: i32 = -2_i32;
/// Lowest point of a drop in the picture.
const LOWEST: u8 = 205;

/// Drops.
const DROPS: [Drop; 7] = [
    Drop { across: 52, begin: 200, high: 14, period: 7_900 },
    Drop { across: 196, begin: 500, high: 30, period: 9_700 },
    Drop { across: 118, begin: 1_100, high: 6, period: 8_600 },
    Drop { across: 232, begin: 1_900, high: 58, period: 11_300 },
    Drop { across: 84, begin: 2_600, high: 72, period: 10_100 },
    Drop { across: 160, begin: 3_400, high: 48, period: 9_200 },
    Drop { across: 22, begin: 4_200, high: 40, period: 12_100 },
];

/// Drop that runs down again and again.
struct Drop {
    /// Place across the glass, 255 for its right edge.
    across: u8,
    /// Time in ms until it comes first.
    begin:  u32,
    /// Place below the highest one, 160 for the lowest one.
    high:   u8,
    /// Time in ms of its way, with that in which it grows and hangs.
    period: u32,
}

/// Glass with something cold.
struct Glass {
    /// Left edge in the picture.
    left:   u8,
    /// Lowest point of a drop.
    lowest: u8,
    /// Right edge in the picture.
    right:  u8,
    /// Highest place of a drop in the picture, below the front of the surface.
    top:    u8,
}

/// Get the glass of a cold `drink`.
const fn glass(drink: Drink) -> Option<Glass> {
    let (top, left, right) = match drink.number() {
        19 => (92, 50, 150),
        20 => (142, 46, 154),
        21 => (78, 50, 150),
        22 => (96, 47, 153),
        23 => (118, 34, 140),
        24 => (66, 54, 147),
        25 => (86, 50, 150),
        26 => (158, 46, 154),
        27 => (96, 54, 145),
        28 => (130, 50, 149),
        29 => return Some(Glass { left: 60, lowest: 144, right: 140, top: 112 }),
        30 => (136, 48, 124),
        31 => (84, 50, 150),
        32 => (76, 50, 150),
        40.. => (112, 55, 145),
        _ => return None,
    };
    Some(Glass { left, lowest: LOWEST, right, top })
}

/// Get where the steam of a hot `drink` begins: its height and its middle in
/// the picture, and its strength. That of a tall vessel begins lower, as
/// nothing is seen above the display.
const fn rim(drink: Drink) -> Option<(u8, u8, u8)> {
    Some(match drink.number() {
        1 => (131, 99, 110),
        2 => (127, 72, 110),
        3 => (100, 95, 110),
        4 => (56, 82, 120),
        5 => (103, 99, 110),
        6 => (74, 84, 120),
        7 => (48, 85, 90),
        8 => (109, 95, 110),
        9 => (46, 99, 150),
        10 => (92, 99, 110),
        11 => (109, 88, 110),
        12 => (136, 99, 110),
        13 => (82, 99, 110),
        14 => (78, 85, 120),
        15 => (88, 99, 110),
        16 => (76, 83, 120),
        17 => (88, 84, 140),
        18 => (106, 95, 120),
        _ => return None,
    })
}

/// Draw a `drink` in the middle that rests for a `time` in ms.
pub fn draw(drink: Drink, time: u32, scene: &mut Scene) {
    let Some(part) = vessel::part(drink, Size::Large) else { return };
    let strength = time.min(LASTS.saturating_sub(time)).min(SOFT).saturating_mul(255).checked_div(SOFT);
    let alpha = strength.unwrap_or_default().saturating_cast::<u8>();
    let (cup, cold) = (rim(drink), glass(drink));
    let passed = time.checked_rem(LIGHT[0]).unwrap_or_default();
    if matches!(drink.number(), 33..=39) && passed < LIGHT[1] && alpha > 0 {
        light(part, [200, 260], passed, scene);
        return;
    }
    let place = [LEFT, TOP].map(i32::saturating_cast);
    scene.picture(Layer { alpha: u8::MAX, frame: 0, paint: Paint::Own(u8::MAX), part, place, window: None });
    if alpha == 0 {
        return;
    }
    if let Some((top, middle, most)) = cup {
        let share = u32::from(alpha).saturating_mul(most.into()).wrapping_div(255).saturating_cast();
        steam([middle, top].map(i32::from), time, share, scene);
    }
    if let Some(own) = cold {
        // A small wall has less of them.
        let count = i32::from(own.lowest.saturating_sub(own.top)).wrapping_div(9).min(BEADS);
        for number in 0_i32..count {
            bead(number, &own, alpha, scene);
        }
        for drop in &DROPS {
            run(drop, &own, time, alpha, scene);
        }
    }
}

/// Draw a small bead of water that stays at its place. The places are spread
/// by the golden ratio.
fn bead(number: i32, glass: &Glass, alpha: u8, scene: &mut Scene) {
    let [left, right, top, lowest] = [glass.left, glass.right, glass.top, glass.lowest].map(i32::from);
    let along = |step: i32, length: i32| {
        number.saturating_add(1).saturating_mul(step).wrapping_rem(1_000).saturating_mul(length).wrapping_div(1_000)
    };
    let down = along(570_i32, lowest.saturating_sub(top));
    // A glass gets narrower towards its foot.
    let inset = down.wrapping_div(16).saturating_add(4);
    let x = left
        .saturating_add(inset)
        .saturating_add(along(755, right.saturating_sub(left).saturating_sub(inset.saturating_mul(2))));
    let place = [LEFT.saturating_add(x), TOP.saturating_add(top).saturating_add(down).saturating_sub(18)];
    let part = const { Part::named(Family::Film, "dew") };
    let faint = u32::from(alpha).saturating_mul(190).wrapping_div(255).saturating_cast();
    scene.sprite(part, 2, Paint::Own(u8::MAX), faint, place);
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
    let [upper, lowest] = [glass.top, glass.lowest].map(i32::from);
    let top = upper.saturating_add(lowest.saturating_sub(upper).saturating_mul(drop.high.into()).wrapping_div(160));
    let y = top.saturating_add(lowest.saturating_sub(top).saturating_mul(fallen).wrapping_div(1_000));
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
    // Its trail is above it, and begins where the drop has hung.
    let part = const { Part::named(Family::Film, "dew") };
    let Some(own_part) = part.filter(|&own_part| scene.has_part(Some(own_part))) else { return };
    let hidden = top.saturating_sub(y).saturating_add(BELOW).saturating_sub(HEAD).clamp(0_i32, BELOW).saturating_cast();
    let [width, height] = DEW;
    let place = [
        LEFT.saturating_add(x).saturating_sub(i32::from(width).wrapping_shr(1)),
        TOP.saturating_add(y).saturating_sub(BELOW).saturating_add(i32::from(hidden)),
    ];
    scene.picture(Layer {
        alpha,
        frame,
        paint: Paint::Own(u8::MAX),
        part: own_part,
        place: place.map(i32::saturating_cast),
        window: Some(Window { from: [0, hidden], size: [width, height.saturating_sub(hidden)] }),
    });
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
    scene.steam(Steam {
        alpha: strength,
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
    fn each_drink_has_one_movement() {
        for drink in Drink::all() {
            let is_closed = (33..=39).contains(&drink.number());
            let own = [rim(drink).is_some(), glass(drink).is_some(), is_closed];
            assert_eq!(own.into_iter().filter(|&has| has).count(), 1, "{}", drink.number());
        }
    }

    #[test]
    fn a_drop_never_runs_up() {
        assert!((0..1_200).all(|share| soft(share) <= soft(share.strict_add(1))), "the way");
        assert_eq!([soft(0), soft(500), soft(1_000), soft(2_000)], [0, 500, 1_000, 1_000], "its ends");
        assert!(DROPS.iter().all(|drop| drop.begin.strict_add(drop.period) < LASTS), "each one comes");
    }
}
