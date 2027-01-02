//! Choice of the profile.

use super::{drinks, list, title};
use crate::{
    action::{Action, Owner, Page},
    client::Client,
    draw::{
        face::Icon,
        scene::{Colour, Scene},
        symbol::Sign,
    },
    screen::choices,
    words,
};
use ecam_messages::recipe::Profile;

/// Draw the profiles with their names.
pub fn draw(client: &Client, scene: &mut Scene) {
    title(words::PROFILES, scene);
    let active = choices(client).profile;
    for (number, profile) in (0..).zip((0..Profile::COUNT).filter_map(Profile::new)) {
        let Some(area) = list::line(number, list::LINE, 0, scene) else { continue };
        let name = drinks::name(client, profile, scene);
        list::choice(
            area.left(370),
            Some(Icon::Person),
            name.as_str(),
            profile == active,
            Action::User(profile),
            scene,
        );
        let edit = area.right(64);
        let colour = scene.touch(edit, Action::Go(Page::Letters(Owner::User(profile))), Colour::FAINT);
        scene.sign(edit, Sign::Pencil, colour);
        list::rule(area, scene);
    }
}
