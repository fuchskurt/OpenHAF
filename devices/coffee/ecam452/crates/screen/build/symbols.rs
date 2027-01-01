//! Drawings of the symbols.

use crate::{
    shape::{Place, Shape},
    symbol::{Picture, Sign},
};

/// All large symbols in the order of their numbers.
pub const PICTURES: [Picture; 22] = [
    Picture::Beans,
    Picture::BrewUnit,
    Picture::Coffee,
    Picture::Container,
    Picture::Descale,
    Picture::Done,
    Picture::Espresso,
    Picture::Filter,
    Picture::Gear,
    Picture::Ice,
    Picture::Info,
    Picture::Latte,
    Picture::Link,
    Picture::Milk,
    Picture::Mug,
    Picture::Pot,
    Picture::Power,
    Picture::Rinse,
    Picture::Tank,
    Picture::Tea,
    Picture::User,
    Picture::Water,
];

/// All small symbols in the order of their numbers.
pub const SIGNS: [Sign; 12] = [
    Sign::Back,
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

/// Width of the lines of a large symbol.
const WIDE: f32 = 3.0;

/// Width of the lines of a small symbol.
const THIN: f32 = 2.6;

/// Outline of a drop around the middle of a large symbol.
const DROP: [Place; 12] = [
    [24.0, 5.0],
    [30.0, 14.0],
    [35.5, 23.0],
    [37.0, 30.0],
    [34.5, 37.5],
    [29.0, 42.0],
    [24.0, 43.0],
    [19.0, 42.0],
    [13.5, 37.5],
    [11.0, 30.0],
    [12.5, 23.0],
    [18.0, 14.0],
];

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

/// Draw a large symbol on 48 x 48 points.
#[expect(clippy::too_many_lines, reason = "it is a list of drawings")]
pub fn picture(picture: Picture) -> Vec<Shape> {
    match picture {
        Picture::Beans => vec![
            bean([17.0, 18.0]),
            bean([31.0, 31.0]),
            Shape::line(&[[24.5, 10.5], [19.0, 15.0], [15.5, 21.0], [9.5, 25.5]], 2.0).cut(),
            Shape::line(&[[38.5, 23.5], [33.0, 28.0], [29.5, 34.0], [23.5, 38.5]], 2.0).cut(),
        ],
        Picture::BrewUnit => vec![
            closed(&[[13.0, 15.0], [35.0, 15.0], [35.0, 34.0], [13.0, 34.0]], WIDE),
            Shape::line(&[[24.0, 15.0], [24.0, 5.5]], WIDE),
            Shape::line(&[[17.0, 5.5], [31.0, 5.5]], WIDE),
            Shape::line(&[[13.0, 22.0], [35.0, 22.0]], WIDE),
            Shape::line(&[[20.0, 34.0], [20.0, 41.0]], WIDE),
            Shape::line(&[[28.0, 34.0], [28.0, 41.0]], WIDE),
        ],
        Picture::Coffee => vec![
            Shape::line(
                &[[8.0, 20.0], [9.5, 31.0], [14.0, 37.0], [27.0, 37.0], [31.5, 31.0], [33.0, 20.0], [8.0, 20.0]],
                WIDE,
            ),
            Shape::fill(&[[9.0, 25.0], [32.0, 25.0], [31.0, 32.0], [27.0, 37.0], [14.0, 37.0], [10.0, 32.0]]),
            Shape::arc([33.5, 26.0], 6.0, [-0.25, 0.25], WIDE),
            Shape::line(&[[6.0, 43.0], [37.0, 43.0]], WIDE),
            steam(15.5),
            steam(25.5),
        ],
        Picture::Container => vec![
            closed(&[[7.0, 21.0], [41.0, 21.0], [37.0, 41.0], [11.0, 41.0]], WIDE),
            Shape::fill(&[[9.5, 30.0], [38.5, 30.0], [37.0, 41.0], [11.0, 41.0]]),
            Shape::disc([17.0, 13.0], 3.4),
            Shape::disc([25.0, 9.0], 3.4),
            Shape::disc([32.0, 14.0], 3.4),
        ],
        Picture::Descale => vec![closed(&DROP, WIDE), Shape::line(&[[18.0, 31.0], [22.5, 35.5], [30.5, 25.5]], WIDE)],
        Picture::Done => vec![
            Shape::arc([24.0, 24.0], 18.5, [0.0, 1.0], WIDE),
            Shape::line(&[[15.0, 25.0], [21.5, 31.5], [33.5, 17.5]], 3.6),
        ],
        Picture::Espresso => vec![
            Shape::line(
                &[[12.0, 24.0], [13.5, 32.5], [17.0, 36.5], [26.0, 36.5], [29.5, 32.5], [31.0, 24.0], [12.0, 24.0]],
                WIDE,
            ),
            Shape::fill(&[[12.5, 28.0], [30.5, 28.0], [29.5, 32.5], [26.0, 36.5], [17.0, 36.5], [13.5, 32.5]]),
            Shape::arc([31.0, 29.0], 4.5, [-0.25, 0.25], WIDE),
            Shape::line(&[[9.0, 42.5], [34.0, 42.5]], WIDE),
            steam(21.5),
        ],
        Picture::Filter => vec![
            closed(&[[14.0, 12.0], [34.0, 12.0], [34.0, 42.0], [14.0, 42.0]], WIDE),
            Shape::line(&[[20.0, 12.0], [20.0, 6.0], [28.0, 6.0], [28.0, 12.0]], WIDE),
            Shape::line(&[[20.0, 20.0], [20.0, 34.0]], WIDE),
            Shape::line(&[[28.0, 20.0], [28.0, 34.0]], WIDE),
        ],
        Picture::Gear => {
            let mut shapes: Vec<Shape> = [[0.0, 1.0], [0.707, 0.707], [1.0, 0.0], [0.707, -0.707]]
                .into_iter()
                .map(|[x, y]: Place| {
                    let [far, near] =
                        [19.0_f32, -19.0].map(|length| [x.mul_add(length, 24.0), y.mul_add(length, 24.0)]);
                    Shape::line(&[far, near], 7.5)
                })
                .collect();
            shapes.extend([Shape::disc([24.0, 24.0], 14.5), Shape::disc([24.0, 24.0], 6.5).cut()]);
            shapes
        },
        Picture::Ice => vec![
            Shape::line(&[[11.0, 9.0], [14.5, 42.0], [33.5, 42.0], [37.0, 9.0]], WIDE),
            Shape::fill(&[[12.8, 30.0], [35.2, 30.0], [33.5, 42.0], [14.5, 42.0]]),
            closed(&[[16.0, 17.5], [24.5, 15.5], [26.5, 24.0], [18.0, 26.0]], 2.4),
            closed(&[[27.0, 12.0], [33.5, 14.0], [31.5, 20.5], [27.5, 19.5]], 2.4),
        ],
        Picture::Info => vec![
            Shape::arc([24.0, 24.0], 18.5, [0.0, 1.0], WIDE),
            Shape::disc([24.0, 15.0], 2.7),
            Shape::line(&[[24.0, 22.0], [24.0, 34.0]], 4.0),
        ],
        Picture::Latte => vec![
            Shape::line(&[[13.0, 6.0], [16.0, 42.0], [32.0, 42.0], [35.0, 6.0]], WIDE),
            Shape::fill(&[[14.5, 21.0], [33.5, 21.0], [32.6, 31.0], [15.4, 31.0]]),
            Shape::line(&[[14.0, 14.0], [34.0, 14.0]], 2.4),
        ],
        Picture::Link => vec![
            Shape::arc([24.0, 38.0], 2.0, [0.0, 1.0], 4.0),
            Shape::arc([24.0, 38.0], 12.0, [0.64, 0.86], WIDE),
            Shape::arc([24.0, 38.0], 20.0, [0.64, 0.86], WIDE),
            Shape::arc([24.0, 38.0], 28.0, [0.64, 0.86], WIDE),
            Shape::line(&[[9.0, 42.0], [39.0, 7.0]], 8.5).cut(),
            Shape::line(&[[9.0, 42.0], [39.0, 7.0]], WIDE),
        ],
        Picture::Milk => vec![
            closed(&[[12.0, 20.0], [36.0, 20.0], [36.0, 42.0], [12.0, 42.0]], WIDE),
            Shape::fill(&[[12.0, 29.0], [36.0, 29.0], [36.0, 42.0], [12.0, 42.0]]),
            Shape::line(&[[10.0, 14.0], [38.0, 14.0]], 5.0),
            Shape::line(&[[15.0, 12.0], [15.0, 6.0], [6.0, 6.0], [6.0, 12.0]], WIDE),
        ],
        Picture::Mug => vec![
            closed(&[[13.0, 14.0], [35.0, 14.0], [32.0, 43.0], [16.0, 43.0]], WIDE),
            Shape::line(&[[10.5, 12.5], [37.5, 12.5]], 4.5),
            Shape::line(&[[16.0, 6.5], [32.0, 6.5]], 4.0),
            Shape::fill(&[[14.5, 23.0], [33.5, 23.0], [32.5, 34.0], [15.5, 34.0]]),
        ],
        Picture::Pot => vec![
            Shape::line(
                &[[13.0, 12.0], [9.0, 36.0], [13.0, 42.0], [29.0, 42.0], [33.0, 36.0], [29.0, 12.0], [13.0, 12.0]],
                WIDE,
            ),
            Shape::fill(&[[11.0, 26.0], [31.0, 26.0], [33.0, 36.0], [29.0, 42.0], [13.0, 42.0], [9.0, 36.0]]),
            Shape::line(&[[30.0, 15.0], [39.0, 15.0], [39.5, 30.0], [33.0, 33.0]], WIDE),
            Shape::line(&[[16.0, 6.5], [26.0, 6.5]], 4.0),
        ],
        Picture::Power => {
            vec![Shape::arc([24.0, 25.5], 16.5, [-0.14, 0.64], 4.0), Shape::line(&[[24.0, 5.0], [24.0, 23.0]], 4.0)]
        },
        Picture::Rinse => vec![
            Shape::line(&[[10.0, 10.0], [38.0, 10.0]], 5.0),
            Shape::line(&[[16.0, 18.0], [16.0, 26.0]], WIDE),
            Shape::line(&[[24.0, 18.0], [24.0, 30.0]], WIDE),
            Shape::line(&[[32.0, 18.0], [32.0, 26.0]], WIDE),
            Shape::arc([24.0, 30.0], 16.0, [0.06, 0.44], WIDE),
        ],
        Picture::Tank => vec![
            Shape::line(&[[10.0, 8.0], [10.0, 42.0], [38.0, 42.0], [38.0, 8.0]], WIDE),
            Shape::fill(&[
                [10.0, 25.0],
                [15.0, 22.5],
                [20.0, 22.5],
                [28.0, 26.0],
                [33.0, 26.0],
                [38.0, 23.5],
                [38.0, 42.0],
                [10.0, 42.0],
            ]),
            Shape::line(&[[24.0, 5.5], [24.0, 16.5]], WIDE),
            Shape::line(&[[19.0, 12.5], [24.0, 17.0], [29.0, 12.5]], WIDE),
        ],
        Picture::Tea => vec![
            Shape::line(
                &[[8.0, 20.0], [9.5, 31.0], [14.0, 37.0], [27.0, 37.0], [31.5, 31.0], [33.0, 20.0], [8.0, 20.0]],
                WIDE,
            ),
            Shape::arc([33.5, 26.0], 6.0, [-0.25, 0.25], WIDE),
            Shape::line(&[[6.0, 43.0], [37.0, 43.0]], WIDE),
            Shape::line(&[[19.0, 20.0], [19.0, 27.0]], 2.0),
            closed(&[[16.0, 27.0], [22.0, 27.0], [22.0, 32.5], [16.0, 32.5]], 2.4),
            steam(15.5),
            steam(25.5),
        ],
        Picture::User => vec![
            Shape::disc([24.0, 15.0], 8.5),
            Shape::fill(&[
                [7.5, 42.0],
                [9.0, 34.0],
                [14.0, 29.0],
                [21.0, 27.0],
                [27.0, 27.0],
                [34.0, 29.0],
                [39.0, 34.0],
                [40.5, 42.0],
            ]),
        ],
        Picture::Water => vec![
            Shape::line(&[[12.0, 7.0], [15.0, 42.0], [33.0, 42.0], [36.0, 7.0]], WIDE),
            Shape::fill(&[[13.0, 20.0], [35.0, 20.0], [33.0, 42.0], [15.0, 42.0]]),
        ],
    }
}

/// Draw a small symbol on 24 x 24 points.
pub fn sign(sign: Sign) -> Vec<Shape> {
    match sign {
        Sign::Back => vec![Shape::line(&[[15.5, 4.0], [7.5, 12.0], [15.5, 20.0]], 3.0)],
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

/// Draw a bean around its centre.
fn bean([x, y]: Place) -> Shape {
    let places =
        [[9.0, -8.0], [3.0, -9.5], [-5.0, -5.0], [-9.5, 2.0], [-9.0, 8.0], [-3.0, 9.5], [5.0, 5.0], [9.5, -2.0]];
    Shape::fill(&places.map(|[right, down]: Place| [right.mul_add(1.0, x), down.mul_add(1.0, y)]))
}

/// Draw steam above a cup.
fn steam(x: f32) -> Shape {
    let places = [[0.0, 15.0], [-2.0, 12.5], [0.0, 10.0], [2.0, 7.5], [0.0, 5.0]];
    Shape::line(&places.map(|[right, y]: Place| [right.mul_add(1.0, x), y]), 2.4)
}
