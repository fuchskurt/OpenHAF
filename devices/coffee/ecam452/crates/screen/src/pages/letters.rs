//! Keyboard for a name.
#![expect(clippy::non_ascii_literal, reason = "the keyboard has German letters")]

use super::{HEAD, head};
use crate::{
    action::{Action, Letter},
    line::Line,
    scene::{Align, Area, Colour, Scene, Style},
    screen::Look,
    symbol::Sign,
};

/// Small letters, one line after the other.
const SMALL: [&str; 3] = ["qwertzuiopü", "asdfghjklöä", "yxcvbnmß"];
/// Large letters.
const LARGE: [&str; 3] = ["QWERTZUIOPÜ", "ASDFGHJKLÖÄ", "YXCVBNMß"];
/// Digits and signs.
const SIGNS: [&str; 3] = ["1234567890", "-+&/()%.,:!", "'\"?*#=_é"];

/// Draw the keyboard with the name.
pub fn draw(look: &Look, scene: &mut Scene) {
    head("", scene);
    let field = Area::ALL.lines(2, HEAD).without(64).left(300);
    scene.panel(field, Colour::TILE);
    let name = Line::new().text(look.name.as_str()).text("_");
    scene.text(field.narrowed(12), Style::TEXT, name.as_str());
    let keep = Area::ALL.lines(2, HEAD).right(100).left(96);
    let colour = scene.touch(keep, Action::Name, Colour::GO);
    scene.panel(keep, colour);
    scene.text(keep, Style::TEXT.at(Align::Middle), "OK");

    let keys = Area::ALL.narrowed(3).lines(48, 318);
    let rows = match (look.has_signs, look.is_large) {
        (true, _) => SIGNS,
        (false, true) => LARGE,
        (false, false) => SMALL,
    };
    for (number, letters) in (0..).zip(rows) {
        let line = keys.row(number, 4, 5);
        let begin = if number == 2 { 2 } else { 0 };
        for (place, letter) in (begin..).zip(letters.chars()) {
            let action = Action::Type(Letter::Add(letter));
            key(line.column(place, 11, 4), letter.encode_utf8(&mut [0; 4]), action, scene);
        }
    }
    let third = keys.row(2, 4, 5);
    let (shift, erase) = (third.column(0, 11, 4), third.column(10, 11, 4));
    if !look.has_signs {
        let usual = if look.is_large { Colour::GOLD } else { Colour::TEXT };
        let back = scene.touch(shift.wider(40), Action::Type(Letter::Shift), Colour::TILE);
        scene.panel(shift.wider(40), back);
        scene.sign(shift.wider(40), Sign::Shift, usual);
    }
    let back = scene.touch(erase, Action::Type(Letter::Erase), Colour::TILE);
    scene.panel(erase, back);
    scene.sign(erase, Sign::Erase, Colour::TEXT);
    let last = keys.row(3, 4, 5);
    let other = if look.has_signs { "abc" } else { "123" };
    key(last.left(100), other, Action::Type(Letter::Other), scene);
    key(last.without(104), "Leerzeichen", Action::Type(Letter::Add(' ')), scene);
}

/// Draw a key.
fn key(area: Area, text: &str, action: Action, scene: &mut Scene) {
    let colour = scene.touch(area, action, Colour::TILE);
    scene.panel(area, colour);
    scene.text(area, Style::TEXT.at(Align::Middle), text);
}
