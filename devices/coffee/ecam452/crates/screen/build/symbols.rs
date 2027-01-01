//! Drawings of the symbols.

use crate::{
    shape::{Place, Shape},
    symbol::Sign,
};
use core::f32::consts::TAU;

/// All small symbols in the order of their numbers.
pub const SIGNS: [Sign; 14] = [
    Sign::Back,
    Sign::Bean,
    Sign::BeanEmpty,
    Sign::Check,
    Sign::Erase,
    Sign::Menu,
    Sign::Minus,
    Sign::Next,
    Sign::Pencil,
    Sign::Plus,
    Sign::Shift,
    Sign::Star,
    Sign::StarEmpty,
    Sign::Warning,
];

/// Fold of a coffee bean.
const FOLD: [Place; 5] = [[6.9, 19.3], [10.6, 15.8], [12.0, 12.0], [13.4, 8.2], [17.1, 4.7]];

/// Width of the lines of a small symbol.
const THIN: f32 = 2.6;

/// Corners of a star in a small symbol.
const STAR: [Place; 10] = [
    [12.0, 1.5],
    [15.1, 8.3],
    [22.5, 9.1],
    [17.0, 14.1],
    [18.5, 21.4],
    [12.0, 17.7],
    [5.5, 21.4],
    [7.0, 14.1],
    [1.5, 9.1],
    [8.9, 8.3],
];

/// Create a closed line.
fn closed(places: &[Place], width: f32) -> Shape {
    let round: Vec<Place> = places.iter().chain(places.first()).copied().collect();
    Shape::line(&round, width)
}

/// Draw a small symbol on 24 x 24 points.
pub fn sign(sign: Sign) -> Vec<Shape> {
    match sign {
        Sign::Back => vec![Shape::line(&[[15.5, 4.0], [7.5, 12.0], [15.5, 20.0]], 3.0)],
        Sign::Bean => vec![Shape::fill(&bean()), Shape::line(&FOLD, 2.0).cut()],
        Sign::BeanEmpty => vec![closed(&bean(), 2.0), Shape::line(&FOLD, 2.0)],
        Sign::Check => vec![Shape::line(&[[3.5, 12.5], [9.5, 18.5], [20.5, 5.5]], 3.0)],
        Sign::Erase => vec![
            closed(&[[1.5, 12.0], [8.0, 5.0], [22.0, 5.0], [22.0, 19.0], [8.0, 19.0]], 2.2),
            Shape::line(&[[11.5, 8.8], [17.9, 15.2]], 2.2),
            Shape::line(&[[17.9, 8.8], [11.5, 15.2]], 2.2),
        ],
        Sign::Menu => [5.0, 12.0, 19.0].into_iter().map(|y| Shape::line(&[[3.0, y], [21.0, y]], THIN)).collect(),
        Sign::Minus => vec![Shape::line(&[[4.0, 12.0], [20.0, 12.0]], 3.0)],
        Sign::Next => vec![Shape::line(&[[8.5, 4.0], [16.5, 12.0], [8.5, 20.0]], 3.0)],
        Sign::Pencil => vec![
            Shape::line(&[[16.5, 7.5], [8.0, 16.0]], 5.5),
            Shape::line(&[[19.3, 4.7], [19.5, 4.5]], 5.0),
            Shape::fill(&[[2.5, 21.5], [4.3, 15.2], [8.8, 19.7]]),
        ],
        Sign::Plus => {
            vec![Shape::line(&[[4.0, 12.0], [20.0, 12.0]], 3.0), Shape::line(&[[12.0, 4.0], [12.0, 20.0]], 3.0)]
        },
        Sign::Shift => {
            vec![closed(
                &[[12.0, 3.0], [21.0, 12.0], [16.0, 12.0], [16.0, 20.0], [8.0, 20.0], [8.0, 12.0], [3.0, 12.0]],
                2.2,
            )]
        },
        Sign::Star => vec![Shape::fill(&STAR)],
        Sign::StarEmpty => vec![closed(&STAR, 1.8)],
        Sign::Warning => vec![
            closed(&[[12.0, 3.0], [22.0, 20.5], [2.0, 20.5]], 2.2),
            Shape::line(&[[12.0, 9.0], [12.0, 14.0]], 2.2),
            Shape::disc([12.0, 17.2], 1.3),
        ],
    }
}

/// Get the outline of a coffee bean.
fn bean() -> Vec<Place> {
    (0..32_u8)
        .map(|step| {
            let (sine, cosine) = (f32::from(step) * TAU / 32.0).sin_cos();
            [
                6.6_f32.mul_add(cosine * 0.825, 9.6 * sine * 0.565) + 12.0,
                9.6_f32.mul_add(sine * 0.825, -6.6 * cosine * 0.565) + 12.0,
            ]
        })
        .collect()
}
