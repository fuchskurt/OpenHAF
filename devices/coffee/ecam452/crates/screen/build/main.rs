//! Draws the font and the symbols into masks with 4 bits of coverage for each
//! point, turned for the scan of the display.
#![expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::float_arithmetic,
    clippy::non_ascii_literal,
    reason = "the PC draws with floating-point numbers"
)]

mod face;
mod shape;
#[path = "../src/symbol.rs"] mod symbol;
mod symbols;

use crate::{
    face::{Face, Mask, Points},
    shape::Shape,
    symbols::{PICTURES, SIGNS},
};
use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont as _, point};
use core::error::Error;
use std::{env, fs, io, io::Write as _, path::Path};

/// Font.
const FONT: &str = "font/DejaVuSans.ttf";

/// Characters of a text beside those of ASCII.
const OTHERS: &str = "ÄÖÜäöüßé°–…·×−";

/// Characters of a large amount.
const AMOUNT: &str = "0123456789,−";

/// Centres of the four corners with a radius of 10 points in their squares: top
/// left, top right, bottom left and bottom right.
const CORNERS: [[f32; 2]; 4] = [[10.0, 10.0], [0.0, 10.0], [10.0, 0.0], [0.0, 0.0]];

/// Draw `characters` in lines with this `height`.
fn draw(
    font: &FontRef<'_>,
    height: f32,
    characters: impl Iterator<Item = char>,
    points: &mut Points,
) -> Result<Face, Box<dyn Error>> {
    let scaled = font.as_scaled(PxScale::from(height));
    let mut sorted: Vec<char> = characters.collect();
    sorted.sort_unstable();
    let mut face = Face::default();
    for character in sorted {
        let id = scaled.glyph_id(character);
        let mut mask = Mask::empty(scaled.h_advance(id).round() as u8);
        let glyph = id.with_scale_and_position(height, point(0.0, scaled.ascent().round()));
        if let Some(outline) = scaled.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            mask.size = [bounds.width() as usize, bounds.height() as usize];
            mask.place = [bounds.min.x.max(0.0) as u8, bounds.min.y.max(0.0) as u8];
            outline.draw(|_, _, coverage| mask.points.push(coverage));
        }
        face.add(u16::try_from(u32::from(character))?, &mask, points)?;
    }
    Ok(face)
}

/// Draw all faces into the folder of the build.
fn main() -> Result<(), Box<dyn Error>> {
    let mut out = io::stdout().lock();
    for file in ["build", FONT, "src/symbol.rs"] {
        writeln!(out, "cargo::rerun-if-changed={file}")?;
    }
    let bytes = fs::read(FONT)?;
    let font = FontRef::try_from_slice(&bytes)?;
    let text = || (' '..='~').chain(OTHERS.chars());
    let variable = env::var("OUT_DIR")?;
    let folder = Path::new(&variable);
    let mut points = Points::default();
    for (name, face) in [
        ("small", draw(&font, 20.0, text(), &mut points)?),
        ("text", draw(&font, 27.0, text(), &mut points)?),
        ("amount", draw(&font, 52.0, AMOUNT.chars(), &mut points)?),
        ("pictures", square(48, PICTURES.map(symbols::picture).into_iter(), &mut points)?),
        ("signs", square(24, SIGNS.map(symbols::sign).into_iter(), &mut points)?),
        ("corners", square(10, CORNERS.map(|centre| vec![Shape::disc(centre, 10.0)]).into_iter(), &mut points)?),
    ] {
        fs::write(folder.join(name), face.bytes())?;
    }
    fs::write(folder.join("points"), points.packed()?)?;
    Ok(())
}

/// Draw `symbols` in squares with this `side`.
fn square(side: u8, symbols: impl Iterator<Item = Vec<Shape>>, points: &mut Points) -> Result<Face, Box<dyn Error>> {
    let mut face = Face::default();
    for (code, shapes) in (0..).zip(symbols) {
        face.add(code, &Mask::square(side, &shapes).cropped(), points)?;
    }
    Ok(face)
}
