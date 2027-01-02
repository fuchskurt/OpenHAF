//! Recipes that the user has changed.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{KEYS, key, list, title};
use crate::{
    action::{Action, Page},
    client::Client,
    draw::{
        font::Type,
        scene::{Area, Colour, Flow, Metal, Scene, Style},
    },
    input::roll::Reach,
    screen::{Look, choices},
    words::{self, Words},
};
use ecam_messages::recipe::Key;

/// Draw the changed recipes of the active profile.
pub fn draw(look: &Look, client: &Client, scene: &mut Scene) {
    let language = scene.language();
    scene.within(list::VIEW);
    let mut changes = client.store().changes(choices(client).profile).peekable();
    if changes.peek().is_none() {
        let style = Style::new(Type::State).with(Colour::FAINT);
        let text = Words("Alle Getränke haben das Rezept der Firmware", "All drinks have the recipe of the firmware");
        scene.paragraph(list::VIEW.lines(20, 120), style, Flow::Top, text.tell(language));
    }
    for (number, own) in (0..).zip(changes) {
        if let Some(area) = list::line(number, list::LINE, look.at, scene) {
            let size = words::size(own.key.drink, own.key.size).tell(language);
            list::item(area, None, words::drink(own.key.drink), size, Action::Go(Page::Revert(own.key)), scene);
        }
    }
    list::finish(reach(client), look.at, scene);
    title(words::CHANGES, scene);
}

/// Get the room of the list.
pub fn reach(client: &Client) -> Reach {
    let count = client.store().changes(choices(client).profile).count();
    list::reach(count.saturating_cast(), list::LINE)
}

/// Draw the question before a recipe goes back to that of the firmware.
pub fn revert(own: Key, scene: &mut Scene) {
    let language = scene.language();
    title(Words("Rezept zurücksetzen?", "Reset the recipe?"), scene);
    let area = Area::ALL.narrowed(18);
    scene.text(area.lines(70, 110), Style::new(Type::Name), words::full(own.drink, language).as_str());
    let style = Style::new(Type::State).with(Colour::AMBER);
    let text = Words("Deine Änderung geht verloren", "Your change will be lost");
    scene.text(area.lines(120, 150), Style::new(Type::State), words::size(own.drink, own.size).tell(language));
    scene.paragraph(area.lines(156, 230), style, Flow::Top, text.tell(language));
    key(KEYS.left(226), Metal::Main, Words("Zurücksetzen", "Reset"), Action::Revert(own), scene);
    key(KEYS.right(208), Metal::Side, Words("Zurück", "Back"), Action::Back, scene);
}
