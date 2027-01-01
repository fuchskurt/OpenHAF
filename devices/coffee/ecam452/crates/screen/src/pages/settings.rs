//! Settings, and a page for each of them.
#![cfg_attr(feature = "surface", expect(clippy::non_ascii_literal, reason = "the display has German words"))]

use super::{list, recipe, title};
use crate::{
    action::{Action, Page},
    client::Client,
    face::Icon,
    font::Type,
    line::Line,
    roll::Reach,
    scene::{Align, Area, Colour, Flow, Scene, Style},
    screen::{Look, choices},
    topic::Topic,
    words,
};
use ecam_messages::state::Function;
#[cfg(feature = "surface")]
use {
    super::{BODY, KEYS, key},
    crate::{scene::Metal, tone::Tone, words::Words},
    ecam_model::time::Millis,
};

/// Draw the list of the settings.
pub fn draw(look: &Look, client: &Client, scene: &mut Scene) {
    let language = scene.language();
    scene.within(list::VIEW);
    let mut number = 0_u16;
    for &topic in Topic::ALL {
        if let Some(area) = list::line(number, list::LINE, look.at, scene) {
            let value = topic.chosen(client.store()).map(|own| topic.option(own, language));
            let text = value.as_ref().map_or("", |line| line.as_str());
            list::item(area, Some(topic.icon()), topic.name(), text, Action::Go(Page::Topic(topic)), scene);
        }
        number = number.saturating_add(1);
    }
    if let Some(area) = list::line(number, list::LINE, look.at, scene) {
        let count: u32 = client.store().changes(choices(client).profile).count().saturating_cast();
        let text = Line::new().number(count);
        list::item(area, Some(Icon::Recipe), words::CHANGES, text.as_str(), Action::Go(Page::Changes), scene);
    }
    number = number.saturating_add(1);
    if let Some(area) = list::line(number, list::LINE, look.at, scene) {
        let action = Action::Go(Page::Ask(Function::Restore));
        list::item(area, Some(Icon::Undo), words::function(Function::Restore), "", action, scene);
    }
    list::finish(reach(), look.at, scene);
    title(words::SETTINGS, scene);
}

/// Get the room of the list.
pub fn reach() -> Reach {
    let count: u16 = Topic::ALL.len().saturating_cast();
    list::reach(count.saturating_add(2), list::LINE)
}

/// Draw a setting with all that can be chosen.
pub fn topic(topic: Topic, client: &Client, scene: &mut Scene) {
    let language = scene.language();
    title(topic.name(), scene);
    let area = Area::ALL.narrowed(18);
    let hint = Style::new(Type::Side).with(Colour::FAINT);
    scene.paragraph(area.lines(56, 82), hint, Flow::Top, topic.hint().tell(language));
    let Some(chosen) = topic.chosen(client.store()) else { return };
    let value = topic.option(chosen, language);
    scene.text(area.lines(94, 142), Style::new(Type::Name), value.as_str());
    let count = topic.count();
    let line = Area::ALL.narrowed(40).lines(150, 240);
    let last = count.saturating_sub(1).max(1);
    let share = u32::from(chosen).saturating_mul(1_000).checked_div(last.into()).unwrap_or_default();
    recipe::rail(line.lines(20, 48), share, scene);
    let width = line.width.checked_div(last.into()).unwrap_or_default();
    for number in 0..count {
        let middle = line.x.saturating_add(width.saturating_mul(number.into()));
        // nonzero: a constant.
        let left = middle.saturating_sub(width.wrapping_div(2));
        let own = Area { width: width.min(Area::ALL.width.saturating_sub(left)), x: left, ..line };
        let usual = if number == chosen { Colour::TEXT } else { Colour::FAINT };
        let colour = scene.touch(own, Action::Pick(topic, number), usual);
        if count <= 4 {
            let text = topic.option(number, language);
            let (align, place) = match number {
                0 => (Align::Left, area.left(width)),
                _ if number == last => (Align::Right, area.right(width)),
                _ => (Align::Middle, own),
            };
            let below = Area { y: line.y.saturating_add(56), height: 28, ..place };
            scene.text(below, Style::new(Type::Side).at(align).with(colour), text.as_str());
        }
    }
    #[cfg(feature = "surface")]
    if topic == Topic::Tones {
        key(KEYS.left(226), Metal::Side, Words("Anhören", "Listen"), Action::Go(Page::Sounds), scene);
    }
}

/// Draw the question whether the display can show 60 pictures for a second.
#[cfg(feature = "surface")]
pub fn quick(look: &Look, now: Millis, scene: &mut Scene) {
    let language = scene.language();
    title(Topic::Rate.name(), scene);
    let text = Words(
        "Ist das Bild ruhig und vollständig? Ohne Antwort kommen die 50 Bilder zurück.",
        "Is the picture steady and complete? Without an answer the 50 pictures come back.",
    );
    scene.paragraph(BODY.lines(4, 110), Style::new(Type::State), Flow::Top, text.tell(language));
    let rest = look.quick.map_or(0, |until| until.since(now));
    let share = rest.checked_div(super::super::screen::QUICK.wrapping_div(1_000)).unwrap_or_default();
    scene.bar(BODY.lines(130, 138), share, Colour::AMBER);
    key(KEYS.left(226), Metal::Main, Words("Bild ist gut", "Picture is good"), Action::Quick, scene);
    key(KEYS.right(208), Metal::Side, Words("Zurück", "Back"), Action::Back, scene);
}

/// Draw each tone to try it.
#[cfg(feature = "surface")]
pub fn sounds(scene: &mut Scene) {
    title(Topic::Tones.name(), scene);
    for (number, tone) in (0_u16..).zip(Tone::ALL) {
        // nonzero: a constant.
        let row = BODY.row(number.wrapping_shr(1), 5, 0);
        let own = row.column(number & 1, 2, 16);
        let colour = scene.touch(own, Action::Play(tone), Colour::TEXT);
        scene.text(own, Style::new(Type::State).with(colour), tone.words().tell(scene.language()));
        list::rule(own, scene);
    }
}
