//! Lines of a list.

use crate::{
    action::{Action, Value, Way},
    draw::{
        face::Icon,
        font::Type,
        scene::{Align, Area, Colour, Scene, Style},
        symbol::Sign,
    },
    input::roll::{Axis, Reach},
    words::Words,
};

/// Height of a line.
pub const LINE: u16 = 52;
/// Part of the display with the lines.
pub const VIEW: Area = Area::ALL.narrowed(18).lines(52, 312);

/// Get the room of a list with `count` lines of this `height`.
pub fn reach(count: u16, height: u16) -> Reach {
    let whole = count.saturating_mul(height);
    let free = whole.saturating_sub(VIEW.height);
    if cfg!(feature = "surface") || free == 0 {
        return Reach { axis: Axis::Down, most: free, step: 0 };
    }
    // Without a movement the list goes on by whole parts.
    let step = VIEW.height.checked_div(height).unwrap_or(1).saturating_mul(height);
    Reach { axis: Axis::Down, most: whole.div_ceil(step.max(1)).saturating_sub(1).saturating_mul(step), step }
}

/// Get the area of the line `number` with this `height`, if the list can be
/// seen from `at` on there. What is drawn next moves with a line whose begin is
/// above the display, until [`finish`].
pub fn line(number: u16, height: u16, at: i32, scene: &mut Scene) -> Option<Area> {
    let top = i32::from(number).saturating_mul(height.into()).saturating_sub(at).saturating_add(VIEW.y.into());
    let end = i32::from(VIEW.y).saturating_add(VIEW.height.into());
    let least = i32::from(VIEW.y).saturating_sub(height.into());
    if top <= least || top >= end || !cfg!(feature = "surface") && top.saturating_add(height.into()) > end {
        return None;
    }
    scene.move_by([0, top.min(0_i32).saturating_cast()]);
    Some(Area { height, y: top.saturating_cast(), ..VIEW })
}

/// Draw the line between this area and the next one.
pub fn rule(area: Area, scene: &mut Scene) {
    scene.fill(area.lines(area.height.saturating_sub(1), area.height), Colour::GROOVE);
}

/// Draw a name with its value, which opens something, and with a symbol if it
/// has one.
pub fn item(area: Area, icon: Option<Icon>, name: Words, value: &str, action: Action, scene: &mut Scene) {
    let language = scene.language();
    let style = Style::new(Type::State);
    let colour = scene.touch(area, action, Colour::TEXT);
    let begin = if icon.is_some_and(|own| scene.icon(area.left(28), own, Colour::AMBER)) { 42 } else { 0 };
    scene.text(area.without(begin).left(260_u16.saturating_sub(begin)), style.with(colour), name.tell(language));
    scene.text(area.without(264).left(150), style.at(Align::Right).with(Colour::AMBER), value);
    scene.sign(area.right(24), Sign::Next, Colour::PALE);
    rule(area, scene);
}

/// Draw a line that can be chosen. It has its symbol until it is.
pub fn choice(area: Area, icon: Option<Icon>, name: &str, is_chosen: bool, action: Action, scene: &mut Scene) {
    let usual = if is_chosen { Colour::AMBER } else { Colour::TEXT };
    let colour = scene.touch(area, action, usual);
    if is_chosen {
        scene.sign(area.left(40), Sign::Check, Colour::AMBER);
    } else if let Some(own) = icon {
        scene.icon(area.left(40), own, Colour::PALE);
    } else {
        // Its place stays free.
    }
    scene.text(area.without(48), Style::new(Type::State).with(colour), name);
}

/// Draw a name and its value with a sign for less and one for more.
pub fn change(area: Area, name: Words, text: &str, value: Value, scene: &mut Scene) {
    let language = scene.language();
    scene.text(area.left(170), Style::new(Type::State), name.tell(language));
    let keys = area.right(260);
    for (own, sign, way) in [(keys.left(64), Sign::Minus, Way::Less), (keys.right(64), Sign::Plus, Way::More)] {
        let colour = scene.touch(own, Action::Change(value, way), Colour::TEXT);
        scene.sign(own, sign, colour);
    }
    scene.text(keys.narrowed(66), Style::new(Type::State).at(Align::Middle).with(Colour::AMBER), text);
    rule(area, scene);
}

/// Hide what has moved out of the view, and show which part of a longer list it
/// is.
pub fn finish(reach: Reach, at: i32, scene: &mut Scene) {
    scene.move_by([0; 2]);
    scene.within(Area::ALL);
    #[cfg(feature = "surface")]
    for (from, to) in [(0, VIEW.y), (VIEW.y.saturating_add(VIEW.height), Area::ALL.height)] {
        scene.cover(Area::ALL.lines(from, to));
    }
    if reach.most == 0 {
        return;
    }
    let whole = u32::from(VIEW.height.saturating_add(reach.most));
    let part = |length: u32| length.saturating_mul(VIEW.height.into()).checked_div(whole).unwrap_or_default();
    let top = part(at.clamp(0_i32, reach.most.into()).saturating_cast()).saturating_cast::<u16>();
    let bar = Area {
        height: part(VIEW.height.into()).saturating_cast(),
        width:  3,
        x:      472,
        y:      VIEW.y.saturating_add(top),
    };
    scene.fill(bar, Colour::PALE);
}
