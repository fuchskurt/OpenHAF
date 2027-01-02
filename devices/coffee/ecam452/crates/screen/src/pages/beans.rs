//! Beans, what they change, and their test.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

use super::{KEYS, key, list, title};
use crate::{
    action::{Action, Owner, Page, Value},
    client::Client,
    draw::{
        face::Icon,
        font::Type,
        line::Line,
        scene::{Area, Colour, Flow, Metal, Scene, Style},
        symbol::Sign,
    },
    screen::{Look, choices},
    words::{self, Words},
};
use ecam_messages::setting::Place;
#[cfg(feature = "surface")]
use {
    super::{COLUMN, GAP},
    crate::{
        advice::{Advice, Drift, Taste},
        films::vessel,
        screen::Tasting,
    },
    ecam_messages::{drink::Drink, state::Function},
    ecam_pictures::{
        layer::{Layer, Paint},
        part::Size,
    },
};

/// Key that frees the place of beans.
const DELETE: Words = Words("Löschen", "Delete");
/// Height of a line on the page of some beans.
const LINE: u16 = 39;
/// Keys at the bottom of it.
const BOTTOM: Area = Area::ALL.narrowed(18).lines(254, 314);

/// Draw what the beans at a `place` change.
#[cfg_attr(not(feature = "surface"), expect(unused_variables, reason = "only the surface needs all of them"))]
pub fn blend(look: &Look, place: Place, client: &Client, scene: &mut Scene) {
    title(words::BEANS, scene);
    let Some(own) = client.store().beans(place) else { return };
    let language = scene.language();
    if let Some(name) = list::line(0, LINE, 0, scene) {
        let colour = scene.touch(name, Action::Go(Page::Letters(Owner::Beans(place))), Colour::AMBER);
        scene.sign(name.right(64), Sign::Pencil, Colour::FAINT);
        scene.text(name.left(370), Style::new(Type::Key).with(colour), own.name.as_str());
        list::rule(name, scene);
    }
    let dial = if own.dial.get() == 0 { Line::new().text("–") } else { Line::new().number(own.dial.get().into()) };
    let heat = own.temperature.map_or(Words("wie eingestellt", "as set"), words::temperature);
    for (number, (name, value, what)) in (1..).zip([
        (Words("Röstung", "Roast"), words::roast(own.roast).tell(language), Value::BeanRoast(place)),
        (Words("Mahlgrad", "Grinder dial"), dial.as_str(), Value::Dial(place)),
        (Words("Temperatur", "Temperature"), heat.tell(language), Value::BeanHeat(place)),
        (Words("Stärke", "Strength"), words::shift(own.shift).tell(language), Value::BeanShift(place)),
    ]) {
        if let Some(area) = list::line(number, LINE, 0, scene) {
            list::change(area, name, value, what, scene);
        }
    }
    key(BOTTOM.right(180), Metal::Side, DELETE, Action::Go(Page::Discard(place)), scene);
    #[cfg(feature = "surface")]
    {
        key(BOTTOM.left(236), Metal::Side, Words("Testen", "Test"), Action::Go(Page::Test(place)), scene);
        let drift =
            own.cup.and_then(|good| Drift::of(good, look.cups)).filter(|_| choices(client).beans == Some(place));
        if let Some(way) = drift {
            let text = way.words().tell(language);
            scene.cover(Area::ALL.lines(0, 58));
            title(Words::NONE, scene);
            let area = Area::ALL.without(60).left(400).lines(4, 48);
            scene.paragraph(area, Style::new(Type::Tile).with(Colour::AMBER), Flow::Middle, text);
        }
    }
}

/// Draw the question before beans are deleted.
pub fn discard(place: Place, client: &Client, scene: &mut Scene) {
    title(Words("Bohnen löschen?", "Delete the beans?"), scene);
    let Some(own) = client.store().beans(place) else { return };
    let area = Area::ALL.narrowed(18);
    scene.text(area.lines(70, 110), Style::new(Type::Name), own.name.as_str());
    let text = Words(
        "Name, Röstung, Mahlgrad und die gute Tasse werden gelöscht",
        "Name, roast, grinder dial and the good cup will be deleted",
    );
    let style = Style::new(Type::State).with(Colour::AMBER);
    scene.paragraph(area.lines(120, 230), style, Flow::Top, text.tell(scene.language()));
    key(KEYS.left(226), Metal::Stop, DELETE, Action::Delete(place), scene);
    key(KEYS.right(208), Metal::Side, Words("Zurück", "Back"), Action::Back, scene);
}

/// Draw the choice of the beans.
pub fn choice(client: &Client, scene: &mut Scene) {
    title(words::BEANS, scene);
    let language = scene.language();
    let active = choices(client).beans;
    if let Some(area) = list::line(0, list::LINE, 0, scene) {
        let name = Words("Keine Anpassung", "No adjustment").tell(language);
        list::choice(area, None, name, active.is_none(), Action::Choose(None), scene);
        list::rule(area, scene);
    }
    for (number, place) in (1..).zip((0..4).filter_map(Place::new)) {
        let Some(area) = list::line(number, list::LINE, 0, scene) else { continue };
        let name = client.store().beans(place).unwrap_or_default().name;
        list::rule(area, scene);
        if name.as_str().is_empty() {
            let colour = scene.touch(area, Action::Go(Page::Letters(Owner::Beans(place))), Colour::PALE);
            scene.sign(area.left(40), Sign::Plus, colour);
            let text = Words("Neue Bohnen", "New beans").tell(language);
            scene.text(area.without(48), Style::new(Type::State).with(colour), text);
            continue;
        }
        let (is_chosen, action) = (active == Some(place), Action::Choose(Some(place)));
        list::choice(area.left(370), Some(Icon::Bean), name.as_str(), is_chosen, action, scene);
        let side = area.right(64);
        let colour = scene.touch(side, Action::Go(Page::Blend(place)), Colour::FAINT);
        scene.sign(side, Sign::Pencil, colour);
    }
}

/// Draw the test espresso of the beans at a `place`.
#[cfg(feature = "surface")]
pub fn test(look: &Look, place: Place, client: &Client, scene: &mut Scene) {
    let language = scene.language();
    if let Some(part) = Drink::new(1).and_then(|drink| vessel::part(drink, Size::Large)) {
        let layer =
            Layer { alpha: u8::MAX, frame: 0, paint: Paint::Own(u8::MAX), part, place: [262, 30], window: None };
        scene.picture(layer);
    }
    title(Words("Testkaffee", "Test coffee"), scene);
    let name = client.store().beans(place).unwrap_or_default().name;
    let amber = Style::new(Type::State).with(Colour::AMBER);
    let text = Style::new(Type::State);
    let area = COLUMN.lines(56, 240);
    let below = scene.paragraph(area.lines(0, 52), amber, Flow::Top, name.as_str());
    let rest = Area { height: 240_u16.saturating_sub(below).saturating_sub(8), y: below.saturating_add(8), ..area };
    match look.tasting {
        Tasting::Asked(time) => {
            let result = Line::new().number(time.get().wrapping_div(10).into()).text(" s");
            let question = Words("Wie schmeckt er?", "How does it taste?").tell(language);
            let line = scene.text(rest.lines(0, 30), text, result.as_str());
            scene.text(rest.lines(30, 60).left(line.max(200)), text, question);
            for (number, taste) in (0_u16..).zip(Taste::ALL) {
                let whole = Area::ALL.narrowed(18).lines(190, 312);
                // nonzero: a constant.
                let own = whole.row(number.wrapping_div(3), 2, 2).column(number.wrapping_rem(3), 3, GAP);
                let metal = if taste == Taste::Fits { Metal::Main } else { Metal::Side };
                key(own, metal, taste.words(), Action::Taste(taste), scene);
            }
        },
        Tasting::Known(_, advice) => {
            scene.paragraph(rest, text, Flow::Top, advice.words().tell(language));
            let words = match advice {
                Advice::Coarser | Advice::Finer => Words("Verstanden", "Understood"),
                Advice::Keep => Words("Merken", "Keep"),
                Advice::Cooler | Advice::Hotter | Advice::Stronger | Advice::Weaker => Words("Übernehmen", "Apply"),
            };
            key(KEYS.left(226), Metal::Main, words, Action::Adopt, scene);
        },
        Tasting::None | Tasting::Running(_) => {
            let hint = Words(
                "40 ml Espresso mit diesen Bohnen. Tasse unterstellen. Die Maschine misst, wie schnell er fließt.",
                "40 ml of espresso with these beans. Place a cup below. The machine measures how fast it flows.",
            );
            let is_ready = client.state().is_some_and(|state| state.function == Function::Ready);
            let (style, own) = if is_ready { (text, hint) } else { (amber, words::TURN_ON) };
            scene.paragraph(rest, style, Flow::Top, own.tell(language));
            if is_ready {
                key(KEYS.left(226), Metal::Main, Words("Start", "Start"), Action::Test(place), scene);
            }
        },
    }
}
