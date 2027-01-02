//! Brew unit cut open: its chamber follows the measured position, presses the
//! coffee and throws it out.

use crate::draw::scene::Scene;
use ecam_messages::state::{Function, State, Step};
use ecam_model::time::Millis;
use ecam_pictures::{
    layer::{Layer, Paint},
    part::{Family, Part},
};

/// Get a part of the brew unit.
macro_rules! part {
    ($name:literal) => {
        const { Part::named(Family::Film, $name) }
    };
}

/// Parts of an encoder edge, of a millimetre and of a share.
const FINE: i32 = 1_000;

/// Time in ms in which the picture follows a new position.
const LAG: u32 = 60;

/// Position in edges in which the sieves touch each other.
const TOP: i32 = 485;

/// Way in 0.01 mm for an edge.
const WAY: i32 = 11;

/// Position in edges above which coffee is pressed.
const PRESSED: i32 = 345;

/// Distance in edges below the highest position in which the unit is on its way
/// home.
const LEFT: i32 = 20;

/// Positions in edges between which the floor of the chamber lifts the coffee
/// to the rim.
const LIFT: [i32; 2] = [160, 50];

/// Height of the rim above the floor in 0.01 mm.
const RIM: i32 = 4_000;

/// Height in 0.01 mm of loose coffee and of pressed one.
const HEIGHTS: [i32; 2] = [2_000, 950];

/// Way of the arm that pushes the coffee to the front, and that of the coffee,
/// in 0.01 mm.
const PUSHES: [i32; 2] = [5_200, 4_300];

/// Way of the coffee in 0.01 mm after which it is before the upper sieve.
const CLEAR: i32 = 2_500;

/// Height in 0.01 mm of the coffee in the container above its place on the
/// floor.
const DOWN: i32 = -2_900;

/// Times in ms from the rim on: the coffee is pushed, falls, and lies still.
/// The arm and the floor go back until the last one.
const THROW: [u32; 4] = [0, 290, 610, 820];

/// Pictures of the coffee that tips, and the one in which it lies still.
const TIPS: [i32; 2] = [5, 1];

/// Pictures for a turn of the spindle, and edges for 100 of them.
const TURN: [i32; 2] = [6, 735];

/// Points for 10 cm upwards, and to the left and down for 10 cm to the front.
const POINTS: [i32; 3] = [172, 67, 49];

/// Coffee in the chamber.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bed {
    /// None.
    Empty,
    /// It was ground.
    Ground,
    /// It is pressed, and this was the highest position in edges.
    Pressed(i32),
    /// It was at the rim at this time.
    Thrown(Millis),
}

/// Place of the moving parts in 0.01 mm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Pose {
    /// Way of the arm to the front.
    arm:    i32,
    /// Floor above its place in the chamber.
    floor:  i32,
    /// Height of the coffee in the chamber, 0 for none.
    height: i32,
    /// Coffee above the floor: its way to the front, its height above the floor
    /// of a unit at home, and its picture.
    puck:   Option<([i32; 2], i32)>,
}

impl Pose {
    /// Empty chamber.
    const EMPTY: Self = Self { arm: 0, floor: 0, height: 0, puck: None };
}

/// Brew unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unit {
    /// Time of the last position.
    at:    Millis,
    /// Coffee.
    bed:   Bed,
    /// Position in 1/1000 of an encoder edge above home, `None` before the
    /// first one.
    place: Option<i32>,
}

impl Unit {
    /// Nothing is known.
    pub const NONE: Self = Self { at: Millis::START, bed: Bed::Empty, place: None };

    /// Draw it. Returns whether it is there.
    pub fn draw(&self, now: Millis, scene: &mut Scene) -> bool {
        let front = [part!("b_bin"), part!("b_puck"), part!("b_head"), part!("b_front")];
        let parts = [part!("b_shell"), part!("b_spindle"), part!("b_arm"), part!("b_chamber"), part!("b_floor")];
        let all = [part!("b_bed"), part!("b_skirt")].into_iter().chain(front).chain(parts);
        if !all.into_iter().all(|own| scene.has_part(own)) {
            return false;
        }
        let Pose { arm, floor, height, puck } = self.pose(now);
        let up = self.edges().saturating_mul(WAY);
        let [loose, _] = HEIGHTS;
        // Coffee is darker after its water.
        let wet = if self.is_leaving() { 190 } else { u8::MAX };
        let [count, turn] = TURN;
        let turned = self.edges().saturating_mul(100).checked_div(turn).unwrap_or_default();
        let screw = turned.checked_rem(count).unwrap_or_default();
        add(part!("b_shell"), [0_i32, 0_i32], scene);
        frame(part!("b_spindle"), screw, [0_i32, 0_i32], u8::MAX, scene);
        if arm == 0_i32 {
            add(part!("b_arm"), [0_i32, 0_i32], scene);
        }
        add(part!("b_chamber"), [0_i32, up], scene);
        if arm > 0_i32 {
            add(part!("b_arm"), [arm, 0_i32], scene);
        }
        add(part!("b_floor"), [0_i32, up.saturating_add(floor)], scene);
        if height > 0_i32 {
            // Its lower part is behind the front of the chamber.
            let place = [0_i32, up.saturating_add(height).saturating_sub(loose)];
            // It is loose until it was pressed.
            let top = i32::from(self.bed != Bed::Ground);
            frame(part!("b_bed"), top, place, wet, scene);
        }
        add(part!("b_skirt"), [0_i32, up], scene);
        add(part!("b_bin"), [0_i32, 0_i32], scene);
        let (behind, before) = match puck {
            Some((place @ [way, _], tip)) if way > CLEAR => (None, Some((place, tip))),
            own => (own, None),
        };
        if let Some((place, tip)) = behind {
            frame(part!("b_puck"), tip, place, wet, scene);
        }
        add(part!("b_head"), [0_i32, 0_i32], scene);
        if let Some((place, tip)) = before {
            frame(part!("b_puck"), tip, place, wet, scene);
        }
        add(part!("b_front"), [0_i32, 0_i32], scene);
        true
    }

    /// Get the position in edges.
    fn edges(&self) -> i32 {
        // nonzero: a constant.
        self.place.unwrap_or_default().wrapping_div(FINE).min(TOP)
    }

    /// Whether it takes its coffee home, or has just thrown it out.
    pub fn is_leaving(&self) -> bool {
        match self.bed {
            Bed::Empty | Bed::Ground => false,
            Bed::Pressed(top) => self.edges().saturating_add(LEFT) < top,
            Bed::Thrown(_) => true,
        }
    }

    /// Get the place of the moving parts.
    fn pose(&self, now: Millis) -> Pose {
        let edges = self.edges();
        let gap = TOP.saturating_sub(edges).saturating_mul(WAY);
        let [loose, pressed] = HEIGHTS;
        let [low, high] = LIFT;
        match self.bed {
            Bed::Empty => Pose::EMPTY,
            Bed::Ground => Pose { height: loose.min(gap), ..Pose::EMPTY },
            Bed::Pressed(_) if edges >= low => Pose { height: pressed.min(gap), ..Pose::EMPTY },
            Bed::Pressed(_) => {
                let share = low.saturating_sub(edges).saturating_mul(FINE).checked_div(low.saturating_sub(high));
                let floor = way(0, RIM, soft(share.unwrap_or(FINE)));
                let up = edges.saturating_mul(WAY).saturating_add(floor);
                Pose { floor, puck: Some(([0, up], 0)), ..Pose::EMPTY }
            },
            Bed::Thrown(since) => {
                let time = now.since(since);
                let [begin, edge, end, rest] = THROW;
                let [arm, far] = PUSHES;
                let [tipped, still] = TIPS;
                let back = soft(part(time, edge, rest));
                let pushed = soft(part(time, begin, edge));
                let fallen = part(time, edge, end);
                // It falls faster and faster, and tips back where it lies.
                let fall = fallen.saturating_mul(fallen).wrapping_div(FINE);
                let tip = if fallen < 700 {
                    way(0, tipped, part(fallen.saturating_cast(), 0, 700))
                } else {
                    way(tipped, still, part(fallen.saturating_cast(), 700, 1_000))
                };
                let rim = edges.saturating_mul(WAY).saturating_add(RIM);
                Pose {
                    arm:    way(way(0, arm, pushed), 0, back),
                    floor:  way(RIM, 0, back),
                    height: 0,
                    puck:   Some(([way(0, far, pushed), way(rim, DOWN, fall)], tip)),
                }
            },
        }
    }

    /// Follow the machine.
    pub fn update(&mut self, now: Millis, state: &State) {
        let heard = i32::from(state.measures.position).saturating_mul(FINE);
        let time = now.since(self.at).min(FINE.saturating_cast());
        let place = self.place.unwrap_or(heard);
        let step = heard.saturating_sub(place).saturating_mul(time.saturating_cast());
        // Less than the rest of an edge is not worth a picture.
        let change = step.checked_div(time.saturating_add(LAG).saturating_cast()).unwrap_or_default();
        self.place = Some(place.saturating_add(change));
        self.at = now;
        let edges = self.edges();
        let [_, rim] = LIFT;
        self.bed = match (self.bed, state.step) {
            _ if matches!(state.function, Function::Ready | Function::Standby) => Bed::Empty,
            (Bed::Empty | Bed::Ground | Bed::Thrown(_), Step::Grind) => Bed::Ground,
            (Bed::Thrown(since), Step::Finish | Step::Move) => Bed::Thrown(since),
            (Bed::Ground, _) if edges > PRESSED => Bed::Pressed(edges),
            (Bed::Pressed(_), _) if edges < rim => Bed::Thrown(now),
            (Bed::Pressed(top), _) => Bed::Pressed(top.max(edges)),
            (Bed::Ground, _) => Bed::Ground,
            (Bed::Empty | Bed::Thrown(_), _) => Bed::Empty,
        };
    }
}

/// Add a part, moved to the front and up in 0.01 mm.
fn add(own: Option<Part>, way: [i32; 2], scene: &mut Scene) { frame(own, 0, way, u8::MAX, scene); }

/// Add a picture of a part, moved to the front and up in 0.01 mm.
fn frame(own: Option<Part>, number: i32, [front, up]: [i32; 2], dim: u8, scene: &mut Scene) {
    let Some(known) = own else { return };
    let Some(picture) = scene.album().and_then(|album| album.find(known)) else { return };
    let points = |length: i32, scale: i32| length.saturating_mul(scale).saturating_add(5_000).div_euclid(10_000);
    let [high, left, down] = POINTS;
    let right = points(front, 0_i32.saturating_sub(left));
    let below = points(front, down).saturating_sub(points(up, high));
    scene.picture(Layer {
        alpha:  u8::MAX,
        frame:  number.saturating_cast(),
        paint:  Paint::Own(dim),
        part:   known,
        place:  [
            i32::from(picture.entry.x).saturating_add(right).saturating_cast(),
            i32::from(picture.entry.y).saturating_add(below).saturating_cast(),
        ],
        window: None,
    });
}

/// Get the share of 1000 of the time between two others.
fn part(time: u32, begin: u32, end: u32) -> i32 {
    let whole = end.saturating_sub(begin);
    time.saturating_sub(begin).saturating_mul(1_000).checked_div(whole).unwrap_or(1_000).min(1_000).saturating_cast()
}

/// Let a share of 1000 begin and end softly.
fn soft(share: i32) -> i32 {
    let own = share.clamp(0_i32, FINE);
    // nonzero: a constant.
    own.saturating_mul(own).saturating_mul(3_000_i32.saturating_sub(own.saturating_mul(2))).wrapping_div(1_000_000)
}

/// Get a length between two others, by a share of 1000.
const fn way(from: i32, until: i32, share: i32) -> i32 {
    // nonzero: a constant.
    from.saturating_add(until.saturating_sub(from).saturating_mul(share).wrapping_div(FINE))
}

#[cfg(test)]
mod tests {
    use super::{Bed, Pose, RIM, THROW, Unit};
    use alloc::vec::Vec;
    use ecam_messages::state::{Function, Measures, State, Step};
    use ecam_model::time::Millis;

    /// Move a `unit` between two positions with 110 edges in a second, and get
    /// each of its poses until the program ends 0.45 s later.
    fn travel(unit: &mut Unit, now: &mut Millis, state: State, [from, to]: [u16; 2]) -> Vec<Pose> {
        let way = from.abs_diff(to);
        let whole = u32::from(way).strict_mul(1_000).strict_div(110).strict_add(450);
        let poses = (0..whole).step_by(20).map(|time| {
            let passed = time.strict_mul(110).strict_div(1_000).min(way.into()).saturating_cast::<u16>();
            let position = if from > to { from.strict_sub(passed) } else { from.strict_add(passed) };
            *now = now.after(20);
            unit.update(*now, &State { measures: Measures { position, ..state.measures }, ..state });
            unit.pose(*now)
        });
        poses.collect()
    }

    #[test]
    fn coffee_is_pressed_and_thrown_out() {
        let (mut unit, mut now) = (Unit::NONE, Millis::new(5_000));
        let state = |step| State { function: Function::Drink, step, ..State::default() };
        let loose = travel(&mut unit, &mut now, state(Step::Grind), [0, 0]);
        assert!(loose.iter().all(|pose| pose.height == 2_000_i32 && pose.puck.is_none()), "loose coffee");
        let pressed = travel(&mut unit, &mut now, state(Step::Move), [0, 444]);
        assert!(pressed.is_sorted_by(|one, next| one.height >= next.height), "it only gets thinner");
        assert!(pressed.last().is_some_and(|pose| (400_i32..500_i32).contains(&pose.height)), "as thick as the gap");
        travel(&mut unit, &mut now, state(Step::Brew), [444, 444]);
        assert!(!unit.is_leaving(), "the vessel is shown");
        let home = travel(&mut unit, &mut now, state(Step::Finish), [444, 0]);
        assert!(unit.is_leaving(), "the unit is shown");
        assert!(home.iter().any(|pose| pose.floor == RIM && pose.arm == 0_i32), "the floor lifts it");
        assert!(home.iter().any(|pose| pose.arm > 5_000_i32), "the arm pushes it");
        assert!(home.last().is_some_and(|pose| pose.arm == 0_i32 && pose.floor == 0_i32), "all is back");
        // No step between two pictures is larger than the fall allows.
        let places = || home.iter().filter_map(|pose| pose.puck.map(|(place, _)| place));
        for ([x, z], [next, below]) in places().zip(places().skip(1)) {
            assert!(x.abs_diff(next) < 450 && z.abs_diff(below) < 900, "{x}, {z} to {next}, {below}");
        }
        unit.update(now, &state(Step::Milk));
        assert_eq!(unit.bed, Bed::Empty, "the milk follows");
    }

    #[test]
    fn an_empty_unit_throws_nothing_out() {
        for function in [Function::SwitchOff, Function::SwitchOn, Function::Removal, Function::Emptying] {
            let (mut unit, mut now) = (Unit::NONE, Millis::new(5_000));
            let state = |step| State { function, step, ..State::default() };
            for (step, way) in [(Step::Move, [143, 0]), (Step::Move, [0, 475]), (Step::Finish, [475, 143])] {
                let poses = travel(&mut unit, &mut now, state(step), way);
                assert!(poses.iter().all(|&pose| pose == Pose::EMPTY), "{function:?} at {step:?}");
                assert!(unit.edges().abs_diff(way[1].into()) < 3, "it follows to {way:?}: {}", unit.edges());
            }
        }
    }

    #[test]
    fn a_new_start_begins_at_the_measured_place() {
        let mut unit = Unit::NONE;
        let measures = Measures { position: 300, ..Measures::default() };
        unit.update(Millis::new(9_000), &State { measures, ..State::default() });
        assert_eq!(unit.edges(), 300_i32, "no way from home");
        assert!(THROW.is_sorted(), "the times follow each other");
    }
}
