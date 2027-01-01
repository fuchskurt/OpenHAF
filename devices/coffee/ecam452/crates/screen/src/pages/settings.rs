//! Settings.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]

use super::{Button, button, head, list, turner};
use crate::{
    action::{Action, Page, Value},
    client::Client,
    line::Line,
    scene::{Colour, Scene},
    screen::{Look, choices},
    words,
};
use ecam_messages::state::Function;

/// Draw the settings in two parts.
pub fn draw(look: &Look, client: &Client, scene: &mut Scene) {
    head("Einstellungen", scene);
    let store = client.store();
    let switch = |is_on: bool| if is_on { "ein" } else { "aus" };
    let (saving, tones) = store.switches().map_or(("", ""), |own| (switch(own.is_saving), switch(own.has_tones)));
    let brightness = Line::new().number(choices(client).brightness.get().into()).text(" %");
    let first = [
        ("Temperatur", store.temperature().map_or("", words::temperature), Value::Temperature),
        ("Ausschalten", store.auto_off().map_or("", words::auto_off), Value::AutoOff),
        ("Wasserhärte", store.hardness().map_or("", words::hardness), Value::Hardness),
        ("Energie sparen", saving, Value::Saving),
        ("Helligkeit", brightness.as_str(), Value::Brightness),
    ];
    let second =
        [("Töne", tones, Value::Tones), ("Fernsteuerung", store.radio().map_or("", words::radio), Value::Radio)];
    let sheet = look.sheet.min(1);
    let rows = if sheet == 0 { &first[..] } else { &second };
    for (number, &(name, text, value)) in (0..).zip(rows) {
        list::change(list::line(number), name, text, value, scene);
    }
    if sheet == 1 {
        let action = Action::Go(Page::Ask(Function::Restore));
        button(list::line(3), Button { action, colour: Colour::TILE, text: "Werkseinstellungen" }, scene);
    }
    _ = turner(sheet, 2, scene);
}
