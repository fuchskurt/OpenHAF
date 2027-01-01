//! Menu.

use super::{head, place, tile};
use crate::{
    action::{Action, Page},
    client::Client,
    scene::{Colour, Scene},
    symbol::Picture,
};
use ecam_messages::state::Function;

/// Draw the menu.
pub fn draw(client: &Client, scene: &mut Scene) {
    head("Men\u{fc}", scene);
    let is_off = client.state().is_some_and(|state| state.function == Function::Standby);
    let (power, switch) =
        if is_off { ("Einschalten", Function::SwitchOn) } else { ("Ausschalten", Function::SwitchOff) };
    for (number, (picture, name, action)) in (0..).zip([
        (Picture::Rinse, "Pflege", Action::Go(Page::Care)),
        (Picture::Gear, "Einstellungen", Action::Go(Page::Settings)),
        (Picture::User, "Profile", Action::Go(Page::Profiles)),
        (Picture::Beans, "Bohnen", Action::Go(Page::Beans)),
        (Picture::Info, "Information", Action::Go(Page::Information)),
        (Picture::Power, power, Action::Run(switch)),
    ]) {
        tile(place(number), picture, Colour::GOLD, name, action, scene);
    }
}
