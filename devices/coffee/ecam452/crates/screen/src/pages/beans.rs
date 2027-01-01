//! Beans and what they change.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]

use super::{BODY, Button, button, head, list, profiles};
use crate::{
    action::{Action, Owner, Page, Value},
    client::Client,
    line::Line,
    scene::{Colour, Scene, Style},
    screen::choices,
    symbol::Sign,
    words,
};
use ecam_messages::setting::Place;

/// Draw what the beans at a `place` change.
pub fn blend(place: Place, client: &Client, scene: &mut Scene) {
    head("Bohnen", scene);
    let Some(own) = client.store().beans(place) else { return };
    let name = list::line(0);
    let colour = scene.touch(name, Action::Go(Page::Letters(Owner::Beans(place))), Colour::TILE);
    scene.panel(name, colour);
    scene.sign(name.right(64), Sign::Pencil, Colour::TEXT);
    scene.text(name.narrowed(16).left(370), Style::TEXT, own.name.as_str());
    let dial = if own.dial.get() == 0 { Line::new().text("–") } else { Line::new().number(own.dial.get().into()) };
    let heat = own.temperature.map_or("normal", words::temperature);
    for (number, (title, value, what)) in (1..).zip([
        ("Mahlgrad", dial.as_str(), Value::Dial(place)),
        ("Temperatur", heat, Value::BeanHeat(place)),
        ("Stärke", words::shift(own.shift), Value::BeanShift(place)),
    ]) {
        list::change(list::line(number), title, value, what, scene);
    }
    let hint = "Den Mahlgrad von Hand einstellen, während die Mühle mahlt";
    scene.paragraph(BODY.lines(206, 262).left(310), Style::SMALL.with(Colour::FAINT), hint);
    let delete = Button { action: Action::Delete(place), colour: Colour::STOP, text: "Löschen" };
    button(BODY.lines(210, 258).right(144), delete, scene);
}

/// Draw the choice of the beans.
pub fn choice(client: &Client, scene: &mut Scene) {
    head("Bohnen", scene);
    let active = choices(client).beans;
    profiles::choice(list::line(0), "Keine Anpassung", active.is_none(), Action::Choose(None), scene);
    for (number, place) in (1..).zip((0..4).filter_map(Place::new)) {
        let area = list::line(number);
        let name = client.store().beans(place).unwrap_or_default().name;
        let edit = Action::Go(Page::Blend(place));
        if name.as_str().is_empty() {
            let create = Action::Go(Page::Letters(Owner::Beans(place)));
            let colour = scene.touch(area, create, Colour::TILE);
            scene.panel(area, colour);
            scene.sign(area.left(48), Sign::Plus, Colour::FAINT);
            scene.text(area.without(56), Style::TEXT.with(Colour::FAINT), "Neue Bohnen");
            continue;
        }
        profiles::choice(area.left(392), name.as_str(), active == Some(place), Action::Choose(Some(place)), scene);
        let side = area.right(64);
        let colour = scene.touch(side, edit, Colour::TILE);
        scene.panel(side, colour);
        scene.sign(side, Sign::Pencil, Colour::TEXT);
    }
}
