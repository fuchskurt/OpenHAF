//! Menu.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{place, title};
use crate::{
    action::{Action, Page},
    client::Client,
    face::Disc,
    font::Type,
    scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
    words::{self, Words},
};
use ecam_messages::state::Function;

/// Draw the menu. The machine is only turned on with its own key.
pub fn draw(client: &Client, scene: &mut Scene) {
    title(Words("Menü", "Menu"), scene);
    let is_off = client.state().is_some_and(|state| state.function == Function::Standby);
    let count = if is_off { 5 } else { 6 };
    for (number, (symbol, name, action)) in (0..count).zip([
        (Disc::Care, words::CARE, Action::Go(Page::Care)),
        (Disc::Settings, words::SETTINGS, Action::Go(Page::Settings)),
        (Disc::Profiles, words::PROFILES, Action::Go(Page::Profiles)),
        (Disc::Beans, words::BEANS, Action::Go(Page::Beans)),
        (Disc::Information, words::INFORMATION, Action::Go(Page::Information)),
        (Disc::Power, words::function(Function::SwitchOff), Action::Run(Function::SwitchOff)),
    ]) {
        disc(place(number), symbol, name, Colour::TEXT, action, scene);
    }
}

/// Draw a symbol with its name below it.
pub fn disc(area: Area, symbol: Disc, name: Words, usual: Colour, action: Action, scene: &mut Scene) {
    let colour = scene.touch(area, action, usual);
    let style = Style::new(Type::Tile).at(Align::Middle).with(colour);
    let text = name.tell(scene.language());
    if scene.disc(area.lines(2, 102), symbol, colour != usual) {
        scene.text(area.lines(102, 126), style, text);
    } else {
        let own = area.narrowed(2).lines(4, 122);
        scene.metal(own, Metal::Tile, colour != usual);
        scene.paragraph(own.narrowed(6).lines(6, 112), style, Flow::Middle, text);
    }
}
