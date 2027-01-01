//! Shapes of the symbols and how much they cover of a point.

use core::f32::consts::TAU;

/// Parts of a full circle.
const PARTS: u8 = 48;

/// Place with its distance from the left and from the top.
pub type Place = [f32; 2];

/// Kind of a shape.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Full circle around the first place with this radius.
    Disc(f32),
    /// Filled area between the places.
    Fill,
    /// Line through the places with this width.
    Line(f32),
}

/// Part of a symbol.
#[derive(Clone, Debug)]
pub struct Shape {
    /// Whether it is taken away from those before it.
    is_cut: bool,
    /// Kind.
    kind:   Kind,
    /// Places.
    places: Vec<Place>,
}

impl Shape {
    /// Create a part of a circle as a line: centre, radius, its begin and end
    /// in full turns from the right clockwise, and the width.
    pub fn arc([x, y]: Place, radius: f32, [begin, end]: [f32; 2], width: f32) -> Self {
        let share = minus(end, begin).mul_add(f32::from(PARTS).recip(), 0.0);
        let places = (0..=PARTS).map(|step| {
            let (sine, cosine) = f32::from(step).mul_add(share, begin).mul_add(TAU, 0.0).sin_cos();
            [cosine.mul_add(radius, x), sine.mul_add(radius, y)]
        });
        Self { is_cut: false, kind: Kind::Line(width), places: places.collect() }
    }

    /// Get it as one that is taken away from those before it.
    pub fn cut(self) -> Self { Self { is_cut: true, ..self } }

    /// Create a full circle.
    pub fn disc(centre: Place, radius: f32) -> Self {
        Self { is_cut: false, kind: Kind::Disc(radius), places: vec![centre] }
    }

    /// Get the distance of a place from the edge, negative inside.
    fn distance(&self, place: Place) -> f32 {
        let next = self.places.iter().cycle().skip(1);
        let edges = self.places.iter().zip(next).map(|(&from, &to)| [from, to]);
        let nearest = |count: usize| {
            edges.clone().take(count).map(|[from, to]| from_line(place, from, to)).fold(f32::INFINITY, f32::min)
        };
        match self.kind {
            Kind::Disc(radius) => minus(nearest(1), radius),
            Kind::Fill => {
                let [x, y] = place;
                let crossings = edges.clone().filter(|&[[x0, y0], [x1, y1]]| {
                    let share = minus(y, y0).mul_add(minus(y1, y0).recip(), 0.0);
                    (y0 > y) != (y1 > y) && x < share.mul_add(minus(x1, x0), x0)
                });
                let side = if crossings.count() & 1 == 1 { -1.0 } else { 1.0 };
                nearest(self.places.len()).mul_add(side, 0.0)
            },
            Kind::Line(width) => width.mul_add(-0.5, nearest(self.places.len().saturating_sub(1))),
        }
    }

    /// Create a filled area between corners.
    pub fn fill(places: &[Place]) -> Self { Self { is_cut: false, kind: Kind::Fill, places: places.to_vec() } }

    /// Create a line.
    pub fn line(places: &[Place], width: f32) -> Self {
        Self { is_cut: false, kind: Kind::Line(width), places: places.to_vec() }
    }
}

/// Get the distance between two places.
fn apart([x0, y0]: Place, [x1, y1]: Place) -> f32 { minus(x0, x1).hypot(minus(y0, y1)) }

/// Get how much `shapes` cover of the point at this place.
pub fn coverage(shapes: &[Shape], place: [u8; 2]) -> f32 {
    let centre = place.map(|own| f32::from(own) + 0.5);
    shapes.iter().fold(0.0_f32, |sum, shape| {
        let own = (0.5 - shape.distance(centre)).clamp(0.0, 1.0);
        if shape.is_cut { sum.min(1.0 - own) } else { sum.max(own) }
    })
}

/// Get the distance of a place from the line between two others.
fn from_line([x, y]: Place, [x0, y0]: Place, [x1, y1]: Place) -> f32 {
    let [right, down] = [minus(x1, x0), minus(y1, y0)];
    let square = right.mul_add(right, down.powi(2));
    let product = minus(x, x0).mul_add(right, minus(y, y0).mul_add(down, 0.0));
    let share = if square > 0.0 { product.mul_add(square.recip(), 0.0).clamp(0.0, 1.0) } else { 0.0 };
    apart([x, y], [share.mul_add(right, x0), share.mul_add(down, y0)])
}

/// Get `one` less `other`.
const fn minus(one: f32, other: f32) -> f32 { other.mul_add(-1.0, one) }
