//! Films of the running programs: streams, and levels that follow the amounts
//! that the power board measures.

use crate::{
    draw::scene::{Scene, Shape},
    films::{
        brew::Unit,
        camera::{Camera, Place, Spot},
        hand::room,
        vessel,
    },
    screen::Look,
};
use ecam_messages::{
    drink::{Drink, Extra, Page},
    state::{Function, State, Step},
};
use ecam_model::time::Millis;
use ecam_pictures::{
    layer::{Body, Ellipse, Layer, Lens, Paint, Rings, Side, Steam, Stored, Surface, Veil, Window},
    part::{Family, Part, Size},
};

/// Get a part of a film.
macro_rules! part {
    ($name:literal) => {
        const { Part::named(Family::Film, $name) }
    };
}

/// Heat in 0.1 °C for which the boiler needs 5 s. A shorter heat-up has no
/// film.
const MISSING: u16 = 160;
/// Temperature in 0.1 °C of a boiler without any heat.
const ROOM: u32 = 200;
/// Time in ms until the front of a stream lands.
const LANDING: u32 = 360;

/// Time in ms in which the tail of a stream lands.
const TAIL: u32 = 420;

/// Water in ml of a rinse that fills the bowl.
const BASIN: u32 = 100;

/// Longest time in ms for which an amount goes on without news.
const AHEAD: u32 = 1_500;

/// Parts of an amount.
const FINE: u32 = 1_000;

/// Water of a rinse that fills the bowl, in parts.
const FILLED: u32 = FINE.strict_mul(BASIN);

/// Time in ms in which a level catches up with what has landed.
const SERVO: u32 = 700;

/// The same at the end of a stream.
const SETTLE: u32 = 160;

/// Parts of a speed.
const SWIFT: u32 = 64;

/// Full share of a level.
const FULL: u32 = 1_024;

/// Time in ms in which the steam comes.
const WARMING: u32 = 3_000;

/// Stored surface of the bowl up to which its wall looks as with little water.
const LITTLE: usize = 2;

/// Stored surface of the bowl from which on its wall looks as with much water.
const MUCH: usize = 4;

/// Bytes of a vessel in the table.
const ENTRY: usize = 430;

/// Bytes of it before the edges of its levels.
const HEAD: usize = 40;

/// Steps of its levels.
const STEPS: u32 = 64;

/// Place of its rim, of the places where streams land, and of the shares of its
/// surfaces.
const PLACES: [usize; 3] = [0, 8, 22];

/// Small cup.
const SMALL: Vessel = Vessel {
    above:    16,
    below:    0,
    empty:    part!("esp_empty"),
    feather:  6,
    has_rim:  true,
    number:   0,
    split:    FULL,
    surfaces: &[
        part!("esp_s0"),
        part!("esp_s1"),
        part!("esp_s2"),
        part!("esp_s3"),
        part!("esp_s4"),
        part!("esp_s5"),
        part!("esp_s6"),
        part!("esp_s7"),
    ],
};

/// Cup that gets its milk first.
const CUP: Vessel = Vessel {
    above:    16,
    below:    0,
    empty:    part!("cap_empty"),
    feather:  6,
    has_rim:  true,
    number:   1,
    split:    726,
    surfaces: &[
        part!("cam_s0"),
        part!("cam_s1"),
        part!("cam_s2"),
        part!("cam_s3"),
        part!("cam_s4"),
        part!("cam_s5"),
        part!("cam_s6"),
        part!("cam_s7"),
    ],
};

/// Tall glass.
const TALL: Vessel = Vessel {
    above:    34,
    below:    3,
    empty:    part!("tall_empty"),
    feather:  3,
    has_rim:  false,
    number:   2,
    split:    782,
    surfaces: &[
        part!("tall_s0"),
        part!("tall_s1"),
        part!("tall_s2"),
        part!("tall_s3"),
        part!("tall_s4"),
        part!("tall_s5"),
    ],
};

/// Large cup for black coffee.
const LARGE: Vessel = Vessel {
    above:    16,
    below:    0,
    empty:    part!("cof_empty"),
    feather:  6,
    has_rim:  true,
    number:   3,
    split:    FULL,
    surfaces: &[
        part!("cof_s0"),
        part!("cof_s1"),
        part!("cof_s2"),
        part!("cof_s3"),
        part!("cof_s4"),
        part!("cof_s5"),
        part!("cof_s6"),
        part!("cof_s7"),
    ],
};

/// Travel mug with black coffee.
const MUG: Vessel = Vessel {
    above:    16,
    below:    0,
    empty:    part!("togo_empty"),
    feather:  6,
    has_rim:  true,
    number:   4,
    split:    FULL,
    surfaces: &[
        part!("togo_c0"),
        part!("togo_c1"),
        part!("togo_c2"),
        part!("togo_c3"),
        part!("togo_c4"),
        part!("togo_c5"),
        part!("togo_c6"),
        part!("togo_c7"),
    ],
};

/// Glass of water.
const WATER: Vessel = Vessel {
    above:    24,
    below:    30,
    empty:    part!("water_empty"),
    feather:  14,
    has_rim:  false,
    number:   5,
    split:    FULL,
    surfaces: &[
        part!("water_s0"),
        part!("water_s1"),
        part!("water_s2"),
        part!("water_s3"),
        part!("water_s4"),
        part!("water_s5"),
        part!("water_s6"),
        part!("water_s7"),
        part!("water_s8"),
    ],
};

/// Cup that gets its coffee first.
const WIDE: Vessel = Vessel {
    above:    16,
    below:    0,
    empty:    part!("fw_empty"),
    feather:  6,
    has_rim:  true,
    number:   6,
    split:    379,
    surfaces: &[
        part!("fw_s0"),
        part!("fw_s1"),
        part!("fw_s2"),
        part!("fw_s3"),
        part!("fw_s4"),
        part!("fw_s5"),
        part!("fw_s6"),
        part!("fw_s7"),
    ],
};

/// Glass with ice.
const ICE: Vessel = Vessel {
    above:    10,
    below:    2,
    empty:    part!("cold_empty"),
    feather:  2,
    has_rim:  false,
    number:   7,
    split:    FULL,
    surfaces: &[
        part!("cold_s0"),
        part!("cold_s1"),
        part!("cold_s2"),
        part!("cold_s3"),
        part!("cold_s4"),
        part!("cold_s5"),
        part!("cold_s6"),
        part!("cold_s7"),
        part!("cold_s8"),
    ],
};

/// Bowl for a rinse.
const BOWL: Vessel = Vessel {
    above:    14,
    below:    3,
    empty:    part!("bowl_empty"),
    feather:  3,
    has_rim:  false,
    number:   8,
    split:    FULL,
    surfaces: &[
        part!("bowl_s0"),
        part!("bowl_s1"),
        part!("bowl_s2"),
        part!("bowl_s3"),
        part!("bowl_s4"),
        part!("bowl_s5"),
        part!("bowl_s6"),
        part!("bowl_s7"),
    ],
};

/// Travel mug with milk.
const MILK_MUG: Vessel = Vessel {
    split: 256,
    surfaces: &[
        part!("togo_m0"),
        part!("togo_m1"),
        part!("togo_m2"),
        part!("togo_m3"),
        part!("togo_m4"),
        part!("togo_m5"),
        part!("togo_m6"),
        part!("togo_m7"),
    ],
    ..MUG
};

/// Coffee into a small cup.
const CREMA: Stream = Stream {
    alphas:  [190, 127, 87],
    bubbles: part!("schaum_crema"),
    dark:    [74, 36, 15],
    dent:    [part!("delle_crema"), part!("saum_crema")],
    drop:    part!("tropfen_coffee"),
    lines:   &[(part!("strahl_coffee1"), 0), (part!("strahl_coffee11"), 1)],
    light:   [240, 200, 145],
    rings:   part!("1-espresso/ringe"),
};

/// Coffee as the first one into a wide cup.
const COFFEE: Stream = Stream { rings: part!("4-flat-white/ringe_kaffee"), ..CREMA };

/// Coffee into a cup with milk.
const COFFEE_LATER: Stream = Stream {
    alphas: [190, 127, 70],
    bubbles: part!("4b-cappuccino/schaum_kaffee"),
    dark: [120, 66, 30],
    dent: [part!("4b-cappuccino/delle_kaffee"), part!("4b-cappuccino/saum_kaffee")],
    light: [250, 226, 190],
    rings: part!("4b-cappuccino/ringe_kaffee"),
    ..CREMA
};

/// Coffee into the tall glass.
const COFFEE_TALL: Stream = Stream {
    bubbles: part!("2-latte-macchiato/schaum_kaffee"),
    dent: [part!("2-latte-macchiato/delle_kaffee"), part!("2-latte-macchiato/saum_kaffee")],
    rings: part!("2-latte-macchiato/ringe"),
    ..COFFEE_LATER
};

/// Milk into a cup.
const MILK: Stream = Stream {
    alphas:  [140, 66, 97],
    bubbles: part!("2-latte-macchiato/schaum_milch"),
    dark:    [168, 134, 100],
    dent:    [part!("2-latte-macchiato/delle_milch"), part!("2-latte-macchiato/saum_milch")],
    drop:    part!("tropfen_milk"),
    lines:   &[(part!("strahl_milk3"), 2)],
    light:   [255, 248, 232],
    rings:   part!("4b-cappuccino/ringe_milch"),
};

/// Milk into coffee.
const MILK_LATER: Stream = Stream {
    bubbles: part!("4-flat-white/schaum_milch"),
    dark: [150, 112, 78],
    dent: [part!("4-flat-white/delle_milch"), part!("4-flat-white/saum_milch")],
    rings: part!("4-flat-white/ringe_milch"),
    ..MILK
};

/// Milk into the tall glass.
const MILK_TALL: Stream = Stream { rings: part!("2-latte-macchiato/ringe"), ..MILK };

/// Coffee that is brewed cold.
const COLD: Stream = Stream {
    alphas:  [200, 90, 130],
    bubbles: part!("schaum_brew"),
    dark:    [60, 18, 8],
    dent:    [part!("delle_brew"), part!("saum_brew")],
    drop:    part!("tropfen_brew"),
    lines:   &[(part!("strahl_brew21"), 0)],
    light:   [250, 170, 120],
    rings:   part!("5-cold-brew/ringe"),
};

/// Hot water.
const HOT: Stream = Stream {
    alphas:  [240, 0, 140],
    bubbles: part!("schaum"),
    dark:    [0; 3],
    dent:    [None, None],
    drop:    part!("tropfen_water"),
    lines:   &[(part!("strahl_water5"), 2)],
    light:   [240, 248, 255],
    rings:   part!("3-heisswasser/ringe"),
};

/// Hot water into coffee.
const TEA: Stream = Stream { rings: part!("4-flat-white/ringe_kaffee"), ..HOT };

/// Water of a rinse.
const RINSE: Stream = Stream {
    lines: &[(part!("strahl_rinse6"), 0), (part!("strahl_rinse16"), 1)],
    rings: part!("8-spuelen/ringe"),
    ..HOT
};

/// One of the liquids of a drink.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Flow {
    /// Time of the last amount.
    at:    Millis,
    /// Last amount in 1/1000 of its unit.
    heard: u32,
    /// Last time at which the level has moved.
    last:  Millis,
    /// Speed in 1/64000 of the unit for each ms.
    rate:  u32,
    /// Amount that has landed, also in 1/1000.
    shown: u32,
    /// Begin of the stream.
    since: Option<Millis>,
    /// Last increase of the amount, also in 1/1000.
    step:  u32,
    /// End of the stream.
    until: Option<Millis>,
}

impl Flow {
    /// Nothing has flowed.
    const NONE: Self = Self {
        at:    Millis::START,
        heard: 0,
        last:  Millis::START,
        rate:  0,
        shown: 0,
        since: None,
        step:  0,
        until: None,
    };

    /// Get how strongly it hits the surface, 255 for a stream.
    fn impact(&self, now: Millis) -> u8 {
        let Some(since) = self.since else { return 0 };
        let rise = now.since(since).saturating_sub(LANDING).saturating_mul(255).wrapping_div(400);
        let fall = self
            .until
            .map_or(255, |until| 650_u32.saturating_sub(now.since(until)).saturating_mul(255).wrapping_div(500));
        rise.min(fall).min(255).saturating_cast()
    }

    /// Get the level after a `time` in ms in which it goes on by `usual`. It
    /// catches up with what has `landed` or waits for it, and never jumps.
    fn moved(&self, landed: u32, usual: u32, time: u32) -> u32 {
        let missing = landed.saturating_sub(self.shown);
        if self.until.is_some() {
            // nonzero: a constant.
            let part = missing.saturating_mul(time).wrapping_div(SETTLE).max(time.min(missing));
            return self.shown.saturating_add(part);
        }
        // nonzero: constants.
        let more = missing.saturating_mul(time).wrapping_div(SERVO);
        let over = self.shown.saturating_sub(landed).saturating_mul(time).wrapping_div(SERVO);
        self.shown.saturating_add(usual).saturating_add(more).saturating_sub(over).max(self.shown)
    }

    /// Take the `amount` that has left the outlet.
    fn update(&mut self, now: Millis, amount: u16, is_on: bool) {
        let whole = u32::from(amount).saturating_mul(FINE);
        if whole < self.heard {
            *self = Self::NONE;
        }
        if is_on && (self.since.is_none() || self.until.is_some()) {
            self.since = Some(now);
            self.until = None;
            self.rate = 0;
            self.at = now;
        } else if !is_on && self.since.is_some() {
            self.until = self.until.or(Some(now));
        } else {
            // Nothing has changed.
        }
        if whole != self.heard {
            self.step = whole.saturating_sub(self.heard);
            let time = now.since(self.at);
            let rate = self.step.saturating_mul(SWIFT).checked_div(time).unwrap_or_default();
            // Whole units come at uneven times.
            let mean = self.rate.saturating_mul(3).saturating_add(rate).wrapping_shr(2);
            self.rate = if self.rate == 0 { rate } else { mean };
            self.heard = whole;
            self.at = now;
        }
        let way = |time: u32| self.rate.saturating_mul(time).wrapping_div(SWIFT);
        // There is never more than the next news will tell.
        let ahead = if is_on { way(now.since(self.at).min(AHEAD)).min(self.step) } else { 0 };
        let late = self
            .until
            .map_or(LANDING, |until| LANDING.saturating_mul(TAIL.saturating_sub(now.since(until))).wrapping_div(TAIL));
        let landed = self.heard.saturating_add(ahead).saturating_sub(way(late));
        let time = now.since(self.last).min(SETTLE);
        self.last = now;
        self.shown = self.moved(landed, way(time), time);
    }
}

/// How long the boiler heats up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Heating {
    /// Some seconds, as the machine is warm.
    Brief,
    /// Long enough for a film of its own.
    Long,
    /// Not at all, or not known yet.
    None,
}

/// Share that follows what the machine tells without steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Glide {
    /// Last time at which it has moved.
    at:    Millis,
    /// Share of 1000 in parts, `None` before the first one.
    value: Option<i32>,
}

impl Glide {
    /// Time in ms in which most of a step is over.
    const LAG: u32 = 350;
    /// Without a share.
    const NONE: Self = Self { at: Millis::START, value: None };
    /// Parts of a share.
    const PARTS: u32 = 64;

    /// Follow a share of 1000.
    fn follow(&mut self, now: Millis, share: Option<u32>) {
        let time = now.since(self.at).min(Self::LAG);
        self.at = now;
        self.value = share.map(|own| {
            let aim = own.min(1_000).saturating_mul(Self::PARTS).saturating_cast::<i32>();
            let value = self.value.unwrap_or(aim);
            let step = aim.saturating_sub(value).saturating_mul(time.saturating_cast());
            value.saturating_add(step.checked_div(Self::LAG.saturating_cast()).unwrap_or_default())
        });
    }

    /// Get the share of `most`.
    fn of(self, most: u32) -> u32 {
        let own = self.value.unwrap_or_default().unsigned_abs();
        // nonzero: constants.
        own.saturating_mul(most).wrapping_div(Self::PARTS).wrapping_div(1_000)
    }
}

/// What has flowed of the running program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Film {
    /// Camera.
    camera:   Camera,
    /// Coffee in ml.
    coffee:   Flow,
    /// Present heat-up.
    heating:  Heating,
    /// Milk in 0.1 s.
    milk:     Flow,
    /// Progress of a program for the care.
    progress: Glide,
    /// Brew unit.
    unit:     Unit,
    /// Share of the heat that the boiler needs.
    warmth:   Glide,
    /// Water in ml, or the progress of a program for the care.
    water:    Flow,
}

impl Film {
    /// Nothing has flowed.
    pub const NONE: Self = Self {
        camera:   Camera::NONE,
        coffee:   Flow::NONE,
        heating:  Heating::None,
        milk:     Flow::NONE,
        progress: Glide::NONE,
        unit:     Unit::NONE,
        warmth:   Glide::NONE,
        water:    Flow::NONE,
    };

    /// Get coffee in ml, milk in 0.1 s and water in ml.
    pub fn flowed(&self) -> (u32, u32, u32) {
        // nonzero: a constant.
        let whole = |flow: &Flow| flow.shown.wrapping_div(FINE);
        (whole(&self.coffee), whole(&self.milk), whole(&self.water))
    }

    /// Whether a drink or a rinse only waits for the last few degrees.
    pub fn is_nearly_warm(&self) -> bool { self.heating == Heating::Brief }

    /// Get the share of 1000 of what flows now, or of the program, without the
    /// steps of whole units. `None` if the machine tells another one.
    pub fn share(&self, state: &State, [coffee, milk, water]: [u32; 3]) -> Option<u32> {
        // A unit has 1000 parts.
        let part = |flow: &Flow, most: u32| flow.shown.checked_div(most);
        match (state.function, state.step) {
            (Function::Drink, Step::Brew) => part(&self.coffee, coffee),
            (Function::Drink, Step::Milk) => part(&self.milk, milk),
            (Function::Drink, Step::Water) => part(&self.water, water),
            (_, Step::Heat) | (Function::Drink, _) => None,
            _ => self.progress.value.map(|_| self.progress.of(1_000)),
        }
    }

    /// Get the film of the present step, `None` for one without a camera.
    fn spot(&self, state: &State) -> Option<Spot> {
        let is_heating = self.heating == Heating::Long && (state.function != Function::Drink || is_empty(state));
        Some(match (state.function, state.step) {
            (Function::Cleaning, Step::Rinse) | (Function::Descaling, Step::Descale | Step::Wait) => return None,
            (Function::Drink, Step::Grind) => Spot::Mill,
            (Function::Drink, Step::Finish) if self.unit.is_leaving() => Spot::Unit,
            // The brew unit moves before anything heats.
            (Function::SwitchOn, Step::None) | (_, Step::Move) => Spot::Unit,
            // Later the vessel stays, as something is in it.
            (Function::Drink | Function::Rinse | Function::SwitchOff, Step::Heat) if is_heating => Spot::Coil,
            (Function::Drink, _) => Spot::Vessel,
            (Function::Rinse | Function::SwitchOff, Step::Heat) | (_, Step::Rinse) => Spot::Bowl,
            (Function::Rinse | Function::SwitchOn, Step::Finish) | (Function::SwitchOff, _) => Spot::Unit,
            (Function::SwitchOn, _) | (_, Step::Heat) => Spot::Coil,
            _ => return None,
        })
    }

    /// Follow the machine.
    pub fn update(&mut self, now: Millis, state: &State) {
        let measures = &state.measures;
        self.unit.update(now, state);
        let target = u32::from(measures.target).saturating_sub(ROOM);
        let warmth = u32::from(measures.boiler).saturating_sub(ROOM).saturating_mul(1_000).checked_div(target);
        let is_care = state.function != Function::Drink && state.progress > 0;
        self.progress.follow(now, is_care.then(|| u32::from(state.progress).saturating_mul(10)));
        self.heating = match self.heating {
            _ if !has_coil(state.function) || state.step != Step::Heat => Heating::None,
            Heating::None if measures.target == 0 => Heating::None,
            Heating::None if measures.target.saturating_sub(measures.boiler) > MISSING => Heating::Long,
            Heating::None => Heating::Brief,
            known @ (Heating::Brief | Heating::Long) => known,
        };
        if state.function == Function::Drink {
            self.coffee.update(now, measures.coffee, state.step == Step::Brew);
            self.milk.update(now, measures.milk, state.step == Step::Milk);
            self.water.update(now, measures.water, state.step == Step::Water);
        } else {
            let is_rinsing = state.step == Step::Rinse;
            // The bowl keeps the water of its rinse, but the first amount is
            // not that of the last pump job.
            let has_rinsed = is_short(state.function) && self.water.since.is_some();
            let amount = match (is_rinsing, has_rinsed) {
                (true, _) if is_short(state.function) => measures.pumped,
                (true, _) => state.progress.into(),
                // nonzero: a constant.
                (false, true) => self.water.heard.wrapping_div(FINE).saturating_cast(),
                (false, false) => 0,
            };
            let (coffee, milk) = (Flow::NONE, Flow::NONE);
            *self = Self { coffee, milk, ..*self };
            self.water.update(now, amount, is_rinsing);
        }
        // After a question or a film without a camera the next one begins anew.
        let is_idle = matches!(state.function, Function::Ready | Function::Standby);
        match self.spot(state).filter(|_| !is_idle && state.question.is_none()) {
            Some(spot) => self.camera.follow(now, spot),
            None => self.camera = Camera::NONE,
        }
        // The coil keeps its heat while the camera leaves it.
        let is_heating = state.step == Step::Heat;
        if is_heating || self.camera.goal() != Some(Spot::Coil) && self.camera.place(now).is_none() {
            self.warmth.follow(now, warmth.filter(|_| is_heating));
        }
    }
}

/// Vessel with its surfaces.
struct Vessel {
    /// Points above the back of a surface that belong to its picture.
    above:    u8,
    /// Points below its front.
    below:    u8,
    /// Vessel without a content.
    empty:    Option<Part>,
    /// Height in points in which a surface ends below.
    feather:  u8,
    /// Whether it is a cup, whose rim hides what is below it.
    has_rim:  bool,
    /// Place in the table of the vessels.
    number:   usize,
    /// Share at which the second liquid begins.
    split:    u32,
    /// Surfaces.
    surfaces: &'static [Option<Part>],
}

/// Vessel with its entry of the table.
#[derive(Clone, Copy)]
struct Shaped {
    /// Entry.
    table:  &'static [u8; ENTRY],
    /// Vessel.
    vessel: &'static Vessel,
}

impl Shaped {
    /// Get the edge of a level with a `share` of 1024.
    fn edge(&self, share: u32) -> Ellipse {
        let at = share.min(FULL).saturating_mul(STEPS);
        // nonzero: constants.
        let (step, rest) = (at.wrapping_div(FULL), at.wrapping_rem(FULL).saturating_cast::<i32>());
        let first = step.saturating_mul(6).saturating_cast::<usize>().saturating_add(HEAD);
        let [down, width, height] = [0, 2, 4].map(|offset| {
            let place = first.saturating_add(offset);
            let (one, next) = (self.number(place), self.number(place.saturating_add(6)));
            let way =
                if step == STEPS { 0_i32 } else { i32::from(next).saturating_sub(one.into()).saturating_mul(rest) };
            i32::from(one).saturating_add(way.wrapping_shr(FULL.trailing_zeros()))
        });
        let [rim, ..] = PLACES;
        Ellipse {
            axes:   [width.saturating_cast(), height.saturating_cast()],
            middle: [self.number(rim), down.saturating_cast()],
        }
    }

    /// Find the table.
    fn new(vessel: &'static Vessel, scene: &Scene) -> Option<Self> {
        let part = const { Part::named(Family::Table, "vessels") }?;
        let first = vessel.number.checked_mul(ENTRY)?;
        Some(Self { table: scene.album()?.find(part)?.bytes.get(first..)?.first_chunk()?, vessel })
    }

    /// Get the number at a place of the entry.
    fn number(&self, place: usize) -> i16 {
        let bytes = self.table.get(place..).and_then(<[u8]>::first_chunk);
        bytes.map_or(0, |&own| i16::from_le_bytes(own))
    }

    /// Get the rim of a cup.
    fn rim(&self) -> Option<Ellipse> {
        let [first, ..] = PLACES;
        let [x, y, width, height] = [0, 2, 4, 6].map(|offset| self.number(first.saturating_add(offset)));
        self.vessel.has_rim.then_some(Ellipse { axes: [width.unsigned_abs(), height.unsigned_abs()], middle: [x, y] })
    }

    /// Get the share of 1024 of a stored surface.
    fn share(&self, number: usize) -> u32 {
        let [.., first] = PLACES;
        self.number(number.saturating_mul(2).saturating_add(first)).unsigned_abs().into()
    }

    /// Get the place where a stream lands from the middle of the surface, in
    /// points.
    fn spot(&self, number: usize) -> [i32; 2] {
        let [_, first, _] = PLACES;
        let place = number.saturating_mul(4).saturating_add(first);
        [place, place.saturating_add(2)].map(|own| i32::from(self.number(own)).saturating_add(8).wrapping_shr(4))
    }

    /// Draw the surface at a `share` of 1024.
    fn surface(&self, share: u32, alpha: u8, veil: Option<Veil>, scene: &mut Scene) {
        let [.., first] = PLACES;
        let places = (first..HEAD).step_by(2).map(|place| u32::from(self.number(place).unsigned_abs()));
        let stored = || {
            let parts = self.vessel.surfaces.iter().copied().flatten();
            places.clone().zip(parts).map(|(own, part)| (own, Stored { edge: self.edge(own), part }))
        };
        let Some(above) = stored().find(|&(own, _)| own >= share).or_else(|| stored().last()) else { return };
        let below = stored().take_while(|&(own, _)| own < share).last().unwrap_or(above);
        let whole = above.0.saturating_sub(below.0);
        let part = share.saturating_sub(below.0).saturating_mul(255).checked_div(whole).unwrap_or(255);
        scene.add(Shape::Surface(Surface {
            above: self.vessel.above,
            alpha,
            below: self.vessel.below,
            edge: self.edge(share),
            feather: self.vessel.feather,
            is_quick: false,
            pictures: [below.1, above.1],
            rim: self.rim(),
            share: part.min(255).saturating_cast(),
            veil,
        }));
    }
}

/// Stream with what it does to the surface.
struct Stream {
    /// Alpha of the bubbles, the dent and the rings.
    alphas:  [u8; 3],
    /// Bubbles around the place of impact.
    bubbles: Option<Part>,
    /// Colour of the dent.
    dark:    [u8; 3],
    /// Dent and its light edge.
    dent:    [Option<Part>; 2],
    /// Drops at the end.
    drop:    Option<Part>,
    /// Colour of bubbles and edge.
    light:   [u8; 3],
    /// Streams, each with the number of its place in the table.
    lines:   &'static [(Option<Part>, usize)],
    /// Rings.
    rings:   Option<Part>,
}

/// Content of a glass that is seen through its wall.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Inside {
    /// Hidden by a cup.
    Hidden,
    /// Coffee with ice.
    Ice,
    /// Milk with its foam, and how much coffee is in it of 1000.
    Layers(u32),
    /// Water in a bowl.
    Rinse,
    /// Water.
    Water,
}

/// How a drink is shown.
struct Show {
    /// Stream that comes first.
    first:  &'static Stream,
    /// Content.
    inside: Inside,
    /// Stream that follows.
    second: Option<&'static Stream>,
    /// Vessel.
    vessel: &'static Vessel,
}

/// Get how a `drink` is shown. `None` for one that has no film, and for two
/// cups, as a film has one.
fn look_of(drink: Drink) -> Option<Show> {
    let plain = |vessel, first| Show { first, inside: Inside::Hidden, second: None, vessel };
    let both = |vessel, first, second| Show { second: Some(second), ..plain(vessel, first) };
    Some(match drink.number() {
        1 => plain(&SMALL, &CREMA),
        3..=5 => plain(&LARGE, &CREMA),
        6 => both(&LARGE, &CREMA, &TEA),
        8 | 13 => both(&CUP, &MILK, &COFFEE_LATER),
        9 => Show { inside: Inside::Layers(0), ..both(&TALL, &MILK_TALL, &COFFEE_TALL) },
        11 | 14 => both(&WIDE, &COFFEE, &MILK_LATER),
        17 | 18 => Show { inside: Inside::Water, ..plain(&WATER, &HOT) },
        28 | 29 => Show { inside: Inside::Ice, ..plain(&ICE, &COLD) },
        33 => both(&MUG, &CREMA, &TEA),
        34 | 36 | 37 => both(&MILK_MUG, &MILK, &COFFEE_LATER),
        35 | 38 => both(&MILK_MUG, &COFFEE, &MILK_LATER),
        39 => plain(&MILK_MUG, &MILK),
        _ => return None,
    })
}

/// Draw the film of the running program. Returns whether there is one.
pub fn draw(look: &Look, now: Millis, state: &State, scene: &mut Scene) -> bool {
    let film = &look.film;
    let Some(spot) = film.spot(state) else {
        return match (state.function, state.step) {
            (Function::Cleaning, Step::Rinse) => {
                let since = film.water.since.map_or(0, |begin| now.since(begin));
                room::clean(since, state.progress, scene)
            },
            // The solution is used up at half of the program.
            (Function::Descaling, _) => scale(film.progress.of(510).min(255).saturating_cast(), now, scene),
            _ => false,
        };
    };
    if let Some(place) = film.camera.place(now).filter(|_| scene.has_part(part!("z_machine"))) {
        travel(look, place, now, state, scene);
        return true;
    }
    // The camera waits a little before it follows a new step.
    show(film.camera.goal().unwrap_or(spot), look, [u8::MAX; 2], now, state, scene)
        || state.function == Function::Drink && show(Spot::Vessel, look, [u8::MAX; 2], now, state, scene)
}

/// Draw the films that the camera sees on its way, with the front of the
/// machine between them.
fn travel(look: &Look, place: Place, now: Millis, state: &State, scene: &mut Scene) {
    // Only what is before the front has to be clear between its parts. Without
    // the front the background of a film is that of the page.
    let (front, glow) = (place.front(), Some(scene.glow()));
    let own = glow.filter(|_| front.is_none());
    if let Some(lens) = front {
        // The DMA2D mixes it with its background.
        scene.lens(Lens { alpha: u8::MAX, glow, ..lens }, |group| {
            for part in [part!("z_machine"), part!("z_unit"), part!("z_flap")] {
                group.still(part, 0, Paint::Own(u8::MAX), lens.alpha);
            }
        });
    }
    // The last one is nearest.
    for spot in [look.film.camera.outer(), Spot::Coil, Spot::Unit, Spot::Mill] {
        if let Some(lens) = place.film(spot) {
            scene.lens(Lens { glow: own, ..lens }, |group| _ = show(spot, look, place.calm(), now, state, group));
        }
    }
}

/// Draw the film of a `spot` with its steam, streams and rings up to an
/// opacity. Returns whether it is there.
fn show(spot: Spot, look: &Look, [calm, misty]: [u8; 2], now: Millis, state: &State, scene: &mut Scene) -> bool {
    let film = &look.film;
    match spot {
        Spot::Bowl => {
            let share = if is_short(state.function) {
                // nonzero: constants.
                film.water.shown.min(FILLED).saturating_mul(FULL).wrapping_div(FILLED)
            } else {
                u32::from(state.progress.min(100)).saturating_mul(FULL).wrapping_div(100)
            };
            rinse(film, share, [calm, misty], now, scene)
        },
        Spot::Coil => heat(film.warmth.of(510), now, scene),
        Spot::Mill => mill(now, scene),
        Spot::Unit => film.unit.draw(now, scene),
        Spot::Vessel => state.drink.is_some_and(|drink| {
            let shares = shares(film, Look::recipe(state));
            let steam = now.since(look.begun).min(WARMING).saturating_mul(80).wrapping_div(WARMING);
            make(drink, film, shares, [steam.saturating_cast::<u8>().min(misty), calm], now, scene)
                || light_up(drink, shares, scene)
        }),
    }
}

/// Draw the bowl with a `share` of 1024 of the water of a rinse. Returns
/// whether it is there.
fn rinse(film: &Film, share: u32, [calm, misty]: [u8; 2], now: Millis, scene: &mut Scene) -> bool {
    let is_there = scene.has_part(BOWL.empty) && BOWL.surfaces.iter().all(|&part| scene.has_part(part));
    let Some(bowl) = Shaped::new(&BOWL, scene).filter(|_| is_there) else { return false };
    scene.still(BOWL.empty, 0, Paint::Own(u8::MAX), u8::MAX);
    fill(&bowl, share, Inside::Rinse, scene);
    pour(&bowl, &RINSE, &film.water, [share, calm.into()], now, scene);
    steam(&bowl, share, now, misty.min(70), scene);
    true
}

/// Whether a program has one rinse, whose bowl shows its water in ml.
const fn is_short(function: Function) -> bool {
    matches!(function, Function::Rinse | Function::SwitchOff | Function::SwitchOn)
}

/// Draw the vessel of a drink with what has flowed, and its steam, streams
/// and rings up to an opacity. Returns whether it has a film.
fn make(drink: Drink, film: &Film, shares: [u32; 3], [warm, calm]: [u8; 2], now: Millis, scene: &mut Scene) -> bool {
    let [coffee, milk, water] = shares;
    let Some(Show { first, inside, second, vessel }) = look_of(drink) else { return false };
    let is_there = scene.has_part(vessel.empty) && vessel.surfaces.iter().all(|&part| scene.has_part(part));
    let Some(own) = Shaped::new(vessel, scene).filter(|_| is_there) else { return false };
    let (flow, share) = match drink.extra() {
        Extra::Milk => (&film.milk, milk),
        Extra::None | Extra::Water => (&film.water, water),
    };
    let is_coffee_first = drink.has_coffee() && (drink.extra() != Extra::Milk || drink.is_coffee_first());
    let [one, next] =
        if is_coffee_first { [(&film.coffee, coffee), (flow, share)] } else { [(flow, share), (&film.coffee, coffee)] };
    let level = match second {
        Some(_) if drink.extra() == Extra::Water => water.saturating_mul(3).saturating_add(coffee).wrapping_shr(2),
        Some(_) => {
            let split = if is_coffee_first { vessel.split } else { vessel.split.max(FULL.wrapping_shr(1)) };
            let rest = FULL.saturating_sub(split).saturating_mul(next.1);
            one.1.saturating_mul(split).saturating_add(rest).wrapping_div(FULL)
        },
        None => one.1,
    };
    scene.still(vessel.empty, 0, Paint::Own(u8::MAX), u8::MAX);
    fill(&own, level, if let Inside::Layers(_) = inside { Inside::Layers(coffee) } else { inside }, scene);
    pour(&own, first, one.0, [level, calm.into()], now, scene);
    if let Some(stream) = second {
        pour(&own, stream, next.0, [level, calm.into()], now, scene);
    }
    if drink.page() != Page::Cold {
        steam(&own, level, now, warm, scene);
    }
    true
}

/// Get the shares of coffee, milk and water of 1000. Amounts that end a little
/// below the recipe fill the vessel.
fn shares(film: &Film, whole: [u32; 3]) -> [u32; 3] {
    let mut parts = [&film.coffee, &film.milk, &film.water].into_iter().zip(whole).map(|(flow, most)| {
        let share = flow.shown.checked_div(most).unwrap_or_default().min(FULL);
        if flow.until.is_some() && share >= 970 { FULL } else { share }
    });
    [(); 3].map(|()| parts.next().unwrap_or_default())
}

/// Draw the content of a vessel with a `level` of 1000.
fn fill(vessel: &Shaped, level: u32, inside: Inside, scene: &mut Scene) {
    if level == 0 {
        return;
    }
    let edge = vessel.edge(level);
    let alpha = level.saturating_mul(20).min(255).saturating_cast();
    let plain = Body { alpha, edge, end: None, feather: 1, part: Part::PROGRAM, veil: None };
    let mut veil = None;
    let mut body = |part: Option<Part>, own: Body| {
        if let Some(known) = part {
            scene.add(Shape::Body(Body { part: known, ..own }));
        }
    };
    match inside {
        Inside::Hidden => {},
        Inside::Ice => {
            let limit = level.saturating_mul(142).wrapping_div(FULL).saturating_add(46).saturating_cast();
            veil = part!("eis_hoehe").map(|part| Veil { limit, part, side: Side::Below });
            body(part!("cold_full"), Body { veil, ..plain });
        },
        Inside::Layers(coffee) => {
            body(part!("tall_foam"), plain);
            let below = vessel.edge(level.saturating_mul(3).wrapping_shr(2));
            let stages = [part!("tall_milk"), part!("tall_mix1"), part!("tall_mix2"), part!("tall_mix3")];
            let place = coffee.saturating_mul(3);
            // nonzero: constants.
            let (stage, rest) = (
                place.wrapping_div(FULL).min(2),
                place.saturating_sub(place.wrapping_div(FULL).min(2).saturating_mul(FULL)),
            );
            let at = |number: u32| stages.get(number.saturating_cast::<usize>()).copied().flatten();
            body(at(stage), Body { edge: below, feather: 4, ..plain });
            let mixed = stepped(rest.saturating_mul(255).wrapping_div(FULL).min(255).saturating_cast()).min(alpha);
            if mixed > 0 {
                body(at(stage.saturating_add(1)), Body { alpha: mixed, edge: below, feather: 4, ..plain });
            }
        },
        Inside::Rinse => {
            let [x, y] = edge.middle;
            let [width, height] = edge.axes;
            // The thick wall of the bowl shows the water beside its surface,
            // too, but only with more of it.
            let lower = Ellipse { axes: [width.saturating_mul(2), height], middle: [x, y.saturating_add(128)] };
            let [first, last] = [LITTLE, MUCH].map(|number| vessel.share(number));
            let part = level.saturating_sub(first).saturating_mul(255).checked_div(last.saturating_sub(first));
            let full = stepped(part.unwrap_or(255).min(alpha.into()).saturating_cast());
            if full < u8::MAX {
                body(part!("bowl_low"), Body { edge: lower, feather: 16, ..plain });
            }
            if full > 0 {
                body(part!("bowl_full"), Body { alpha: full, edge: lower, feather: 16, ..plain });
            }
        },
        Inside::Water => {
            let [x, y] = edge.middle;
            let lower = Ellipse { middle: [x, y.saturating_add(128)], ..edge };
            body(part!("water_full"), Body { edge: lower, feather: 16, ..plain });
        },
    }
    vessel.surface(level, alpha, veil, scene);
}

/// Get an opacity in steps of 4, of which nobody sees a single one. With each
/// one all of a content is drawn again.
const fn stepped(alpha: u8) -> u8 { if alpha == u8::MAX { alpha } else { alpha & 0xFC } }

/// Draw a stream, and what it does where it lands, up to an opacity.
fn pour(vessel: &Shaped, stream: &Stream, flow: &Flow, [level, most]: [u32; 2], now: Millis, scene: &mut Scene) {
    let edge = vessel.edge(level);
    let [middle, height] = edge.middle.map(|length| i32::from(length).wrapping_shr(4));
    let impact = flow.impact(now);
    let faded = |alpha: u8| u16::from(alpha).saturating_mul(impact.into()).wrapping_div(255).saturating_cast::<u8>();
    let tick =
        |rate: u64| now.get().saturating_mul(rate).wrapping_div(1_000).wrapping_rem(5_040).saturating_cast::<u16>();
    let [bubbles, dent, ring] = stream.alphas.map(|alpha| faded(alpha).min(most.saturating_cast()));
    if level > 0 && ring > 0 {
        let count = stream.rings.and_then(|part| scene.album()?.find(part)).map_or(1, |own| own.entry.count);
        if let Some(part) = stream.rings {
            let frame = tick(36).checked_rem(count).unwrap_or_default();
            scene.add(Shape::Rings(Rings { alpha: ring, edge, frame, part, rim: vessel.rim(), veil: None }));
        }
    }
    for (number, &(part, spot)) in (0_u16..).zip(stream.lines) {
        let [across, down] = vessel.spot(spot);
        let place = [middle.saturating_add(across), height.saturating_add(down)];
        // The front wall of a cup hides what is below its rim.
        let wall = vessel.rim().and_then(|rim| rim.front(place[0])).unwrap_or(i32::MAX);
        if level > 0 && impact > 0 && place[1] < wall {
            let [hollow, rim] = stream.dent;
            scene.sprite(hollow, 0, Paint::Ink(stream.dark), dent, place);
            scene.sprite(rim, 0, Paint::Ink(stream.light), dent, place);
            let frame = tick(60).saturating_add(number.saturating_mul(9));
            scene.sprite(stream.bubbles, frame, Paint::Ink(stream.light), bubbles, place);
        }
        let frame = tick(60).saturating_add(number.saturating_mul(7));
        line(part, [place[0], place[1], wall], flow, [frame, most.saturating_cast()], now, scene);
        drops(stream.drop, [place[0], place[1].min(wall)], flow, [number.into(), most], now, scene);
    }
}

/// Draw the last drops of the stream with a `number`, up to an opacity.
fn drops(part: Option<Part>, [x, y]: [i32; 2], flow: &Flow, [number, most]: [u32; 2], now: Millis, scene: &mut Scene) {
    let Some(until) = flow.until else { return };
    for begin in
        [550_u32.saturating_add(number.saturating_mul(160)), 1_000_u32.saturating_add(number.saturating_mul(270))]
    {
        let Some(time) = now.since(until).checked_sub(begin) else { continue };
        let way = fallen(time, 950);
        if way < y {
            scene.sprite(part, 1, Paint::Own(u8::MAX), most.saturating_cast(), [x, way]);
        }
    }
}

/// Get the way in points of something that has fallen for a `time` in ms.
fn fallen(time: u32, pull: u32) -> i32 {
    let own = time.min(1_000);
    own.saturating_mul(own).wrapping_div(1_000).saturating_mul(pull).wrapping_div(1_000).saturating_cast()
}

/// Draw a stream from the upper edge of the display to its place of impact. It
/// begins with a front that falls, and ends with a tail. Nothing is drawn below
/// the `wall` of a cup.
fn line(
    part: Option<Part>,
    [x, y, wall]: [i32; 3],
    flow: &Flow,
    [frame, alpha]: [u16; 2],
    now: Millis,
    scene: &mut Scene,
) {
    let (Some(own), Some(since)) = (part, flow.since) else { return };
    let Some(picture) = scene.album().and_then(|album| album.find(own)) else { return };
    let (width, height) = (picture.entry.width, i32::from(picture.entry.height));
    let front = fallen(now.since(since), 1_600).min(y.saturating_add(1)).min(wall);
    let tail = flow.until.map_or(0_i32, |until| fallen(now.since(until), 750));
    let top = y.saturating_add(2).saturating_sub(height);
    let first = tail.max(top).max(0_i32);
    if first >= front {
        return;
    }
    let size = [width, front.saturating_sub(first).saturating_cast()];
    let window = Window { from: [0, first.saturating_sub(top).saturating_cast()], size };
    scene.picture(Layer {
        alpha:  alpha.saturating_cast(),
        frame:  frame.checked_rem(picture.entry.count).unwrap_or_default(),
        paint:  Paint::Own(u8::MAX),
        part:   own,
        place:  [x.saturating_sub(i32::from(width).wrapping_shr(1)), first].map(i32::saturating_cast),
        window: Some(window),
    });
}

/// Draw steam above a level.
fn steam(vessel: &Shaped, level: u32, now: Millis, alpha: u8, scene: &mut Scene) {
    let own = if vessel.rim().is_some() { part!("dampf_cup") } else { part!("dampf_water") };
    let Some(part) = own.filter(|_| alpha > 0) else { return };
    let Some(picture) = scene.album().and_then(|album| album.find(part)) else { return };
    let edge = vessel.rim().unwrap_or_else(|| vessel.edge(level));
    let [x, y] = edge.middle.map(|length| length.wrapping_shr(4));
    // 10 pictures for a second, 255 steps between two.
    let time = now.get().checked_rem(u64::from(picture.entry.count).saturating_mul(100)).unwrap_or_default();
    let first = time.wrapping_div(100).saturating_cast::<u16>();
    let share = time.wrapping_rem(100).saturating_mul(255).wrapping_div(100).saturating_cast();
    let next = first.saturating_add(1).checked_rem(picture.entry.count).unwrap_or_default();
    let place = [
        x.saturating_sub_unsigned(picture.entry.width).saturating_sub(4),
        y.saturating_sub_unsigned(picture.entry.height.saturating_mul(2)),
    ];
    scene.add(Shape::Steam(Steam { alpha, frames: [first, next], part, place, share }));
}

/// Draw the grinder.
fn mill(now: Millis, scene: &mut Scene) -> bool {
    let part = part!("mahlwerk");
    let Some(count) = part.and_then(|own| scene.album()?.find(own)).map(|own| own.entry.count) else { return false };
    // 75 ms for each picture.
    let time = now.get().checked_rem(u64::from(count).saturating_mul(75)).unwrap_or_default();
    let first = time.wrapping_div(75).saturating_cast::<u16>();
    let share = time.wrapping_rem(75).saturating_mul(255).wrapping_div(75).saturating_cast();
    scene.still(part, first, Paint::Own(u8::MAX), u8::MAX);
    scene.still(part, first.saturating_add(1).checked_rem(count).unwrap_or_default(), Paint::Own(u8::MAX), share);
    true
}

/// Whether only a long heat-up of a program shows the coil.
const fn has_coil(function: Function) -> bool {
    matches!(function, Function::Drink | Function::Rinse | Function::SwitchOff)
}

/// Whether nothing of a drink has flowed yet.
fn is_empty(state: &State) -> bool {
    let measures = &state.measures;
    [measures.coffee, measures.milk, measures.water].iter().all(|&own| own == 0)
}

/// Draw the heating coil, which glows with a `share` of 510.
fn heat(share: u32, now: Millis, scene: &mut Scene) -> bool {
    let parts = [part!("coil_cold"), part!("coil_warm"), part!("coil_hot")];
    if !parts.iter().all(|&part| scene.has_part(part)) {
        return false;
    }
    // The glow swells and fades every 2.4 s.
    let swell = now.get().wrapping_rem(2_400).saturating_cast::<u32>().abs_diff(1_200).wrapping_div(25);
    let heat = share.saturating_mul(252_u32.saturating_sub(swell)).wrapping_div(252);
    let [cold, warm, hot] = parts;
    scene.still(cold, 0, Paint::Own(u8::MAX), u8::MAX);
    scene.still(warm, 0, Paint::Own(u8::MAX), heat.min(255).saturating_cast());
    scene.still(hot, 0, Paint::Own(u8::MAX), heat.saturating_sub(255).saturating_cast());
    true
}

/// Draw the limescale that has vanished up to a `limit` of 255.
fn scale(limit: u8, now: Millis, scene: &mut Scene) -> bool {
    if !scene.still(part!("coil_cold"), 0, Paint::Own(u8::MAX), u8::MAX) {
        return false;
    }
    if let Some((part, order)) = part!("coil_lime").zip(part!("loesung")) {
        let veil = Some(Veil { limit, part: order, side: Side::Above });
        // All of it is below this edge.
        let edge = Ellipse { axes: [7_680, 16], middle: [3_840, -64] };
        scene.add(Shape::Body(Body { alpha: u8::MAX, edge, end: None, feather: 1, part, veil }));
    }
    for number in 0..24_u32 {
        // Bubbles that rise, spread by the golden ratio.
        let phase = number.saturating_mul(618).wrapping_rem(1_000);
        let time = now.get().wrapping_div(5).saturating_add(phase.into()).wrapping_rem(1_000).saturating_cast::<u32>();
        let across = number.saturating_mul(382).wrapping_rem(176).saturating_cast::<i32>().saturating_sub(88);
        let size = [part!("perle0"), part!("perle1"), part!("perle2")];
        let bubble = size.get(number.wrapping_rem(3).saturating_cast::<usize>()).copied().flatten();
        let height = 282_i32.saturating_sub(time.saturating_mul(246).wrapping_div(1_000).saturating_cast());
        let alpha = time.min(1_000_u32.saturating_sub(time)).saturating_mul(2).min(200).saturating_cast();
        scene.sprite(bubble, 0, Paint::Ink([226, 238, 250]), alpha, [350_i32.saturating_add(across), height]);
    }
    true
}

/// Draw the picture of a drink without a film. It lights up from below with the
/// share that has flowed.
fn light_up(drink: Drink, [coffee, milk, water]: [u32; 3], scene: &mut Scene) -> bool {
    let Some(part) = vessel::part(drink, Size::Large) else { return false };
    let place = [258, 46];
    let dark = Layer { alpha: 255, frame: 0, paint: Paint::Own(70), part, place, window: None };
    if !scene.picture(dark) {
        return false;
    }
    let count = u32::from(drink.has_coffee()).saturating_add(u32::from(drink.extra() != Extra::None)).max(1);
    let extra = match drink.extra() {
        Extra::Milk => milk,
        Extra::None => 0,
        Extra::Water => water,
    };
    let share =
        (if drink.has_coffee() { coffee } else { 0 }).saturating_add(extra).checked_div(count).unwrap_or_default();
    let lines = share.saturating_mul(238).wrapping_div(FULL).min(238).saturating_cast::<u16>();
    if lines > 0 {
        let first = 238_u16.saturating_sub(lines);
        let window = Window { from: [0, first], size: [200, lines.saturating_add(22)] };
        let [x, y] = place;
        scene.picture(Layer {
            paint: Paint::Own(255),
            place: [x, y.saturating_add_unsigned(first)],
            window: Some(window),
            ..dark
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{Camera, FINE, Film, Flow, Heating, Spot};
    use ecam_messages::state::{Function, Measures, State, Step};
    use ecam_model::{time::Millis, view::Question};

    /// Let 40 ml flow in 10 s, which the power board tells once a second, and
    /// get what has landed every 100 ms.
    fn flow() -> impl Iterator<Item = (u32, Flow)> {
        let mut own = Flow::NONE;
        (0..130_u32).map(move |step| {
            let time = step.strict_mul(100);
            let told = time.strict_div(1_000).min(10).strict_mul(4);
            own.update(Millis::new(u64::from(time).strict_add(5_000)), told.saturating_cast(), time < 10_000);
            (time, own)
        })
    }

    #[test]
    fn the_level_follows_what_has_landed() {
        let mut last = 0;
        for (time, own) in flow() {
            assert!(own.shown >= last, "it never falls, at {time}");
            assert!(own.shown <= FINE.strict_mul(40), "never more than the recipe, at {time}: {}", own.shown);
            if (2_500..10_000).contains(&time) {
                // 4 ml flow in a second, and land 0.36 s later.
                let expected = time.strict_sub(360).strict_mul(4);
                assert!(own.shown.abs_diff(expected) < 1_500, "at {time}: {} and not {expected}", own.shown);
            }
            last = own.shown;
        }
        assert_eq!(last, FINE.strict_mul(40), "all of it in the end");
    }

    #[test]
    fn stream_and_impact_begin_and_end_together() {
        for (time, own) in flow() {
            let has_impact = own.impact(Millis::new(u64::from(time).strict_add(5_000))) > 0;
            assert_eq!(has_impact, (400..10_650).contains(&time), "at {time}");
        }
    }

    #[test]
    fn a_rinse_fills_the_bowl_with_its_own_water() {
        let mut film = Film::NONE;
        let state = |step, pumped| State {
            function: Function::SwitchOff,
            measures: Measures { pumped, ..Measures::default() },
            step,
            ..State::default()
        };
        // The last pump job was another one.
        film.update(Millis::new(1_000), &state(Step::Move, 76));
        assert_eq!((film.water.shown, film.water.since), (0, None), "nothing flows");
        for picture in 0..150_u16 {
            let (second, time) = (picture.strict_div(20), u64::from(picture).strict_mul(50));
            film.update(Millis::new(time.strict_add(2_000)), &state(Step::Rinse, second.strict_mul(3)));
            let (_, _, water) = film.flowed();
            assert!(water <= u32::from(second).strict_mul(3).strict_add(3), "{water} ml after {second} s");
        }
        let (_, _, water) = film.flowed();
        assert!(water >= 18, "the bowl has {water} ml");
    }

    #[test]
    fn each_step_has_its_film() {
        let long = Film { heating: Heating::Long, ..Film::NONE };
        let brief = Film { heating: Heating::Brief, ..Film::NONE };
        for (film, function, step, expected) in [
            (long, Function::Drink, Step::Heat, Some(Spot::Coil)),
            (brief, Function::Drink, Step::Heat, Some(Spot::Vessel)),
            (long, Function::Drink, Step::Grind, Some(Spot::Mill)),
            (long, Function::Drink, Step::Move, Some(Spot::Unit)),
            (long, Function::Drink, Step::Brew, Some(Spot::Vessel)),
            (long, Function::Drink, Step::Finish, Some(Spot::Vessel)),
            (brief, Function::Rinse, Step::Heat, Some(Spot::Bowl)),
            (long, Function::SwitchOff, Step::Rinse, Some(Spot::Bowl)),
            (long, Function::SwitchOn, Step::Finish, Some(Spot::Unit)),
            (long, Function::SwitchOn, Step::None, Some(Spot::Unit)),
            (long, Function::SwitchOn, Step::Heat, Some(Spot::Coil)),
            (long, Function::Cleaning, Step::Rinse, None),
            (long, Function::Descaling, Step::Descale, None),
            (long, Function::Restore, Step::Store, None),
        ] {
            let found = film.spot(&State { function, step, ..State::default() });
            assert_eq!(found, expected, "{function:?} at {step:?}");
        }
    }

    #[test]
    fn the_bowl_keeps_its_water_while_the_camera_leaves_it() {
        let mut film = Film::NONE;
        let state = |step, pumped| State {
            function: Function::SwitchOn,
            measures: Measures { pumped, ..Measures::default() },
            step,
            ..State::default()
        };
        for second in 0..8_u16 {
            let now = Millis::new(u64::from(second).strict_mul(1_000).strict_add(2_000));
            film.update(now, &state(Step::Rinse, second.strict_mul(9)));
        }
        let before = film.flowed();
        film.update(Millis::new(9_100), &state(Step::Finish, 0));
        assert!(film.flowed().2 >= before.2, "{:?} after {before:?}", film.flowed());
        film.update(Millis::new(9_200), &State { function: Function::Ready, ..State::default() });
        assert_eq!(film.flowed(), (0, 0, 0), "nothing when it is ready");
        assert_eq!(film.camera, Camera::NONE, "the next film begins without a movement");
    }

    /// Follow a state for a `time` in ms.
    fn follow(film: &mut Film, now: &mut Millis, state: &State, time: u32) {
        for _ in (0..time).step_by(10) {
            *now = now.after(10);
            film.update(*now, state);
        }
    }

    #[test]
    fn the_coil_keeps_its_heat_only_until_the_camera_has_left_it() {
        let (mut film, mut now) = (Film::NONE, Millis::new(5_000));
        let hot = Measures { boiler: 1_000, target: 1_050, ..Measures::default() };
        let on = |step, measures| State { function: Function::SwitchOn, measures, step, ..State::default() };
        follow(&mut film, &mut now, &on(Step::Heat, hot), 500);
        let heat = film.warmth.of(510);
        assert!(heat > 400, "it glows: {heat}");
        follow(&mut film, &mut now, &on(Step::Move, Measures::default()), 300);
        assert!(film.camera.place(now).is_some() && film.warmth.of(510) == heat, "still hot on the way");
        follow(&mut film, &mut now, &State { function: Function::Ready, ..State::default() }, 100);
        assert_eq!(film.warmth.of(510), 0, "the next program begins with a cold one");
        follow(&mut film, &mut now, &on(Step::None, Measures::default()), 120);
        follow(&mut film, &mut now, &on(Step::Move, Measures::default()), 200);
        assert_eq!((film.camera.goal(), film.camera.place(now)), (Some(Spot::Unit), None), "the brew unit at once");
    }

    #[test]
    fn nothing_moves_after_a_question_or_a_film_without_a_camera() {
        let (mut film, mut now) = (Film::NONE, Millis::new(5_000));
        let scale = |step, question| State { function: Function::Descaling, question, step, ..State::default() };
        follow(&mut film, &mut now, &scale(Step::Heat, None), 500);
        for (step, question) in [(Step::Descale, None), (Step::Heat, Some(Question::Refit))] {
            follow(&mut film, &mut now, &scale(step, question), 200);
            assert_eq!(film.camera, Camera::NONE, "{step:?} with {question:?}");
        }
        follow(&mut film, &mut now, &scale(Step::Rinse, None), 300);
        assert_eq!((film.camera.goal(), film.camera.place(now)), (Some(Spot::Bowl), None), "the bowl at once");
    }

    #[test]
    fn another_drink_begins_anew() {
        let Some((_, mut own)) = flow().last() else { return };
        own.update(Millis::new(30_000), 0, false);
        assert_eq!((own.shown, own.since), (0, None), "nothing has flowed");
    }

    #[test]
    fn a_level_rises_without_steps() {
        // A percent every 290 to 410 ms, told within 100 ms, drawn with 60
        // pictures a second.
        let mut own = Flow::NONE;
        let (mut before, mut most, mut least) = (0, 0, u32::MAX);
        for picture in 0..1_200_u32 {
            let time = picture.strict_mul(1_000).strict_div(60);
            let known = time.strict_div(100).strict_mul(100);
            let percent = (0_u16..).zip((0..60_u32).scan(0_u32, |at, number| {
                *at = at.strict_add(290).strict_add(number.strict_mul(53).strict_rem(120));
                Some(*at)
            }));
            let told: u16 = percent.take_while(|&(_, at)| at <= known).count().saturating_cast();
            own.update(Millis::new(u64::from(time).strict_add(5_000)), told, true);
            let way = own.shown.strict_sub(before);
            before = own.shown;
            if (2_500..18_000).contains(&time) {
                (most, least) = (most.max(way), least.min(way));
            }
        }
        // The mean is 47 for a picture.
        assert!(most < 95 && least > 15, "between {least} and {most} for each picture");
    }
}
