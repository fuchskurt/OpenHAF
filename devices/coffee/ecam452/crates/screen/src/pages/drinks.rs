//! Drinks of a key.
#![expect(clippy::non_ascii_literal, reason = "the display has German words")]

#[cfg(feature = "surface")] use super::SIDE;
use super::{colour, handle, place};
use crate::{
    action::{Action, Filter, Page},
    client::Client,
    draw::{
        font::Type,
        line::Line,
        scene::{Align, Area, Colour, Flow, Metal, Scene, Style},
        symbol::Sign,
    },
    input::roll::{Axis, Reach},
    screen::{Look, choices},
    words::{self, Words},
};
use ecam_messages::{
    drink::{Drink, Page as Deck},
    recipe::Profile,
    setting::Favourites,
    state::State,
};
use ecam_model::time::Millis;
#[cfg(feature = "surface")]
use {
    super::idle,
    crate::{
        draw::scene::{Shape, centred},
        films::milk,
        films::vessel,
    },
    ecam_messages::{
        drink::Extra,
        recipe::{Key, STEP, Size as Amount},
    },
    ecam_model::observation::Accessory,
    ecam_pictures::{
        layer::{Layer, Paint, Scaled},
        part::{Family, Part, Size},
    },
};

/// Drinks of a part.
const TILES: u16 = 6;
/// Distance between two large drinks in points.
#[cfg(feature = "surface")]
const WAY: u16 = 170;
/// Time in ms for which each alarm is shown.
const TURN: u64 = 3_000;
/// Most dots for the parts.
const DOTS: u16 = 8;
/// Line at the bottom.
pub const FOOT: Area = Area::ALL.narrowed(72).lines(294, 318);

/// Get the chosen drinks.
fn all(look: &Look, client: &Client) -> impl Iterator<Item = Drink> {
    let (filter, favourites) = (look.filter, favourites(client));
    Drink::all().filter(move |&drink| match filter {
        Filter::All => true,
        Filter::Deck(deck) => drink.page() == deck,
        Filter::Favourites => favourites.contains(drink),
    })
}

/// Draw the drinks.
pub fn draw(look: &Look, now: Millis, client: &Client, scene: &mut Scene) {
    let count: u16 = all(look, client).count().saturating_cast();
    let language = scene.language();
    if count == 0 {
        let text = Words(
            "Noch keine Favoriten. Der Stern auf der Seite eines Getränks fügt es hinzu.",
            "No favourites yet. The star on the page of a drink adds it.",
        );
        let style = Style::new(Type::State).at(Align::Middle).with(Colour::FAINT);
        scene.paragraph(Area::ALL.narrowed(50).lines(90, 230), style, Flow::Middle, text.tell(language));
    }
    let Some(state) = client.state() else { return };
    #[cfg(feature = "surface")]
    if look.is_single {
        single(look, now, count, client, state, scene);
    } else {
        six(look, client, state, scene);
    }
    #[cfg(not(feature = "surface"))]
    six(look, client, state, scene);
    head(look, client, scene);
    if alarm(now, state, FOOT, scene) || count == 0 {
        return;
    }
    #[cfg(feature = "surface")]
    view(scene);
    #[cfg(feature = "surface")]
    if client.has_clock() {
        // From there the time and the tiles come.
        scene.rod(SIDE, Colour::FAINT);
    }
    let room = reach(look, client);
    let parts = room.most.checked_div(room.step).unwrap_or_default().saturating_add(1);
    let at = look.at.saturating_add(i32::from(room.step).wrapping_shr(1)).checked_div(room.step.into());
    dots(FOOT, [parts, at.unwrap_or_default().saturating_cast()], colour(look.filter), scene);
}

/// Draw title and profile, and the line from which the menu comes.
fn head(look: &Look, client: &Client, scene: &mut Scene) {
    let area = Area::ALL.lines(0, 52);
    let text = words::filter(look.filter).tell(scene.language());
    scene.text(area.without(20).left(190), Style::new(Type::Title).with(colour(look.filter)), text);
    let own = name(client, choices(client).profile, scene);
    #[cfg(feature = "surface")]
    if look.is_single {
        // A tall glass has the middle, so the name is below the title.
        let faint = scene.touch(area.left(210), Action::Go(Page::Profiles), Colour::PALE);
        scene.text(Area::ALL.without(20).left(130).lines(42, 64), Style::new(Type::Tile).with(faint), own.as_str());
        handle(scene);
        return;
    }
    let user = area.without(280).left(180);
    let faint = scene.touch(user, Action::Go(Page::Profiles), Colour::PALE);
    scene.text(user, Style::new(Type::Tile).at(Align::Right).with(faint), own.as_str());
    handle(scene);
}

/// Draw six small drinks for each part.
fn six(look: &Look, client: &Client, state: &State, scene: &mut Scene) {
    let favourites = favourites(client);
    for (number, drink) in (0_u16..).zip(all(look, client)) {
        // nonzero: a constant.
        let (part, rest) = (number.wrapping_div(TILES), number.wrapping_rem(TILES));
        let shift = i32::from(part).saturating_mul(Area::ALL.width.into()).saturating_sub(look.at);
        if shift.unsigned_abs() >= Area::ALL.width.into() {
            continue;
        }
        scene.move_by([shift.saturating_cast(), 0]);
        let is_star = look.filter != Filter::Favourites && favourites.contains(drink);
        let name = name_of(look.filter, drink, scene);
        tile(place(rest), drink, name.as_str(), [is_star, drink.fits(state.accessory)], scene);
    }
    scene.move_by([0; 2]);
}

/// Get the name of a drink among the drinks of a `filter`. Only those to go do
/// not need their whole one.
fn name_of(filter: Filter, drink: Drink, scene: &Scene) -> Line {
    if filter == Filter::Deck(Deck::ToGo) {
        Line::new().text(words::drink(drink).tell(scene.language()))
    } else {
        words::full(drink, scene.language())
    }
}

/// Draw a small drink with its name, whether it is a favourite, and whether its
/// accessory `fits`.
fn tile(area: Area, drink: Drink, text: &str, [is_star, fits]: [bool; 2], scene: &mut Scene) {
    let action = Action::Go(Page::Recipe(drink));
    let usual = if fits || cfg!(feature = "surface") { Colour::TEXT } else { Colour::PALE };
    let style = Style::new(Type::Tile).at(Align::Middle);
    #[cfg(feature = "surface")]
    if let Some(part) = vessel::part(drink, Size::Tile)
        && scene.has(part)
    {
        let ink = scene.touch(area, action, usual);
        let own = centred(area.lines(0, 104), [120, 110]);
        scene.picture(Layer {
            alpha: u8::MAX,
            frame: 0,
            paint: Paint::Own(if ink == usual { u8::MAX } else { 170 }),
            part,
            place: [own.x, area.y].map(u16::saturating_cast),
            window: None,
        });
        if !fits {
            accessory(area.right(28).lines(6, 30), drink, scene);
        }
        let name = area.lines(103, 125).narrowed(if is_star { 10 } else { 0 });
        let length = scene.text(name, style.with(ink), text);
        // nonzero: a constant.
        let middle = name.x.saturating_add(name.width.saturating_sub(length).wrapping_div(2));
        star(Area { width: 16, x: middle.saturating_sub(21), ..name }, is_star, scene);
        return;
    }
    let own = area.narrowed(2).lines(4, 122);
    scene.key(own, Metal::Tile, action);
    scene.paragraph(own.narrowed(6).lines(6, 112), style.with(usual), Flow::Middle, text);
    star(own.right(32).lines(4, 32), is_star, scene);
}

/// Draw the line at the lower edge, from which the other view of the drinks
/// comes. A touch of it changes the view, too.
#[cfg(feature = "surface")]
fn view(scene: &mut Scene) {
    if scene.album().is_some() {
        let colour = scene.touch(Area { height: 26, width: 140, x: 170, y: 294 }, Action::View, Colour::FAINT);
        scene.rod(Area { height: 4, width: 72, x: 204, y: 315 }, colour);
    }
}

/// Draw the sign of the accessory that a drink needs.
#[cfg(feature = "surface")]
fn accessory(area: Area, drink: Drink, scene: &mut Scene) {
    let (part, colour) = match drink.needs() {
        Some(Accessory::ColdMilk) => (const { Part::named(Family::Sign, "jug-small") }, Colour::ICE),
        Some(Accessory::HotMilk) => (const { Part::named(Family::Sign, "jug-small") }, Colour::AMBER),
        _ => (const { Part::named(Family::Sign, "spout-small") }, Colour::AMBER),
    };
    scene.stamp(area, part, colour);
}

/// Draw the star of a favourite.
fn star(area: Area, is_star: bool, scene: &mut Scene) {
    #[cfg(feature = "surface")]
    if is_star && scene.stamp(area, const { Part::named(Family::Sign, "star-small") }, Colour::AMBER) {
        return;
    }
    if is_star {
        scene.sign(area, Sign::Star, Colour::AMBER);
    }
}

/// Draw one drink large between its neighbours.
#[cfg(feature = "surface")]
fn single(look: &Look, now: Millis, count: u16, client: &Client, state: &State, scene: &mut Scene) {
    let way = i32::from(WAY);
    let middle = look.at.saturating_add(way.wrapping_shr(1)).checked_div(way).unwrap_or_default();
    let first = middle.clamp(0_i32, count.saturating_sub(1).into()).saturating_sub(2).max(0_i32);
    let shown = || (first..).zip(all(look, client).skip(first.saturating_cast())).take(5);
    // The one in the middle covers its neighbours.
    for is_near in [false, true] {
        for (number, drink) in shown() {
            let distance = number.saturating_mul(way).saturating_sub(look.at);
            if (distance.saturating_abs() < way.wrapping_shr(1)) == is_near {
                if distance == 0_i32 && scene.has_part(vessel::part(drink, Size::Large)) {
                    idle::draw(drink, now.since(look.rested).min(idle::LASTS), scene);
                } else {
                    vessel(drink, distance, scene);
                }
            }
        }
    }
    let Some((number, drink)) = shown().find(|&(number, _)| number == middle) else { return };
    let distance = number.saturating_mul(way).saturating_sub(look.at);
    let hero = Area { height: 246, width: 200, x: 140, y: 52 };
    for (area, way_to) in [(hero, 0_i32), (hero.left(110), -1_i32), (hero.right(110), 1_i32)] {
        let x = area.x.saturating_add_signed(way_to.saturating_mul(150).saturating_cast());
        let Some((_, own)) = shown().find(|&(place, _)| place == middle.saturating_add(way_to)) else { continue };
        scene.touch(Area { x, ..area }, Action::Go(Page::Recipe(own)), Colour::TEXT);
    }
    // The words belong to the drink that is nearly in the middle.
    if distance.saturating_abs() > 50_i32 {
        return;
    }
    let is_star = look.filter != Filter::Favourites && favourites(client).contains(drink);
    let name = Area::ALL.narrowed(60).lines(238, 272);
    let style = Style::new(Type::Name).at(Align::Middle);
    let length = scene.text(name, style, name_of(look.filter, drink, scene).as_str());
    let side = centred(name, [length.saturating_add(64), name.height]);
    star(side.left(26), is_star, scene);
    let below = Area::ALL.narrowed(40).lines(270, 292);
    if !drink.fits(state.accessory) {
        accessory(hero.right(28).lines(8, 32), drink, scene);
    }
    let small = Style::new(Type::Side).at(Align::Middle);
    if drink.fits(state.accessory) {
        let text = amounts(drink, client, scene);
        scene.text(below, small.with(Colour::FAINT), text.as_str());
    } else {
        scene.text(below, small.with(Colour::AMBER), words::insert(drink.needs()).tell(scene.language()));
    }
}

/// Draw a large drink at a `distance` from the middle: it gets smaller and
/// darker on its way to the side.
#[cfg(feature = "surface")]
fn vessel(drink: Drink, distance: i32, scene: &mut Scene) {
    let side = distance.unsigned_abs().min(u32::from(WAY).saturating_mul(2)).saturating_cast::<u16>();
    let near = side.min(WAY);
    let far = side.saturating_sub(WAY).saturating_mul(15).wrapping_div(17);
    let across = near.saturating_add(far);
    let x = if distance < 0_i32 { 240_u16.saturating_sub(across) } else { 240_u16.saturating_add(across) };
    // nonzero: constants.
    let foot = 236_u16.saturating_sub(near.wrapping_div(12));
    let share = u32::from(near).saturating_mul(100).checked_div(WAY.into()).unwrap_or_default();
    let dark = share.saturating_mul(56).wrapping_div(100);
    let paint = Paint::Own(255_u32.saturating_sub(dark.min(100)).saturating_cast());
    let edge = if distance < -240_i32 { far } else { 0 };
    // At rest the pictures are as they are stored.
    for (size, is_used) in [(Size::Large, near == 0), (Size::Small, near == WAY)] {
        if let Some(part) = vessel::part(drink, size).filter(|_| is_used) {
            let left = x.saturating_cast::<i16>().saturating_sub_unsigned(vessel::middle(size));
            let top = foot.saturating_cast::<i16>().saturating_sub_unsigned(vessel::foot(size));
            let place = [left.saturating_sub_unsigned(edge), top];
            scene.picture(Layer { alpha: u8::MAX, frame: 0, paint, part, place, window: None });
            return;
        }
    }
    let half = |size| u32::from(vessel::middle(size)).saturating_mul(16);
    let (large, small) = (half(Size::Large), half(Size::Small));
    let lost = large.saturating_sub(small).saturating_mul(near.into()).checked_div(WAY.into()).unwrap_or_default();
    let wanted = large.saturating_sub(lost);
    let stored = if wanted > half(Size::Middle) { Size::Large } else { Size::Middle };
    let full = u32::from(Scaled::FULL);
    let scale = wanted.saturating_mul(full).checked_div(half(stored)).unwrap_or(full);
    let foot_of = u32::from(vessel::foot(stored)).saturating_mul(16);
    let below = foot_of.saturating_mul(scale).checked_div(full).unwrap_or_default();
    // nonzero: a constant.
    let line = 3_776_u32.saturating_sub(u32::from(near).saturating_mul(4).wrapping_div(3));
    let left = i32::from(x).saturating_sub(edge.into()).saturating_mul(16).saturating_sub(wanted.saturating_cast());
    let top = line.saturating_cast::<i32>().saturating_sub(below.saturating_cast());
    if let (Some(part), Paint::Own(dim)) = (vessel::part(drink, stored), paint)
        && scene.has(part)
    {
        let place = [left, top].map(i32::saturating_cast);
        scene.add(Shape::Scaled(Scaled { alpha: u8::MAX, dim, part, place, size: scale.saturating_cast() }));
    }
}

/// Get the amounts of a drink in its medium size.
#[cfg(feature = "surface")]
fn amounts(drink: Drink, client: &Client, scene: &Scene) -> Line {
    let language = scene.language();
    let key = Key { drink, profile: choices(client).profile, size: Amount::Medium };
    let recipe = client.known(key).map_or_else(|| drink.given(Amount::Medium), |order| order.recipe);
    let cups = drink.cups(Amount::Medium);
    let times = if cups > 1 { Line::new().number(cups.into()).text(" × ") } else { Line::new() };
    let coffee = times.number(recipe.coffee.into()).text(" ml");
    let steps = u32::from(recipe.extra).saturating_mul(STEP.into());
    let (line, name) =
        if drink.has_coffee() { (coffee, Words(" Kaffee", " coffee").tell(language)) } else { (Line::new(), "") };
    let between = if drink.has_coffee() && drink.extra() != Extra::None { " · " } else { "" };
    let first = if drink.extra() == Extra::None { line } else { line.text(name).text(between) };
    match drink.extra() {
        Extra::Milk => milk::volume(drink, steps).map_or_else(
            || first.tenths(steps, language).text(Words(" s Milch", " s milk").tell(language)),
            |own| first.number(own).text(Words(" ml Milch", " ml milk").tell(language)),
        ),
        Extra::None => first,
        Extra::Water => first.number(steps).text(Words(" ml Wasser", " ml water").tell(language)),
    }
}

/// Draw one alarm after the other. Returns whether there is one.
pub fn alarm(now: Millis, state: &State, area: Area, scene: &mut Scene) -> bool {
    let mut all = words::alarms(state.alarms);
    let Some(turn) = now.get().wrapping_div(TURN).checked_rem(all.clone().count().saturating_cast()) else {
        return false;
    };
    let Some((_, words, _)) = all.nth(turn.saturating_cast()) else { return false };
    let text = words.tell(scene.language());
    let ink =
        scene.touch(Area { height: 32, y: area.y.saturating_sub(12), ..area }, Action::Go(Page::Alarms), Colour::AMBER);
    let style = Style::new(Type::Tile).with(ink);
    let width = scene.font(Type::Tile).width(text).saturating_add(32).min(area.width);
    // nonzero: a constant.
    let own = area.narrowed(area.width.saturating_sub(width).wrapping_div(2));
    scene.sign(own.left(24), Sign::Warning, ink);
    scene.text(own.without(32), style, text);
    true
}

/// Draw the number of parts and which one is shown into the line `foot`, with a
/// line for many parts.
pub fn dots(foot: Area, [count, chosen]: [u16; 2], ink: Colour, scene: &mut Scene) {
    if count < 2 {
        return;
    }
    let row = foot.lines(12, 17);
    if count > DOTS {
        let line = row.narrowed(108);
        scene.fill(line.lines(1, 4), Colour::GROOVE);
        let way = line.width.saturating_sub(24).saturating_mul(chosen.min(count)).checked_div(count.saturating_sub(1));
        scene.fill(line.without(way.unwrap_or_default()).left(24), ink);
        return;
    }
    let width = count.saturating_mul(18);
    // nonzero: a constant.
    let own = row.narrowed(row.width.saturating_sub(width).wrapping_div(2));
    for number in 0..count {
        let area = own.column(number, count, 6);
        let (part, colour) = if number == chosen { (area, ink) } else { (area.narrowed(4), Colour::PALE) };
        scene.fill(part, colour);
    }
}

/// Get the favourites of the profile.
pub fn favourites(client: &Client) -> Favourites {
    client.store().user(choices(client).profile).map_or_else(Favourites::default, |own| own.favourites)
}

/// Get the name of a `profile`.
pub fn name(client: &Client, profile: Profile, scene: &Scene) -> Line {
    let own = client.store().user(profile).unwrap_or_default().name;
    if own.as_str().is_empty() {
        let text = Words("Profil ", "Profile ").tell(scene.language());
        Line::new().text(text).number(u32::from(profile.get()).saturating_add(1))
    } else {
        Line::new().text(own.as_str())
    }
}

/// Get the room of the drinks.
pub fn reach(look: &Look, client: &Client) -> Reach {
    let count: u16 = all(look, client).count().saturating_cast();
    #[cfg(feature = "surface")]
    if look.is_single {
        return Reach { axis: Axis::Across, most: count.saturating_sub(1).saturating_mul(WAY), step: WAY };
    }
    let width = Area::ALL.width;
    let most = count.div_ceil(TILES).saturating_sub(1).saturating_mul(width);
    Reach { axis: Axis::Across, most, step: width }
}

/// Get the drink in the middle, whose recipe is shown.
#[cfg(feature = "surface")]
pub fn middle(look: &Look, client: &Client) -> Option<Drink> {
    let number = look.at.saturating_add(i32::from(WAY).wrapping_shr(1)).checked_div(WAY.into())?;
    all(look, client).nth(usize::try_from(number).ok()?)
}
