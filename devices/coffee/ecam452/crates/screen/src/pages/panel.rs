//! Settings that are changed often, from the upper edge of the display.

use super::{KEYS, drinks, key, recipe, title};
use crate::{
    action::{Action, Page},
    client::Client,
    draw::{
        font::Type,
        scene::{Align, Area, Colour, Metal, Scene, Style},
    },
    screen::choices,
    topic::Topic,
    words::{self, Words},
};
use ecam_messages::state::Function;

/// Part with the values.
const ROOM: Area = Area::ALL.narrowed(18);

/// Draw brightness, tones, the profile, the menu, and the key to switch off. A
/// machine that is off has its own brightness, and a key to the settings.
pub fn draw(client: &Client, scene: &mut Scene) {
    title(Words("Schnelleinstellungen", "Quick settings"), scene);
    let is_off = client.state().is_some_and(|state| state.function == Function::Standby);
    brightness(if is_off { Topic::Dim } else { Topic::Brightness }, client, scene);
    tones(client, scene);
    let area = ROOM.lines(190, 238);
    let colour = scene.touch(area, Action::Go(Page::Profiles), Colour::TEXT);
    let style = Style::new(Type::State);
    scene.text(area, style.with(Colour::FAINT), Words("Profil", "Profile").tell(scene.language()));
    let name = drinks::name(client, choices(client).profile, scene);
    scene.text(area.without(130), style.at(Align::Right).with(colour), name.as_str());
    key(KEYS.left(218), Metal::Side, words::MENU, Action::Go(Page::Menu), scene);
    let (name_of, action) = if is_off {
        (words::SETTINGS, Action::Go(Page::Settings))
    } else {
        (words::function(Function::SwitchOff), Action::Run(Function::SwitchOff))
    };
    key(KEYS.right(218), Metal::Side, name_of, action, scene);
}

/// Draw a brightness, of which each step can be touched.
fn brightness(topic: Topic, client: &Client, scene: &mut Scene) {
    let Some(chosen) = topic.chosen(client.store()) else { return };
    let language = scene.language();
    let area = ROOM.lines(56, 122);
    scene.text(area.lines(0, 30), Style::new(Type::Side).with(Colour::FAINT), topic.name().tell(language));
    let value = topic.option(chosen, language);
    scene.text(area.lines(0, 30), Style::new(Type::State).at(Align::Right), value.as_str());
    let count = topic.count();
    // The first one in the standby is that of the day, which is the brightest.
    let first = u8::from(topic == Topic::Dim);
    let mut place = 0_u8;
    for (own, number) in (0..count).zip((first..count).chain(0..first)) {
        scene.touch(area.column(own.into(), count.into(), 0), Action::Pick(topic, number), Colour::TEXT);
        if number == chosen {
            place = own;
        }
    }
    let share = u32::from(place).saturating_add(1).saturating_mul(1_000).checked_div(count.into()).unwrap_or(0);
    recipe::rail(area.lines(34, 62), share, scene);
}

/// Draw the choice of the tones.
fn tones(client: &Client, scene: &mut Scene) {
    let topic = Topic::Tones;
    let Some(chosen) = topic.chosen(client.store()) else { return };
    let language = scene.language();
    let area = ROOM.lines(128, 184);
    scene.text(area, Style::new(Type::State).with(Colour::FAINT), topic.name().tell(language));
    let choice = area.right(300);
    scene.metal(choice, Metal::Choice, false);
    for number in 0..topic.count() {
        let own = choice.narrowed(3).lines(3, 53).column(number.into(), topic.count().into(), 0);
        let is_chosen = number == chosen;
        if is_chosen {
            scene.key(own, Metal::Chosen, Action::Pick(topic, number));
        }
        let usual = if is_chosen { Colour::INK } else { Colour::TEXT };
        let colour = scene.touch(own, Action::Pick(topic, number), usual);
        let text = topic.option(number, language);
        scene.text(own, Style::new(Type::Side).at(Align::Middle).with(colour), text.as_str());
    }
}
