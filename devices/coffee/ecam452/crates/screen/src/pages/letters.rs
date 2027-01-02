//! Keyboard for a name.
#![expect(clippy::non_ascii_literal, reason = "the keyboard has German letters")]

#[cfg(feature = "surface")] use super::SIDE;
use super::{head, key};
use crate::{
    action::{Action, Letter},
    draw::{
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Metal, Scene, Style},
        symbol::Sign,
    },
    screen::{Caps, Look},
    words::Words,
};

/// Small letters, one line after the other.
const SMALL: [&str; 3] = ["qwertzuiopü", "asdfghjklöä", "yxcvbnmß"];
/// Large letters.
const LARGE: [&str; 3] = ["QWERTZUIOPÜ", "ASDFGHJKLÖÄ", "YXCVBNMß"];
/// Digits and signs.
const SIGNS: [&str; 3] = ["1234567890", "-+&/()%.,:!", "'\"?*#=_é"];

/// Draw the keyboard with the name.
pub fn draw(look: &Look, scene: &mut Scene) {
    let name = Line::new().text(look.name.as_str()).text("_");
    head(name.as_str(), scene);
    // The keys need the room of the line of light.
    #[cfg(feature = "surface")]
    scene.cover(SIDE);
    key(Area::ALL.lines(1, 51).right(90).left(84), Metal::Chosen, Words("OK", "OK"), Action::Name, scene);

    let keys = Area::ALL.narrowed(3).lines(56, 318);
    let rows = match look.caps {
        Caps::Large => LARGE,
        Caps::Signs => SIGNS,
        Caps::Small => SMALL,
    };
    for (number, letters) in (0..).zip(rows) {
        let line = keys.row(number, 4, 5);
        let begin = if number == 2 { 2 } else { 0 };
        for (place, letter) in (begin..).zip(letters.chars()) {
            let action = Action::Type(Letter::Add(letter));
            button(line.column(place, 11, 4), letter.encode_utf8(&mut [0; 4]), action, scene);
        }
    }
    let third = keys.row(2, 4, 5);
    let (shift, erase) = (third.column(0, 11, 4).wider(40), third.column(10, 11, 4));
    if look.caps != Caps::Signs {
        scene.key(shift, Metal::Tile, Action::Type(Letter::Shift));
        scene.sign(shift, Sign::Shift, if look.caps == Caps::Large { Colour::AMBER } else { Colour::TEXT });
    }
    scene.key(erase, Metal::Tile, Action::Type(Letter::Erase));
    scene.sign(erase, Sign::Erase, Colour::TEXT);
    let last = keys.row(3, 4, 5);
    let other = if look.caps == Caps::Signs { "abc" } else { "123" };
    button(last.left(100), other, Action::Type(Letter::Other), scene);
    let space = Words("Leerzeichen", "Space").tell(scene.language());
    button(last.without(104), space, Action::Type(Letter::Add(' ')), scene);
}

/// Draw a key of the keyboard.
fn button(area: Area, text: &str, action: Action, scene: &mut Scene) {
    scene.key(area, Metal::Tile, action);
    scene.text(area, Style::new(Type::Key).at(Align::Middle), text);
}
