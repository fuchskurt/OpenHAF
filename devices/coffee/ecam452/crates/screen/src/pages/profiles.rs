//! Choice of the profile.

use super::{GAP, drinks, head, list};
use crate::{
    action::{Action, Owner, Page},
    client::Client,
    scene::{Area, Colour, Scene, Style},
    screen::choices,
    symbol::Sign,
};
use ecam_messages::recipe::Profile;

/// Draw the profiles with their names.
pub fn draw(client: &Client, scene: &mut Scene) {
    head("Profile", scene);
    let active = choices(client).profile;
    for (number, profile) in (0..).zip((0..Profile::COUNT).filter_map(Profile::new)) {
        let area = list::line(number);
        choice(area.left(392), drinks::name(client, profile).as_str(), profile == active, Action::User(profile), scene);
        let edit = area.right(64);
        let colour = scene.touch(edit, Action::Go(Page::Letters(Owner::User(profile))), Colour::TILE);
        scene.panel(edit, colour);
        scene.sign(edit, Sign::Pencil, Colour::TEXT);
    }
}

/// Draw a line that can be chosen.
pub fn choice(area: Area, name: &str, is_chosen: bool, action: Action, scene: &mut Scene) {
    let colour = scene.touch(area, action, Colour::TILE);
    scene.panel(area, colour);
    if is_chosen {
        scene.sign(area.left(48), Sign::Check, Colour::GOLD);
    }
    let style = Style::TEXT.with(if is_chosen { Colour::GOLD } else { Colour::TEXT });
    scene.text(area.without(48).narrowed(GAP), style, name);
}
