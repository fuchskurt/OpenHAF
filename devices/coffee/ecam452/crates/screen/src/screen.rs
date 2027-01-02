//! What the display shows, and what a touch of it does.

use crate::{
    action::{Action, Filter, Key, Letter, Owner, Page, Value, Way},
    client::{Client, Failure, NO_NEWS},
    draw::{
        line::Line,
        scene::{Frame, Scene},
    },
    input::{gesture::Edge, roll::Roll, touch::Event},
    light::Light,
    pages::{self, update::Target},
    tone::{Sound, Tone},
    topic::Topic,
};
#[cfg(feature = "surface")]
use crate::{
    advice::{Advice, Taste},
    films::film::Film,
    input::gesture::Motion,
};
#[cfg(feature = "surface")]
use core::num::NonZeroU16;
#[cfg(feature = "surface")]
use ecam_messages::setting::Cup;
use ecam_messages::{
    drink::{Drink, Extra},
    name::Name,
    recipe::{COFFEE, Key as Recipe, MILK, Order, Recipe as Contents, STEP, Shift, Size, Strength, WATER},
    request::{Act, Brew, Request, Stock},
    setting::{Beans, Choices, Language, Level, Place, Roast, Setting, Switches, User},
    state::{Function, State, Step},
};
use ecam_model::{
    observation::Accessory,
    time::Millis,
    view::{Alarm, Question},
};
#[cfg(feature = "surface")]
use ecam_pictures::album::Album;
use ecam_talk::news::News;

/// Time in ms without a touch after which the drinks come back.
const HOME: u32 = 60_000;
/// The same for a page that tells what to do at the machine.
const WORK: u32 = 600_000;
/// Time in ms after a touch in which the power board begins with a test
/// espresso.
#[cfg(feature = "surface")]
const BEGIN: u32 = 5_000;
/// Time in ms for which a failure is shown.
const NOTICE: u32 = 5_000;
/// Time in ms after which a change is repeated while it is touched.
const HOLD: u32 = 500;
/// Time in ms between two repeated changes.
const REPEAT: u32 = 120;
/// Time in ms in which a touch can still be meant for the page before.
const CALM: u32 = 700;
/// Most distance in points between two touches of the same place.
const NEAR: u16 = 40;
/// Points that a finger has to move before a slider follows it.
const SLACK: u16 = 10;
/// Points after which a finger that moves does not touch a key any more.
const SWIPE: u16 = 60;
/// Width of a slider in points.
const SLIDER: i32 = 444;
/// Steps of the coffee in ml.
const COFFEE_STEP: u8 = 5;
/// Time in ms after which a touch of a drink makes it a favourite.
const LONG: u32 = 700;
/// Time in ms in which a page comes.
#[cfg(feature = "surface")]
pub(crate) const COMING: u32 = 200;
/// Time in ms in which the rings of the information fill.
#[cfg(feature = "surface")]
pub(crate) const FILLING: u32 = 900;
/// Coffee in ml of a test espresso.
#[cfg(feature = "surface")]
const TEST: u8 = 40;
/// Most difference in ml of an espresso that is compared with the good one.
#[cfg(feature = "surface")]
const TOLERANCE: u16 = 3;
/// Time in 0.1 s that the milk may be shorter than ordered.
const SHORT: u16 = 10;

/// Finger on the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Finger {
    /// What it does when it leaves the display.
    action: Option<Action>,
    /// Time at which it came.
    begun:  Millis,
    /// Edge at which its gesture has begun.
    edge:   Option<Edge>,
    /// First place.
    first:  [u16; 2],
    /// Last place.
    last:   [u16; 2],
    /// Time of the next repeated change.
    repeat: Millis,
    /// Amount of the slider that it moves, with the number at its begin.
    slide:  Option<(Value, u8)>,
    /// Whether it does nothing, because it has only turned the light on or
    /// closed a notice, or was lost.
    wakes:  bool,
}

/// What the keyboard shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Caps {
    /// Large letters.
    Large,
    /// Digits and signs.
    Signs,
    /// Small letters.
    Small,
}

/// Touch that a second one can repeat by mistake.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Tap {
    /// What it did, `None` if it did nothing.
    action: Option<Action>,
    /// Time.
    at:     Millis,
    /// Place.
    place:  [u16; 2],
}

/// Test espresso.
#[cfg(feature = "surface")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tasting {
    /// It is done after this time of the flow, and the taste is asked for.
    Asked(NonZeroU16),
    /// Time and advice.
    Known(NonZeroU16, Advice),
    /// There is none.
    None,
    /// It is being made with the beans of this place.
    Running(Place),
}

/// Whether all of a drink is in the cup.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Served {
    /// Yes, and coffee or water was the last of it.
    Cup,
    /// Yes, and milk was the last of it.
    Milk,
    /// No.
    No,
}

impl Served {
    /// Whether it is ready.
    pub(crate) const fn is_ready(self) -> bool { !matches!(self, Self::No) }
}

/// What the pages need beside the state of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Look {
    /// Place of a page that moves, in points.
    pub at:        i32,
    /// Time at which the page, its question or its step began.
    pub begun:     Millis,
    /// What the keyboard shows.
    pub caps:      Caps,
    /// Last three espressos of the chosen beans.
    #[cfg(feature = "surface")]
    pub cups:      [Option<Cup>; 3],
    /// Time in 0.1 s in which the coffee of this drink has flowed.
    #[cfg(feature = "surface")]
    pub cups_time: Option<NonZeroU16>,
    /// Update that has ended, until the user closes it.
    pub ended:     Option<(Target, bool)>,
    /// Failure of a request with the time at which it goes.
    pub failure:   Option<(Failure, Millis)>,
    /// What has flowed.
    #[cfg(feature = "surface")]
    pub film:      Film,
    /// Which drinks are shown.
    pub filter:    Filter,
    /// Whether the user has changed the recipe.
    pub is_edited: bool,
    /// Whether one large drink is shown, and not six small ones.
    #[cfg(feature = "surface")]
    pub is_single: bool,
    /// Last time with a link.
    pub linked:    Millis,
    /// Name on the keyboard.
    pub name:      Line,
    /// Recipe of the page.
    pub order:     Option<Order>,
    /// Page.
    pub page:      Page,
    /// Last time at which the drinks have moved or were touched.
    #[cfg(feature = "surface")]
    pub rested:    Millis,
    /// Whether the drink is ready, and the machine only finishes.
    pub served:    Served,
    /// Size of the recipe.
    pub size:      Size,
    /// Coffee in ml and the strength that fits to it, which the user has
    /// chosen last.
    pub taste:     Option<(u8, Strength)>,
    /// Test espresso.
    #[cfg(feature = "surface")]
    pub tasting:   Tasting,
}

impl Look {
    /// Get what has flowed: coffee in ml, milk in 0.1 s and water in ml.
    #[cfg(feature = "surface")]
    pub(crate) fn flowed(&self, _state: &State) -> (u32, u32, u32) { self.film.flowed() }

    /// Get what has flowed: coffee in ml, milk in 0.1 s and water in ml.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::unused_self, reason = "the surface has measured it")]
    pub(crate) fn flowed(&self, state: &State) -> (u32, u32, u32) {
        let own = &state.measures;
        (own.coffee.into(), own.milk.into(), own.water.into())
    }

    /// Whether a drink or a rinse only waits for the last few degrees.
    #[cfg(feature = "surface")]
    pub(crate) fn is_nearly_warm(&self) -> bool { self.film.is_nearly_warm() }

    /// The plain pages tell each heat-up.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::unused_self, reason = "the surface knows it")]
    pub(crate) const fn is_nearly_warm(&self) -> bool { false }

    /// Get coffee in ml, milk in 0.1 s and water in ml of the drink that is
    /// made. A power board of an earlier version does not send them, and the
    /// usual ones count.
    pub(crate) fn recipe(state: &State) -> [u32; 3] {
        let ordered = state.measures.ordered.map(u32::from);
        let Some(drink) = state.drink.filter(|_| ordered == [0; 3]) else { return ordered };
        let recipe = drink.given(Size::Medium);
        let coffee = u32::from(recipe.coffee).saturating_mul(drink.cups(Size::Medium).into());
        let extra = u32::from(recipe.extra).saturating_mul(STEP.into());
        match drink.extra() {
            Extra::Milk => [coffee, extra, 0],
            Extra::None => [coffee, 0, 0],
            Extra::Water => [coffee, 0, extra],
        }
    }

    /// Get the share of 1000 for a bar without the steps of whole units.
    #[cfg(feature = "surface")]
    pub(crate) fn share(&self, state: &State) -> Option<u32> { self.film.share(state, Self::recipe(state)) }

    /// The plain pages have whole units.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::unused_self, reason = "the surface has measured it")]
    pub(crate) const fn share(&self, _state: &State) -> Option<u32> { None }
}

/// What the machine did at the last look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Past {
    /// Accessory.
    accessory: Accessory,
    /// Alarm that the user has to remove at once.
    alarm:     Option<Alarm>,
    /// Tank, grounds container.
    fittings:  [bool; 2],
    /// Function.
    function:  Function,
    /// Whether all milk has flowed.
    has_milk:  bool,
    /// Whether another part of the drink follows.
    has_rest:  bool,
    /// Question.
    question:  Option<Question>,
    /// Step.
    step:      Step,
}

impl Past {
    /// Get it from a `state`.
    fn of(state: &State) -> Self {
        let urgent = [Alarm::BoilerSensor, Alarm::Service, Alarm::BrewUnit, Alarm::WaterCircuit];
        let measures = &state.measures;
        let flowed = [measures.coffee, measures.milk, measures.water];
        let [_, most, _] = measures.ordered;
        Self {
            alarm:     urgent.into_iter().find(|&own| state.alarms.contains(own)),
            accessory: state.accessory,
            fittings:  [state.switches.has_container, state.switches.has_tank],
            function:  state.function,
            has_milk:  most > 0 && measures.milk.saturating_add(SHORT) >= most,
            has_rest:  measures.ordered.into_iter().zip(flowed).any(|(whole, own)| whole > 0 && own == 0),
            question:  state.question,
            step:      state.step,
        }
    }
}

/// What the display shows.
#[derive(Debug)]
pub struct Screen {
    /// Parts of the flash.
    #[cfg(feature = "surface")]
    album:    Option<&'static Album<'static>>,
    /// Page before the present one.
    before:   Page,
    /// Begin of the flow of the coffee.
    #[cfg(feature = "surface")]
    brewed:   Option<Millis>,
    /// Place of the drinks that is shown.
    deck:     i32,
    /// Finger, `None` without one.
    finger:   Option<Finger>,
    /// End of the time in which a page that came by itself is new.
    fresh:    Millis,
    /// Whether the first drinks after the start or a standby were chosen.
    is_begun: bool,
    /// Last known language, also without a link.
    language: Language,
    /// Last touch.
    last:     Option<Tap>,
    /// Light.
    light:    Light,
    /// What the pages need.
    look:     Look,
    /// Movement of a page that comes or springs back.
    #[cfg(feature = "surface")]
    motion:   Motion,
    /// Last news of the updates.
    news:     News,
    /// What the machine did at the last look.
    past:     Option<Past>,
    /// Movement of the page.
    roll:     Roll,
    /// Tone to make.
    tone:     Option<Tone>,
    /// Last touch.
    touched:  Millis,
    /// Tone that the user wants to hear.
    #[cfg(feature = "surface")]
    tried:    Option<Tone>,
}

impl Screen {
    /// Take the advice, and go on with the next test or keep the good cup.
    #[cfg(feature = "surface")]
    fn adopt(&mut self, now: Millis, client: &mut Client) {
        let (Page::Test(place), Tasting::Known(time, advice)) = (self.look.page, self.look.tasting) else { return };
        let Some(beans) = client.store().beans(place) else { return };
        self.look.tasting = Tasting::None;
        let thickness = client.state().map_or(0, |state| state.measures.thickness);
        let next = if advice == Advice::Keep {
            self.go(now, Page::Blend(place));
            Some(Beans { cup: Some(Cup { thickness, time }), ..beans })
        } else {
            advice.changed(&beans, client.store().temperature().unwrap_or_default())
        };
        if let Some(own) = next {
            client.ask(Request::Set(Setting::Beans(place, own)));
        }
    }

    /// Do what was touched.
    fn apply(&mut self, now: Millis, action: Action, client: &mut Client) {
        match action {
            Action::Act(act) => client.ask(Request::Act(act)),
            #[cfg(feature = "surface")]
            Action::Adopt => self.adopt(now, client),
            Action::Back => self.leave(now, client),
            Action::Change(value, way) => self.change(value, way, client),
            Action::Choose(beans) => self.choose_beans(beans, client),
            Action::Close => self.look.ended = None,
            Action::Delete(place) => {
                client.ask(Request::Set(Setting::Beans(place, Beans::default())));
                self.go(now, Page::Beans);
            },
            Action::Favour => {
                if let Page::Recipe(drink) = self.look.page {
                    favour(drink, client);
                }
            },
            Action::Filled => client.ask(Request::Beans(Stock::Enough)),
            Action::Go(page) => {
                self.go(now, page);
                self.prepare(client);
            },
            // The changes stay until the power board has them.
            Action::Keep => {
                if let Some(order) = self.look.order {
                    client.ask(Request::Keep(Brew::Own(order)));
                }
            },
            Action::Name => self.keep_name(now, client),
            Action::Pick(topic, number) => Self::pick(topic, number, client),
            #[cfg(feature = "surface")]
            Action::Play(tone) => self.tried = Some(tone),
            #[cfg(feature = "surface")]
            Action::Press(spot) => {
                client.push(now, spot);
                let is_home = self.look.page == Page::Home || self.before == Page::Home;
                self.go(now, if is_home { Page::Home } else { Page::Drinks });
            },
            Action::Renew => client.renew(),
            Action::Revert(key) => {
                client.ask(Request::Keep(Brew::Usual(key)));
                self.go(now, Page::Changes);
            },
            Action::Run(function) => {
                client.ask(Request::Run(function));
                self.go(now, Page::Drinks);
            },
            Action::Size(size) => {
                self.look.size = size;
                self.look.order = None;
                self.look.taste = None;
                self.look.is_edited = false;
            },
            Action::Start => {
                let own = self.look.order.filter(|_| self.look.is_edited).map(Brew::Own);
                if let Some(brew) = own.or_else(|| self.key(client).map(Brew::Usual)) {
                    client.ask(Request::Brew(brew));
                }
            },
            #[cfg(feature = "surface")]
            Action::Taste(taste) => self.judge(taste, client),
            #[cfg(feature = "surface")]
            Action::Test(place) => self.test(place, client),
            Action::Type(letter) => self.write(letter),
            Action::Unfit => {
                if let Some(own) = client.store().switches() {
                    client.ask(Request::Set(Setting::Switches(Switches { has_filter: false, ..own })));
                }
                self.go(now, Page::Care);
            },
            Action::Tea(tea) => {
                if let Some(ref mut order) = self.look.order {
                    self.look.is_edited |= order.recipe.tea != tea;
                    order.recipe.tea = tea;
                }
                self.leave(now, client);
            },
            Action::User(profile) => Self::choose(client, |choices| Choices { profile, ..choices }),
            #[cfg(feature = "surface")]
            Action::View => self.change_view(now),
        }
    }

    /// Begin with all drinks.
    fn begin(&mut self, now: Millis) {
        self.look.filter = Filter::All;
        self.deck = 0_i32;
        if self.look.page == Page::Drinks {
            self.turn_to(now, 0);
        }
        self.is_begun = true;
    }

    /// Get the brightness of the display in percent, 0 for a dark one.
    #[inline]
    #[must_use = "the brightness is only read"]
    pub fn brightness(&self, now: Millis, client: &Client) -> u8 { self.light.brightness(now, client) }

    /// Change a value by one step.
    fn change(&mut self, value: Value, way: Way, client: &mut Client) {
        let store = client.store();
        let changed = match value {
            Value::BeanHeat(place) => store.beans(place).map(|own| {
                let heat = own.temperature.map_or(0, |temperature| temperature.get().saturating_add(1));
                let next = stepped(heat, way).checked_sub(1).map(|number| Level::new(number).or(own.temperature));
                (place, Beans { temperature: next.flatten(), ..own })
            }),
            Value::BeanRoast(place) => store.beans(place).map(|own| {
                let all = [Roast::Unknown, Roast::Light, Roast::Medium, Roast::Dark];
                let roast = neighbour(&all, own.roast, way);
                // A roast sets the temperature to begin with.
                let temperature = match roast {
                    Roast::Dark => Level::new(0),
                    Roast::Light => Level::new(2),
                    Roast::Medium => Level::new(1),
                    Roast::Unknown => own.temperature,
                };
                (place, Beans { roast, temperature, ..own })
            }),
            Value::BeanShift(place) => store.beans(place).map(|own| {
                let shift = neighbour(&[Shift::Weaker, Shift::None, Shift::Stronger], own.shift, way);
                (place, Beans { shift, ..own })
            }),
            Value::Coffee | Value::Extra | Value::Strength => {
                self.edit(value, way);
                return;
            },
            Value::Dial(place) => store.beans(place).map(|own| (place, Beans { dial: level(own.dial, way), ..own })),
        };
        if let Some((place, own)) = changed {
            client.ask(Request::Set(Setting::Beans(place, own)));
        }
    }

    /// Show one large drink instead of six small ones, or the other way round.
    #[cfg(feature = "surface")]
    const fn change_view(&mut self, now: Millis) {
        self.look.is_single = !self.look.is_single;
        self.look.begun = now;
        self.turn_to(now, 0);
    }

    /// Change what is chosen for all drinks, if the power board has sent it.
    fn choose<F>(client: &mut Client, change: F)
    where
        F: FnOnce(Choices) -> Choices,
    {
        if let Some(own) = client.store().choices() {
            client.ask(Request::Set(Setting::Choices(change(own))));
        }
    }

    /// Choose beans, whose last cups are not known.
    #[cfg_attr(
        not(feature = "surface"),
        expect(clippy::needless_pass_by_ref_mut, clippy::unused_self, reason = "only the surface keeps cups")
    )]
    fn choose_beans(&mut self, beans: Option<Place>, client: &mut Client) {
        #[cfg(feature = "surface")]
        if choices(client).beans != beans {
            self.look.cups = [None; 3];
        }
        Self::choose(client, |choices| Choices { beans, ..choices });
    }

    /// Draw the page.
    #[inline]
    pub fn draw(&self, now: Millis, client: &Client, scene: &mut Scene) {
        #[cfg(feature = "surface")]
        let share = {
            let time = now.since(self.look.begun).min(COMING);
            let is_chosen = pages::is_shown(&self.look, client);
            // It comes to rest softly.
            let rest = COMING.saturating_sub(time).saturating_mul(255).wrapping_div(COMING);
            let left = if is_chosen { rest.saturating_mul(rest).wrapping_div(255) } else { 0 };
            255_u32.saturating_sub(left).saturating_cast::<u8>()
        };
        #[cfg(feature = "surface")]
        let (way, opacity) = self.way(now, share);
        scene.begin(Frame {
            #[cfg(feature = "surface")]
            album: self.album,
            #[cfg(feature = "surface")]
            glow: pages::glow(&self.look, client),
            language: self.language,
            pressed: self.finger.and_then(|finger| finger.action),
            #[cfg(feature = "surface")]
            share: opacity,
            #[cfg(feature = "surface")]
            way,
        });
        pages::draw(&self.look, now, client, scene);
    }

    /// Change a value of the recipe on the page by one step.
    fn edit(&mut self, value: Value, way: Way) {
        let Some(ref mut order) = self.look.order else { return };
        let drink = order.key.drink;
        let recipe = &mut order.recipe;
        match value {
            Value::Coffee => {
                // nonzero: a constant.
                let whole = recipe.coffee.wrapping_div(COFFEE_STEP).saturating_mul(COFFEE_STEP);
                let next = match way {
                    Way::Less if whole < recipe.coffee => whole,
                    Way::Less => whole.saturating_sub(COFFEE_STEP),
                    Way::More => whole.saturating_add(COFFEE_STEP),
                };
                let amount = next.clamp(*COFFEE.start(), *COFFEE.end());
                pour(recipe, &mut self.look.taste, amount);
            },
            Value::Extra => {
                let room = if drink.extra() == Extra::Milk { MILK } else { WATER };
                recipe.extra = stepped(recipe.extra, way).clamp(*room.start(), *room.end());
            },
            Value::Strength => {
                let mut fitting = [recipe.strength; Strength::ALL.len()];
                let known = Strength::ALL.into_iter().filter(|&strength| drink.takes(strength));
                let count = fitting.iter_mut().zip(known).map(|(into, from)| *into = from).count();
                recipe.strength = neighbour(fitting.get(..count).unwrap_or_default(), recipe.strength, way);
                self.look.taste = None;
            },
            Value::BeanHeat(_) | Value::BeanRoast(_) | Value::BeanShift(_) | Value::Dial(_) => return,
        }
        self.look.is_edited = true;
    }

    /// Keep what a drink has told when it has ended.
    #[cfg(feature = "surface")]
    fn finish(&mut self, state: &State) {
        let time = self.look.cups_time.take();
        let coffee = state.measures.coffee;
        let is_whole = coffee.abs_diff(TEST.into()) <= TOLERANCE;
        let thickness = state.measures.thickness;
        if let Some(own) = time.filter(|_| is_whole) {
            let [_, second, third] = self.look.cups;
            self.look.cups = [second, third, Some(Cup { thickness, time: own })];
        }
        if let Tasting::Running(_) = self.look.tasting {
            self.look.tasting = time.filter(|_| is_whole).map_or(Tasting::None, Tasting::Asked);
        }
    }

    /// Keep what a drink has told when it has ended.
    #[cfg(not(feature = "surface"))]
    #[expect(clippy::unused_self, reason = "only the surface tests beans")]
    const fn finish(&self, _state: &State) {}

    /// Follow what the machine does.
    fn follow(&mut self, now: Millis, state: &State) {
        let own = Past::of(state);
        let has_milk = self.past.is_some_and(|was| was.step == Step::Milk) && own.has_milk;
        self.look.served = if own.function == Function::Drink && !own.has_rest {
            match own.step {
                Step::More => Served::Cup,
                Step::Finish | Step::Move if has_milk => Served::Milk,
                Step::Finish | Step::Move => self.look.served,
                Step::Brew
                | Step::Descale
                | Step::Empty
                | Step::Grind
                | Step::Heat
                | Step::Infuse
                | Step::Milk
                | Step::None
                | Step::Rinse
                | Step::Store
                | Step::Wait
                | Step::Water => Served::No,
            }
        } else {
            Served::No
        };
        let Some(was) = self.past.replace(own) else {
            self.look.begun = now;
            return;
        };
        let has_changed = (was.function, was.question) != (own.function, own.question);
        if has_changed || (was.step == Step::More) != (own.step == Step::More) {
            self.fresh = now.after(CALM);
            self.look.begun = now;
        }
        if own.function == Function::Standby {
            self.is_begun = false;
            if was.function != Function::Standby {
                self.rewind(now);
            }
        }
        if let Some(tone) = tone(was, own) {
            self.tone = Some(tone);
        }
        if was.function == Function::Drink && own.function != Function::Drink {
            self.finish(state);
        }
        // After a program the drinks come back.
        if own.function == Function::Drink {
            self.go_drinks(now);
        }
    }

    /// Forget a test espresso.
    #[cfg(feature = "surface")]
    const fn forget(&mut self) { self.look.tasting = Tasting::None; }

    /// Show a page from its begin on, and the drinks where they were left.
    fn go(&mut self, now: Millis, page: Page) {
        if self.look.page == page {
            return;
        }
        if matches!(self.look.page, Page::Drinks) {
            self.deck = self.look.at;
        }
        // A test belongs to its page.
        #[cfg(feature = "surface")]
        self.forget();
        self.before = self.look.page;
        self.look.page = page;
        self.look.begun = now;
        #[cfg(feature = "surface")]
        self.motion.come(Edge::Right);
        self.turn_to(now, if matches!(page, Page::Drinks) { self.deck } else { 0 });
    }

    /// Show the drinks while one is made. A test comes back to its page.
    fn go_drinks(&mut self, now: Millis) {
        #[cfg(feature = "surface")]
        if matches!(self.look.tasting, Tasting::Running(_)) {
            return;
        }
        if self.look.page != Page::Drinks {
            let begun = self.look.begun;
            self.go(now, Page::Drinks);
            self.look.begun = begun;
        }
    }

    /// Get what a gesture from an `edge` does.
    fn goal(&self, edge: Edge, client: &Client) -> Option<Action> {
        let page = self.look.page;
        if !pages::is_shown(&self.look, client) {
            return None;
        }
        let goal = match edge {
            #[cfg(feature = "surface")]
            Edge::Bottom if page == Page::Drinks => {
                let is_ready = client.state().is_some_and(|state| state.function == Function::Ready);
                return (is_ready && self.album.is_some()).then_some(Action::View);
            },
            Edge::Bottom => Page::Drinks,
            #[cfg(feature = "surface")]
            Edge::Left | Edge::Right if page == Page::Drinks => {
                let is_ready = client.state().is_some_and(|state| state.function == Function::Ready);
                return (is_ready && client.has_clock()).then_some(Action::Go(Page::Home));
            },
            Edge::Left | Edge::Right => self.parent(client),
            Edge::Top => Page::Panel,
        };
        (page != goal).then_some(Action::Go(goal))
    }

    /// Whether a touch was meant for the page before: the machine has changed
    /// the page just now, or it is the second one at the same place, which
    /// does something else by now. Stop may only be such a second one.
    fn is_hasty(&self, now: Millis, place: [u16; 2], below: Option<Action>) -> bool {
        let Some(action) = below else { return false };
        let is_fresh = now < self.fresh;
        let is_second = self.last.is_some_and(|last| {
            let is_near = last.place.into_iter().zip(place).all(|(one, other)| one.abs_diff(other) <= NEAR);
            is_near && last.action != below && (is_fresh || now < last.at.after(CALM))
        });
        is_fresh && action != Action::Act(Act::Stop) || is_second && !matches!(action, Action::Type(_))
    }

    /// Whether something has to happen soon without a new touch or state.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn is_held(&self) -> bool { self.finger.is_some_and(|finger| finger.action.is_some()) }

    /// Whether the page is different with each picture: it moves, or has a
    /// film.
    #[cfg(feature = "surface")]
    #[inline]
    #[must_use = "the state is only read"]
    pub fn is_moving(&self, now: Millis, client: &Client) -> bool {
        let has_film = client.state().is_some_and(|state| {
            state.question.is_some() || !matches!(state.function, Function::Ready | Function::Standby)
        });
        let is_coming = now < self.look.begun.after(COMING) || self.motion.is_springing(now);
        let is_filling = self.look.page == Page::Information && now < self.look.begun.after(FILLING);
        let is_asked = matches!(self.look.page, Page::Ask(_) | Page::Chore(_));
        let is_ready = client.state().is_some_and(|state| state.function == Function::Ready);
        let is_idle = self.look.page == Page::Drinks
            && self.look.is_single
            && is_ready
            && now <= self.look.rested.after(pages::IDLE);
        has_film || is_coming || is_filling || is_asked || is_idle || self.finger.is_some() || self.roll.is_moving()
    }

    /// Take the taste of the test espresso.
    #[cfg(feature = "surface")]
    fn judge(&mut self, taste: Taste, client: &Client) {
        let (Page::Test(place), Tasting::Asked(time)) = (self.look.page, self.look.tasting) else { return };
        let Some(beans) = client.store().beans(place) else { return };
        let is_too_fine = client.state().is_some_and(|state| state.alarms.contains(Alarm::TooFine));
        let temperature = client.store().temperature().unwrap_or_default();
        self.look.tasting = Tasting::Known(time, Advice::of(taste, time, is_too_fine, &beans, temperature));
    }

    /// Keep the name of the keyboard. New beans are used at once.
    fn keep_name(&mut self, now: Millis, client: &mut Client) {
        let Page::Letters(owner) = self.look.page else { return };
        let name = Name::new(self.look.name.as_str()).unwrap_or_default();
        let setting = match owner {
            Owner::Beans(_) if name.as_str().is_empty() => None,
            Owner::Beans(place) => client.store().beans(place).map(|own| Setting::Beans(place, Beans { name, ..own })),
            Owner::User(profile) => {
                client.store().user(profile).map(|own| Setting::User(profile, User { name, ..own }))
            },
        };
        let Some(own) = setting else {
            self.leave(now, client);
            return;
        };
        client.ask(Request::Set(own));
        if let Owner::Beans(place) = owner
            && is_free(place, client)
        {
            self.choose_beans(Some(place), client);
        }
        self.go(now, self.look.page.parent());
    }

    /// Get the key of the recipe on the page.
    fn key(&self, client: &Client) -> Option<Recipe> {
        let (Page::Amounts(drink) | Page::Recipe(drink) | Page::Teas(drink)) = self.look.page else { return None };
        Some(Recipe { drink, profile: choices(client).profile, size: self.look.size })
    }

    /// Go back.
    fn leave(&mut self, now: Millis, client: &Client) {
        self.go(now, self.parent(client));
        #[cfg(feature = "surface")]
        self.motion.come(Edge::Left);
    }

    /// Get the key beside the display whose light is on.
    #[inline]
    #[must_use = "the key is only read"]
    pub fn lit(&self, now: Millis, client: &Client) -> Option<Key> {
        let is_shown = client.state().is_some_and(|state| state.function == Function::Ready) && client.is_linked(now);
        self.look.filter.key().filter(|_| is_shown && self.look.page == Page::Drinks)
    }

    /// Measure the films and the time in which an espresso flows.
    #[cfg(feature = "surface")]
    fn measure(&mut self, now: Millis, state: &State) {
        self.look.film.update(now, state);
        let is_espresso = state.function == Function::Drink && state.drink.is_some_and(|own| own.number() == 1);
        if is_espresso && state.step == Step::Brew {
            self.brewed = self.brewed.or(Some(now));
        } else if let Some(begin) = self.brewed.take() {
            // nonzero: a constant.
            self.look.cups_time = NonZeroU16::new(now.since(begin).wrapping_div(100).saturating_cast());
        } else {
            // No espresso flows.
        }
    }

    /// Create the display after a start.
    #[inline]
    #[must_use = "the display is only made"]
    pub const fn new(now: Millis) -> Self {
        let look = Look {
            at: 0,
            begun: now,
            #[cfg(feature = "surface")]
            cups: [None; 3],
            #[cfg(feature = "surface")]
            cups_time: None,
            ended: None,
            failure: None,
            #[cfg(feature = "surface")]
            film: Film::NONE,
            filter: Filter::All,
            is_edited: false,
            caps: Caps::Large,
            #[cfg(feature = "surface")]
            is_single: false,
            linked: now,
            name: Line::new(),
            order: None,
            page: Page::Drinks,
            #[cfg(feature = "surface")]
            rested: now,
            served: Served::No,
            size: Size::Medium,
            taste: None,
            #[cfg(feature = "surface")]
            tasting: Tasting::None,
        };
        Self {
            #[cfg(feature = "surface")]
            album: None,
            before: Page::Drinks,
            #[cfg(feature = "surface")]
            brewed: None,
            deck: 0,
            finger: None,
            fresh: now,
            is_begun: false,
            language: Language::German,
            last: None,
            light: Light::new(now),
            look,
            #[cfg(feature = "surface")]
            motion: Motion::new(now),
            news: NO_NEWS,
            past: None,
            roll: Roll::new(now, 0),
            tone: None,
            touched: now,
            #[cfg(feature = "surface")]
            tried: None,
        }
    }

    /// Use the parts of the flash, or none while they are changed.
    #[cfg(feature = "surface")]
    #[inline]
    pub const fn open(&mut self, album: Option<&'static Album<'static>>) {
        if album.is_some() != self.album.is_some() {
            self.look.is_single = album.is_some();
            self.deck = 0_i32;
        }
        self.album = album;
    }

    /// Get the page to go back to. Beans without a name have no page, and a
    /// program goes back to the information if it was opened there.
    fn parent(&self, client: &Client) -> Page {
        let page = self.look.page;
        if matches!(page, Page::Ask(_)) && self.before == Page::Information {
            return Page::Information;
        }
        #[cfg(feature = "surface")]
        if matches!(page, Page::Switch(_)) && self.before == Page::Home {
            return Page::Home;
        }
        let is_new = matches!(page, Page::Letters(Owner::Beans(place)) if is_free(place, client));
        if is_new { Page::Beans } else { page.parent() }
    }

    /// Choose something for a setting.
    fn pick(topic: Topic, number: u8, client: &mut Client) {
        for setting in topic.settings(number, client.store()).into_iter().flatten() {
            client.ask(Request::Set(setting));
        }
    }

    /// Prepare a page that the user has chosen.
    fn prepare(&mut self, client: &Client) {
        if let Page::Letters(owner) = self.look.page {
            let name = match owner {
                Owner::Beans(place) => client.store().beans(place).map(|own| own.name),
                Owner::User(profile) => client.store().user(profile).map(|own| own.name),
            };
            self.look.name = Line::new().text(name.unwrap_or_default().as_str());
            self.look.caps = if self.look.name.as_str().is_empty() { Caps::Large } else { Caps::Small };
        } else if let Page::Recipe(_) = self.look.page {
            self.look.size = Size::Medium;
            self.look.order = None;
            self.look.taste = None;
            self.look.is_edited = false;
        } else {
            // The others need nothing.
        }
    }

    /// Show the drinks of `key`, or all of them if its light is on already. A
    /// test espresso that flows keeps its page, which has a question after it.
    fn press(&mut self, now: Millis, key: Key, client: &Client) {
        #[cfg(feature = "surface")]
        let is_testing = matches!(self.look.tasting, Tasting::Running(_)) && is_making(client);
        #[cfg(not(feature = "surface"))]
        let is_testing = false;
        if !self.light.touch(now, client) && !is_testing {
            self.look.failure = None;
            self.tone = Some(Tone::Click);
            let is_lit = self.lit(now, client) == Some(key);
            self.look.filter = if is_lit { Filter::All } else { key.filter() };
            self.go(now, Page::Drinks);
            self.look.begun = now;
            self.turn_to(now, 0);
            self.is_begun = true;
        }
    }

    /// Get the time in ms without a touch after which the drinks come back.
    const fn rest(&self) -> u32 {
        #[cfg(feature = "surface")]
        if !matches!(self.look.tasting, Tasting::None) {
            return WORK;
        }
        // The time stays until somebody wants something else.
        #[cfg(feature = "surface")]
        if matches!(self.look.page, Page::Home) {
            return u32::MAX;
        }
        let is_program = matches!(self.look.page, Page::Ask(own) if !matches!(own, Function::Restore));
        if is_program || matches!(self.look.page, Page::Chore(_)) { WORK } else { HOME }
    }

    /// Show the standby from its first tiles on.
    const fn rewind(&mut self, now: Millis) {
        self.deck = 0_i32;
        #[cfg(feature = "surface")]
        if matches!(self.look.page, Page::Home) {
            self.look.page = Page::Drinks;
        }
        if matches!(self.look.page, Page::Drinks) {
            self.turn_to(now, 0);
        }
    }

    /// Move the slider of a recipe with the finger.
    fn slide(&mut self, value: Value, begin: u8, way: i32) {
        let Some(ref mut order) = self.look.order else { return };
        let (room, step) = if value == Value::Coffee {
            (COFFEE, COFFEE_STEP)
        } else {
            (if order.key.drink.extra() == Extra::Milk { MILK } else { WATER }, 1)
        };
        let whole = i32::from(room.end().saturating_sub(*room.start()));
        let moved = way.saturating_mul(whole).checked_div(SLIDER).unwrap_or_default();
        let free = i32::from(begin).saturating_add(moved).clamp((*room.start()).into(), (*room.end()).into());
        let next =
            free.saturating_cast::<u8>().checked_div(step).unwrap_or_default().saturating_mul(step).max(*room.start());
        let recipe = &mut order.recipe;
        let old = *recipe;
        if value == Value::Coffee {
            pour(recipe, &mut self.look.taste, next);
        } else {
            recipe.extra = next;
        }
        self.look.is_edited |= *recipe != old;
    }

    /// End a gesture from an `edge`. One that is too short lets the page spring
    /// back.
    fn swipe(&mut self, now: Millis, edge: Edge, finger: &Finger, client: &Client) {
        self.last = None;
        let goal = self.goal(edge, client).filter(|_| edge.counts(finger.first, finger.last, finger.begun, now));
        #[cfg(feature = "surface")]
        self.motion.spring(now, if goal.is_some() { [0; 2] } else { pulled(edge, finger) });
        if let Some(action) = goal {
            match action {
                #[cfg(feature = "surface")]
                Action::View => self.change_view(now),
                Action::Go(page) => self.go(now, page),
                _ => {},
            }
            self.tone = Some(Tone::Click);
            #[cfg(feature = "surface")]
            self.motion.come(edge);
        }
    }

    /// Get the tone that is due, once. Without tones only an alarm and a tone
    /// that the user tries sound.
    #[inline]
    pub fn take_tone(&mut self, client: &Client) -> Option<Sound> {
        let has_tones = client.store().switches().is_some_and(|own| own.has_tones);
        let is_soft = choices(client).comfort.is_soft;
        let due = self.tone.take().filter(|&own| has_tones || own == Tone::Alarm);
        #[cfg(feature = "surface")]
        let tone = self.tried.take().or(due)?;
        #[cfg(not(feature = "surface"))]
        let tone = due?;
        Some(Sound { is_soft: is_soft && tone != Tone::Alarm, tone })
    }

    /// Make a test espresso of the beans, which are used from now on.
    #[cfg(feature = "surface")]
    fn test(&mut self, place: Place, client: &mut Client) {
        let Some(drink) = Drink::new(1) else { return };
        self.choose_beans(Some(place), client);
        let key = Recipe { drink, profile: choices(client).profile, size: Size::Medium };
        let usual = drink.given(Size::Medium);
        let order = Order { key, recipe: Contents { coffee: TEST, ..usual } };
        self.look.tasting = Tasting::Running(place);
        client.ask(Request::Brew(Brew::Own(order)));
    }

    /// Follow a touch on the page that `scene` shows.
    #[inline]
    pub fn touch(&mut self, now: Millis, event: Event, scene: &Scene, client: &mut Client) {
        if event != Event::Lost {
            self.touched = now;
        }
        match event {
            Event::Finger(place) if self.finger.is_some() => self.touch_on(now, place, client),
            Event::Finger(place) => self.touch_down(now, place, scene, client),
            Event::Gone => {
                let reach = pages::reach(&self.look, now, client);
                let has_moved = self.finger.is_some_and(|own| own.action.is_none() && !own.wakes);
                self.roll.release(now, reach);
                let Some(finger) = self.finger.take().filter(|own| !own.wakes) else { return };
                if let Some(edge) = finger.edge {
                    self.swipe(now, edge, &finger, client);
                    return;
                }
                if finger.slide.is_some() || finger.action.is_some_and(is_quick) {
                    return;
                }
                if has_moved {
                    self.last = None;
                    return;
                }
                let way = finger.first.into_iter().zip(finger.last).map(|(from, to)| from.abs_diff(to)).max();
                match (finger.action, scene.action_at(finger.last)) {
                    // The finger can take the knob of a setting along.
                    (Some(Action::Pick(topic, _)), Some(last @ Action::Pick(other, _))) if topic == other => {
                        self.apply(now, last, client);
                    },
                    (Some(action), last) if last == Some(action) && way.is_none_or(|own| own < SWIPE) => {
                        self.apply(now, action, client);
                    },
                    _ => {},
                }
            },
            Event::Key(key) => self.press(now, key, client),
            // The fields are made to a key before.
            Event::Keys(_) => {},
            // Its end is not known, so it does nothing any more.
            Event::Lost => {
                self.roll.release(now, pages::reach(&self.look, now, client));
                if let Some(ref mut finger) = self.finger {
                    finger.action = None;
                    finger.edge = None;
                    finger.slide = None;
                    finger.wakes = true;
                }
            },
        }
    }

    /// Take a finger that comes to the display.
    fn touch_down(&mut self, now: Millis, place: [u16; 2], scene: &Scene, client: &mut Client) {
        // The first touch of a dark display does nothing else.
        let was_dark = self.light.touch(now, client);
        if was_dark {
            self.rewind(now);
        }
        // The same holds for a notice, which hides what is below. Stop always
        // acts.
        let has_notice = self.look.failure.take().is_some();
        // A touch of a page that moves only stops it.
        let has_moved = self.roll.hold(now, place);
        let below = scene.action_at(place).filter(|&own| !has_moved || own == Action::Act(Act::Stop));
        let is_hasty = self.is_hasty(now, place, below);
        let wakes = was_dark || has_notice && below != Some(Action::Act(Act::Stop));
        let action = below.filter(|_| !wakes && !is_hasty);
        if !is_hasty && (action.is_some() || wakes) {
            self.last = Some(Tap { action, at: now, place });
        }
        // A finger beside all keys can move the page, too.
        self.finger = Some(Finger {
            action,
            begun: now,
            edge: None,
            first: place,
            last: place,
            repeat: now.after(HOLD),
            slide: None,
            wakes: wakes || is_hasty,
        });
        if action.is_some() {
            self.tone = Some(Tone::Click);
        }
        // These do not wait for the end of the touch.
        if let Some(own) = action.filter(|&own| is_quick(own)) {
            self.apply(now, own, client);
        }
    }

    /// Follow a finger that moves.
    fn touch_on(&mut self, now: Millis, place: [u16; 2], client: &Client) {
        let Some(mut finger) = self.finger else { return };
        finger.last = place;
        if finger.edge.is_none()
            && finger.slide.is_none()
            && !finger.wakes
            && !self.roll.is_held()
            && !is_sliding(finger.action)
        {
            finger.edge = Edge::begun(finger.first, place).filter(|&edge| self.goal(edge, client).is_some());
        }
        if finger.edge.is_some() {
            finger.action = None;
            self.finger = Some(finger);
            return;
        }
        let ([from, _], [to, _]) = (finger.first, place);
        if let Some(Action::Change(value @ (Value::Coffee | Value::Extra), _)) = finger.action
            && from.abs_diff(to) >= SLACK
            && let Some(order) = self.look.order
        {
            let begin = if value == Value::Coffee { order.recipe.coffee } else { order.recipe.extra };
            finger.slide = finger.slide.or(Some((value, begin)));
            finger.action = None;
        }
        if let Some((value, begin)) = finger.slide {
            self.slide(value, begin, i32::from(to).saturating_sub(from.into()));
        } else if !finger.wakes
            && pages::is_shown(&self.look, client)
            && self.roll.drag(now, place, pages::reach(&self.look, now, client))
        {
            finger.action = None;
            self.look.at = self.roll.at();
        } else {
            // It has not moved far enough.
        }
        self.finger = Some(finger);
    }

    /// Show the page from another place on.
    const fn turn_to(&mut self, now: Millis, at: i32) {
        self.roll = Roll::new(now, at);
        self.look.at = at;
    }

    /// Follow the time and the machine.
    #[inline]
    pub fn update(&mut self, now: Millis, client: &mut Client) {
        self.light.follow(now, client);
        if let Some(own) = client.store().choices() {
            self.language = own.comfort.language;
        }
        if client.is_linked(now) {
            self.look.linked = now;
        }
        if let Some(failure) = client.take_failure(now) {
            self.look.failure = Some((failure, now.after(NOTICE)));
            self.tone = Some(Tone::Question);
        }
        self.look.failure = self.look.failure.filter(|&(_, until)| now < until);
        if let Some(state) = client.state().copied() {
            self.follow(now, &state);
            #[cfg(feature = "surface")]
            self.measure(now, &state);
            if state.function != Function::Standby && !self.is_begun {
                self.begin(now);
            }
        }
        if *client.news() != self.news {
            let ended = pages::update::ended(&self.news, client.news());
            self.news = *client.news();
            self.look.ended = self.look.ended.filter(|own| pages::update::is_told(own.0, &self.news));
            if let Some((_, has_worked)) = ended {
                self.look.ended = ended;
                self.tone = Some(if has_worked { Tone::Updated } else { Tone::Question });
            }
        }
        #[cfg(feature = "surface")]
        if matches!(self.look.tasting, Tasting::Running(_)) && !is_making(client) && now >= self.touched.after(BEGIN) {
            self.look.tasting = Tasting::None;
        }
        #[cfg(feature = "surface")]
        client.show_home(self.look.page == Page::Home);
        if now >= self.touched.after(self.rest()) && self.look.page != Page::Drinks {
            self.go(now, Page::Drinks);
        }
        self.roll.update(now, pages::reach(&self.look, now, client));
        self.look.at = self.roll.at();
        #[cfg(feature = "surface")]
        if self.roll.is_moving()
            || self.finger.is_some()
            || self.look.page != Page::Drinks
            || client.state().is_none_or(|state| state.function != Function::Ready)
        {
            self.look.rested = now;
        }
        #[cfg(feature = "surface")]
        if self.look.page == Page::Drinks
            && self.look.is_single
            && !self.roll.is_moving()
            && let Some(drink) = pages::drinks::middle(&self.look, client)
        {
            let _order = client.recipe(Recipe { drink, profile: choices(client).profile, size: Size::Medium });
        }
        if let Some(key) = self.key(client) {
            let order = client.recipe(key);
            if order.is_some() && (!self.look.is_edited || self.look.order == order) {
                self.look.order = order;
                self.look.taste = None;
                self.look.is_edited = false;
            }
        }
        if let Some(ref mut finger) = self.finger
            && self.look.page == Page::Drinks
            && let Some(Action::Go(Page::Recipe(drink))) = finger.action
            && now >= finger.begun.after(LONG)
        {
            finger.action = None;
            self.tone = Some(Tone::Click);
            favour(drink, client);
        }
        if let Some(ref mut finger) = self.finger
            && let Some(action @ Action::Change(..)) = finger.action
            && now >= finger.repeat
        {
            finger.repeat = now.after(REPEAT);
            self.touched = now;
            self.apply(now, action, client);
        }
    }

    /// Get the points to the right and down between the page and its place, and
    /// its opacity. A page of this `share` comes, or a gesture moves it.
    #[cfg(feature = "surface")]
    fn way(&self, now: Millis, share: u8) -> ([i16; 2], u8) {
        if let Some(finger) = self.finger
            && let Some(edge) = finger.edge
        {
            let way = edge.way(finger.first, finger.last).min(200);
            return (pulled(edge, &finger), 255_u16.saturating_sub(way.wrapping_shr(1)).saturating_cast());
        }
        (self.motion.way(now, share), share)
    }

    /// Use the keyboard.
    fn write(&mut self, letter: Letter) {
        match letter {
            Letter::Add(character) => {
                let longer = self.look.name.text(character.encode_utf8(&mut [0; 4]));
                if Name::new(longer.as_str()).is_some() {
                    self.look.name = longer;
                }
                self.look.caps = match (character, self.look.caps) {
                    (_, Caps::Signs) => Caps::Signs,
                    (' ', _) => Caps::Large,
                    _ => Caps::Small,
                };
            },
            Letter::Erase => {
                let name = self.look.name;
                let text = name.as_str();
                let shorter = text.char_indices().next_back().and_then(|(end, _)| text.get(..end));
                self.look.name = Line::new().text(shorter.unwrap_or_default());
            },
            Letter::Other => {
                self.look.caps = if self.look.caps == Caps::Signs { Caps::Small } else { Caps::Signs };
            },
            Letter::Shift => {
                self.look.caps = if self.look.caps == Caps::Large { Caps::Small } else { Caps::Large };
            },
        }
    }
}

/// Get the tone for a change of the machine.
fn tone(was: Past, own: Past) -> Option<Tone> {
    if own.alarm.is_some() && own.alarm != was.alarm {
        return Some(Tone::Alarm);
    }
    if own.question.is_some() && own.question != was.question {
        return Some(Tone::Question);
    }
    let is_done = own.step == Step::More && was.step != Step::More && !own.has_rest;
    let has_ended = was.function == Function::Drink && own.function != Function::Drink && was.step != Step::More;
    if is_done || has_ended {
        return Some(Tone::Done);
    }
    if own.function != was.function {
        return match (was.function, own.function) {
            (_, Function::SwitchOn) => Some(Tone::On),
            (_, Function::SwitchOff) => Some(Tone::Off),
            (Function::SwitchOn, Function::Ready) => Some(Tone::Ready),
            _ => None,
        };
    }
    let accessories = |past: Past| !matches!(past.accessory, Accessory::None);
    let parts = |past: Past| [past.fittings[0], past.fittings[1], accessories(past)];
    let (before, after) = (parts(was), parts(own));
    if before.into_iter().zip(after).any(|(old, new)| old && !new) {
        Some(Tone::TakeOut)
    } else if before != after {
        Some(Tone::PutIn)
    } else {
        None
    }
}

/// Get what is chosen for all drinks, or the usual choice before the power
/// board has sent it.
pub(crate) fn choices(client: &Client) -> Choices { client.store().choices().unwrap_or_default() }

/// Whether a drink is made.
#[cfg(feature = "surface")]
fn is_making(client: &Client) -> bool { client.state().is_some_and(|state| state.function == Function::Drink) }

/// Whether a place has no beans.
fn is_free(place: Place, client: &Client) -> bool {
    client.store().beans(place).is_none_or(|own| own.name.as_str().is_empty())
}

/// Add a drink to the favourites of the profile, or take it away.
fn favour(drink: Drink, client: &mut Client) {
    let profile = choices(client).profile;
    if let Some(user) = client.store().user(profile) {
        let favourites = user.favourites.toggled(drink);
        client.ask(Request::Set(Setting::User(profile, User { favourites, ..user })));
    }
}

/// Get the points to the right and down by which a gesture moves the page. It
/// follows the finger with the half of its way.
#[cfg(feature = "surface")]
const fn pulled(edge: Edge, finger: &Finger) -> [i16; 2] {
    edge.moved(edge.way(finger.first, finger.last).wrapping_shr(1).cast_signed())
}

/// Change the coffee of a `recipe` to this `amount` in ml. The dose goes along
/// with it from the `taste` that the user has chosen.
fn pour(recipe: &mut Contents, taste: &mut Option<(u8, Strength)>, amount: u8) {
    let (coffee, strength) = *taste.get_or_insert((recipe.coffee, recipe.strength));
    recipe.coffee = amount;
    recipe.strength = strength.balanced(coffee, amount);
}

/// Whether an action does not wait for the end of its touch. The sliders of a
/// recipe wait, as the finger can move them.
const fn is_quick(action: Action) -> bool {
    let is_slider = matches!(action, Action::Change(Value::Coffee | Value::Extra, _));
    matches!(action, Action::Act(Act::Stop) | Action::Change(..)) && !is_slider
}

/// Whether a finger can take something along from side to side.
const fn is_sliding(action: Option<Action>) -> bool {
    matches!(action, Some(Action::Change(Value::Coffee | Value::Extra, _) | Action::Pick(..)))
}

/// Get the next level, or the same one at the end.
fn level<const MOST: u8>(own: Level<MOST>, way: Way) -> Level<MOST> {
    Level::new(stepped(own.get(), way)).unwrap_or(own)
}

/// Get the one beside `own` in the order of `all`, or `own` at the end.
fn neighbour<T>(all: &[T], own: T, way: Way) -> T
where
    T: Copy + PartialEq,
{
    let place = all.iter().position(|&one| one == own).unwrap_or_default();
    let next = match way {
        Way::Less => place.saturating_sub(1),
        Way::More => place.saturating_add(1),
    };
    all.get(next).copied().unwrap_or(own)
}

/// Get the next number.
const fn stepped(number: u8, way: Way) -> u8 {
    match way {
        Way::Less => number.saturating_sub(1),
        Way::More => number.saturating_add(1),
    }
}

#[cfg(test)] mod tests;
