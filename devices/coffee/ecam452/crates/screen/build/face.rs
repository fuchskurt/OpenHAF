//! Masks of a face with their table.

use crate::shape::{Shape, coverage};
use core::num::TryFromIntError;

/// Bytes of an entry of the table.
const ENTRY: usize = 10;

/// Most points of a run.
const RUN: usize = 16;

/// Mask of a character or a symbol.
pub struct Mask {
    /// Distance to the next one in a line.
    pub advance: u8,
    /// Distance from the left and from the top of the line.
    pub place:   [u8; 2],
    /// Coverage of each point, line by line.
    pub points:  Vec<f32>,
    /// Width and height.
    pub size:    [usize; 2],
}

impl Mask {
    /// Get the mask without empty lines and columns at its edges.
    pub fn cropped(self) -> Self {
        let [width, height] = self.size;
        let is_used = |x: usize, y: usize| nibble(self.point(x, y)) > 0;
        let columns: Vec<usize> = (0..width).filter(|&x| (0..height).any(|y| is_used(x, y))).collect();
        let lines: Vec<usize> = (0..height).filter(|&y| (0..width).any(|x| is_used(x, y))).collect();
        let (Some((&left, &right)), Some((&top, &bottom))) =
            (columns.first().zip(columns.last()), lines.first().zip(lines.last()))
        else {
            return self;
        };
        let points = (top..=bottom).flat_map(|y| (left..=right).map(move |x| (x, y))).map(|(x, y)| self.point(x, y));
        Self {
            advance: self.advance,
            place:   [left as u8, top as u8],
            points:  points.collect(),
            size:    [(left..=right).count(), (top..=bottom).count()],
        }
    }

    /// Create a mask without a point.
    pub const fn empty(advance: u8) -> Self { Self { advance, place: [0; 2], points: Vec::new(), size: [0; 2] } }

    /// Get the coverage of a point, 0 outside.
    fn point(&self, x: usize, y: usize) -> f32 {
        let [width, _] = self.size;
        if x >= width {
            return 0.0;
        }
        self.points.get(y.saturating_mul(width).saturating_add(x)).copied().unwrap_or_default()
    }

    /// Draw `shapes` in a square with this `side`.
    pub fn square(side: u8, shapes: &[Shape]) -> Self {
        let points = (0..side).flat_map(|y| (0..side).map(move |x| [x, y])).map(|place| coverage(shapes, place));
        Self { advance: side, place: [0; 2], points: points.collect(), size: [side.into(); 2] }
    }
}

/// Points of all masks, each with 4 bits.
#[derive(Default)]
pub struct Points(Vec<u8>);

impl Points {
    /// Get the number of the points in bytes, and the packed points: a run of
    /// up to 16 points that are empty or full is one of them and the length
    /// less 1.
    pub fn packed(&self) -> Result<Vec<u8>, TryFromIntError> {
        let mut packed = Vec::new();
        for run in self.0.chunk_by(|one, next| one == next && is_even(*one)) {
            let &[value, ..] = run else { continue };
            for part in run.chunks(RUN) {
                packed.push(value);
                if is_even(value) {
                    packed.push(u8::try_from(part.len().saturating_sub(1))?);
                }
            }
        }
        // nonzero: a constant.
        let mut bytes = u16::try_from(self.0.len().wrapping_div(2))?.to_le_bytes().to_vec();
        bytes.extend(packed.chunks(2).map(|pair| pair.iter().rfold(0, |sum: u8, &own| sum.wrapping_shl(4) | own)));
        Ok(bytes)
    }
}

/// Table of a face: the codes with the places of their masks.
#[derive(Default)]
pub struct Face(Vec<[u8; ENTRY]>);

impl Face {
    /// Add a mask. The display is scanned column by column from the right, and
    /// the DMA2D wants an even number of points in each column.
    pub fn add(&mut self, code: u16, mask: &Mask, points: &mut Points) -> Result<(), TryFromIntError> {
        let [width, height] = mask.size;
        let even = height.saturating_add(height & 1);
        let [low, high] = code.to_le_bytes();
        // nonzero: a constant.
        let [first, second] = u16::try_from(points.0.len().wrapping_div(2))?.to_le_bytes();
        let [left, top] = mask.place;
        let (columns, lines) = (u8::try_from(width)?, u8::try_from(even)?);
        self.0.push([low, high, first, second, columns, lines, left, top, mask.advance, 0]);
        let places = (0..width).rev().flat_map(|x| (0..even).map(move |y| (x, y)));
        points.0.extend(places.map(|(x, y)| nibble(mask.point(x, y))));
        Ok(())
    }

    /// Get the bytes of the table.
    pub fn bytes(&self) -> Vec<u8> { self.0.iter().flatten().copied().collect() }
}

/// Whether a point is empty or full.
const fn is_even(point: u8) -> bool { matches!(point, 0 | 15) }

/// Get a `coverage` in 15 steps.
const fn nibble(coverage: f32) -> u8 { coverage.clamp(0.0, 1.0).mul_add(15.0, 0.5) as u8 }
