//! Lines of a list with a value to change.

use super::{BODY, GAP};
use crate::{
    action::{Action, Value, Way},
    scene::{Align, Area, Colour, Scene, Style},
    symbol::Sign,
};

/// Lines of a page.
pub const LINES: u16 = 5;

/// Get the area of the line `number`.
pub const fn line(number: u16) -> Area { BODY.lines(0, 248).row(number, LINES, 6) }

/// Draw a name and its value with a key for less and one for more.
pub fn change(area: Area, name: &str, text: &str, value: Value, scene: &mut Scene) {
    scene.text(area.narrowed(GAP).left(180), Style::TEXT, name);
    let keys = area.right(272);
    for (own, sign, way) in [(keys.left(64), Sign::Minus, Way::Less), (keys.right(64), Sign::Plus, Way::More)] {
        let colour = scene.touch(own, Action::Change(value, way), Colour::TILE);
        scene.panel(own, colour);
        scene.sign(own, sign, Colour::TEXT);
    }
    scene.text(keys.narrowed(66), Style::TEXT.at(Align::Middle).with(Colour::GOLD), text);
}
