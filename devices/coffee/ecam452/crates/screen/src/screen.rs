//! What the display shows, and what a touch of it does.

use crate::{
    action::{Action, Key, Letter, Owner, Page, Value, Way},
    client::{Client, Failure},
    light::Light,
    line::Line,
    pages,
    scene::Scene,
    touch::Event,
};
use ecam_messages::{
    drink::{Extra, Page as Deck},
    name::Name,
    recipe::{COFFEE, Key as Recipe, MILK, Order, Shift, Size, Strength, Tea, WATER},
    request::{Act, Brew, Request, Stock},
    setting::{Beans, Brightness, Choices, Favourites, Level, Place, Radio, Setting, Switches, User},
    state::{Function, State, Step},
};
use ecam_model::{time::Millis, view::Question};

/// Time in ms without a touch after which the drinks come back.
const HOME: u32 = 60_000;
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
/// Least way in points of a finger that turns a page.
const SWIPE: u16 = 60;
/// Steps of the coffee in ml.
const COFFEE_STEP: u8 = 5;
/// Steps of the brightness in percent.
const BRIGHTNESS_STEP: u8 = 10;

/// Tones of the buzzer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// The user has to do something.
    Attention,
    /// Something was touched.
    Click,
    /// A drink or a program is done.
    Done,
}

/// Finger on the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Finger {
    /// What it does when it leaves the display.
    action: Option<Action>,
    /// First place.
    first:  [u16; 2],
    /// Last place.
    last:   [u16; 2],
    /// Time of the next repeated change.
    repeat: Millis,
    /// Whether it does nothing, because it has only turned the light on or
    /// closed a notice, or was lost.
    wakes:  bool,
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

/// What the pages need beside the state of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Look {
    /// Page of the drinks, `None` for the favourites.
    pub deck:      Option<Deck>,
    /// Failure of a request with the time at which it goes.
    pub failure:   Option<(Failure, Millis)>,
    /// Whether the keyboard shows digits and signs.
    pub has_signs: bool,
    /// Whether the user has changed the recipe.
    pub is_edited: bool,
    /// Whether the keyboard shows large letters.
    pub is_large:  bool,
    /// Last time with a link.
    pub linked:    Millis,
    /// Name on the keyboard.
    pub name:      Line,
    /// Recipe of the page.
    pub order:     Option<Order>,
    /// Page.
    pub page:      Page,
    /// Part of the page.
    pub sheet:     u16,
    /// Size of the recipe.
    pub size:      Size,
}

/// What the display shows.
#[derive(Debug)]
pub struct Screen {
    /// Part of the drinks that is shown.
    deck:     u16,
    /// Finger, `None` without one.
    finger:   Option<Finger>,
    /// End of the time in which a page that came by itself is new.
    fresh:    Millis,
    /// Whether the user could have more at the last look.
    had_more: bool,
    /// Whether the first drinks after the start or a standby were chosen.
    is_begun: bool,
    /// Last touch.
    last:     Option<Tap>,
    /// Light.
    light:    Light,
    /// What the pages need.
    look:     Look,
    /// What the program asked at the last look.
    question: Option<Question>,

    /// Tone to make.
    tone:    Option<Tone>,
    /// Last touch.
    touched: Millis,
    /// Function at the last look.
    was:     Option<Function>,
}

impl Screen {
    /// Do what was touched.
    fn apply(&mut self, action: Action, client: &mut Client) {
        match action {
            Action::Act(act) => client.ask(Request::Act(act)),
            Action::Back => self.leave(client),
            Action::Change(value, way) => self.change(value, way, client),
            Action::Choose(beans) => Self::choose(client, |choices| Choices { beans, ..choices }),
            Action::Delete(place) => {
                client.ask(Request::Set(Setting::Beans(place, Beans::default())));
                self.go(Page::Beans);
            },
            Action::Favour => {
                if let Page::Recipe(drink) = self.look.page
                    && let profile = choices(client).profile
                    && let Some(user) = client.store().user(profile)
                {
                    let favourites = user.favourites.toggled(drink);
                    client.ask(Request::Set(Setting::User(profile, User { favourites, ..user })));
                }
            },
            Action::Filled => client.ask(Request::Beans(Stock::Enough)),
            Action::Go(page) => {
                self.go(page);
                self.prepare(client);
            },
            // The changes stay until the power board has them.
            Action::Keep => {
                if let Some(order) = self.look.order {
                    client.ask(Request::Keep(Brew::Own(order)));
                }
            },
            Action::Name => self.keep_name(client),
            Action::Next => self.look.sheet = self.look.sheet.saturating_add(1),
            Action::Original => {
                if let Some(key) = self.key(client) {
                    client.ask(Request::Keep(Brew::Usual(key)));
                    self.look.is_edited = false;
                }
            },
            Action::Previous => self.look.sheet = self.look.sheet.saturating_sub(1),
            Action::Run(function) => {
                client.ask(Request::Run(function));
                self.go(Page::Drinks);
            },
            Action::Size(size) => {
                self.look.size = size;
                self.look.order = None;
                self.look.is_edited = false;
            },
            Action::Start => {
                let own = self.look.order.filter(|_| self.look.is_edited).map(Brew::Own);
                if let Some(brew) = own.or_else(|| self.key(client).map(Brew::Usual)) {
                    client.ask(Request::Brew(brew));
                }
            },
            Action::Type(letter) => self.write(letter),
            Action::Unfit => {
                if let Some(own) = client.store().switches() {
                    client.ask(Request::Set(Setting::Switches(Switches { has_filter: false, ..own })));
                }
                self.go(Page::Care);
            },
            Action::User(profile) => Self::choose(client, |choices| Choices { profile, ..choices }),
        }
    }

    /// Begin with the favourites, or with the hot drinks if the user has none.
    fn begin(&mut self, client: &Client) {
        let store = client.store();
        let Some(user) = store.choices().and_then(|choices| store.user(choices.profile)) else { return };
        self.look.deck = (user.favourites == Favourites::default()).then_some(Deck::Hot);
        self.deck = 0;
        if self.look.page == Page::Drinks {
            self.look.sheet = 0;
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
        let setting = match value {
            Value::AutoOff => store.auto_off().map(|own| Setting::AutoOff(level(own, way))),
            Value::BeanHeat(place) => store.beans(place).map(|own| {
                let heat = own.temperature.map_or(0, |temperature| temperature.get().saturating_add(1));
                let next = stepped(heat, way).checked_sub(1).map(|number| Level::new(number).or(own.temperature));
                Setting::Beans(place, Beans { temperature: next.flatten(), ..own })
            }),
            Value::BeanShift(place) => store.beans(place).map(|own| {
                let shift = neighbour(&[Shift::Weaker, Shift::None, Shift::Stronger], own.shift, way);
                Setting::Beans(place, Beans { shift, ..own })
            }),
            Value::Brightness => store.choices().map(|own| {
                let percent = match way {
                    Way::Less => own.brightness.get().saturating_sub(BRIGHTNESS_STEP),
                    Way::More => own.brightness.get().saturating_add(BRIGHTNESS_STEP),
                };
                Setting::Choices(Choices { brightness: Brightness::new(percent).unwrap_or(own.brightness), ..own })
            }),
            Value::Coffee | Value::Extra | Value::Strength | Value::Tea => {
                self.edit(value, way);
                return;
            },
            Value::Dial(place) => {
                store.beans(place).map(|own| Setting::Beans(place, Beans { dial: level(own.dial, way), ..own }))
            },
            Value::Hardness => store.hardness().map(|own| Setting::Hardness(level(own, way))),
            Value::Radio => {
                store.radio().map(|own| Setting::Radio(neighbour(&[Radio::Off, Radio::On, Radio::Remote], own, way)))
            },
            Value::Saving => {
                store.switches().map(|own| Setting::Switches(Switches { is_saving: way == Way::More, ..own }))
            },
            Value::Temperature => store.temperature().map(|own| Setting::Temperature(level(own, way))),
            Value::Tones => {
                store.switches().map(|own| Setting::Switches(Switches { has_tones: way == Way::More, ..own }))
            },
        };
        if let Some(own) = setting {
            client.ask(Request::Set(own));
        }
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

    /// Draw the page.
    #[inline]
    pub fn draw(&self, now: Millis, client: &Client, scene: &mut Scene) {
        scene.begin(self.finger.and_then(|finger| finger.action));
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
                recipe.coffee = next.clamp(*COFFEE.start(), *COFFEE.end());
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
            },
            Value::Tea => recipe.tea = neighbour(&Tea::ALL, recipe.tea, way),
            Value::AutoOff
            | Value::BeanHeat(_)
            | Value::BeanShift(_)
            | Value::Brightness
            | Value::Dial(_)
            | Value::Hardness
            | Value::Radio
            | Value::Saving
            | Value::Temperature
            | Value::Tones => return,
        }
        self.look.is_edited = true;
    }

    /// Follow what the machine does.
    fn follow(&mut self, now: Millis, state: &State) {
        let has_more = state.step == Step::More;
        if (self.was, self.question, self.had_more) != (Some(state.function), state.question, has_more) {
            self.fresh = now.after(CALM);
        }
        self.had_more = has_more;
        let was = self.was.replace(state.function);
        if state.question.is_some() && state.question != self.question {
            self.tone = Some(Tone::Attention);
        }
        self.question = state.question;
        if state.function == Function::Standby {
            self.is_begun = false;
        }
        if was == Some(Function::Drink) && state.function != Function::Drink {
            self.tone = Some(Tone::Done);
        }
        // After a program the drinks come back.
        if state.function == Function::Drink {
            self.go(Page::Drinks);
        }
    }

    /// Show a page from its begin on, and the drinks where they were left.
    const fn go(&mut self, page: Page) {
        if matches!(self.look.page, Page::Drinks) {
            self.deck = self.look.sheet;
        }
        self.look.page = page;
        self.look.sheet = if matches!(page, Page::Drinks) { self.deck } else { 0 };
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

    /// Keep the name of the keyboard. New beans are used at once.
    fn keep_name(&mut self, client: &mut Client) {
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
            self.leave(client);
            return;
        };
        client.ask(Request::Set(own));
        if let Owner::Beans(place) = owner
            && is_free(place, client)
        {
            Self::choose(client, |choices| Choices { beans: Some(place), ..choices });
        }
        self.go(self.look.page.parent());
    }

    /// Get the key of the recipe on the page.
    fn key(&self, client: &Client) -> Option<Recipe> {
        let Page::Recipe(drink) = self.look.page else { return None };
        Some(Recipe { drink, profile: choices(client).profile, size: self.look.size })
    }

    /// Go back. Beans without a name have no page.
    fn leave(&mut self, client: &Client) {
        let page = self.look.page;
        let is_new = matches!(page, Page::Letters(Owner::Beans(place)) if is_free(place, client));
        self.go(if is_new { Page::Beans } else { page.parent() });
    }

    /// Get the key beside the display whose light is on.
    #[inline]
    #[must_use = "the key is only read"]
    pub fn lit(&self, now: Millis, client: &Client) -> Option<Key> {
        let is_shown = client.state().is_some_and(|state| state.function == Function::Ready) && client.is_linked(now);
        (is_shown && self.look.page == Page::Drinks).then_some(match self.look.deck {
            None => Key::Favourites,
            Some(Deck::Cold) => Key::Cold,
            Some(Deck::Hot) => Key::Hot,
            Some(Deck::ToGo) => Key::ToGo,
        })
    }

    /// Create the display after a start.
    #[inline]
    #[must_use = "the display is only made"]
    pub const fn new(now: Millis) -> Self {
        let look = Look {
            deck:      Some(Deck::Hot),
            failure:   None,
            has_signs: false,
            is_edited: false,
            is_large:  true,
            linked:    now,
            name:      Line::new(),
            order:     None,
            page:      Page::Drinks,
            sheet:     0,
            size:      Size::Medium,
        };
        Self {
            deck: 0,
            finger: None,
            fresh: now,
            had_more: false,
            is_begun: false,
            last: None,
            light: Light::new(now),
            look,
            question: None,
            tone: None,
            touched: now,
            was: None,
        }
    }

    /// Prepare a page that the user has chosen.
    fn prepare(&mut self, client: &Client) {
        match self.look.page {
            Page::Letters(owner) => {
                let name = match owner {
                    Owner::Beans(place) => client.store().beans(place).map(|own| own.name),
                    Owner::User(profile) => client.store().user(profile).map(|own| own.name),
                };
                self.look.name = Line::new().text(name.unwrap_or_default().as_str());
                self.look.has_signs = false;
                self.look.is_large = self.look.name.as_str().is_empty();
            },
            Page::Recipe(_) => {
                self.look.size = Size::Medium;
                self.look.order = None;
                self.look.is_edited = false;
            },
            Page::Alarms
            | Page::Ask(_)
            | Page::Beans
            | Page::Blend(_)
            | Page::Care
            | Page::Drinks
            | Page::Information
            | Page::Menu
            | Page::Profiles
            | Page::Settings => {},
        }
    }

    /// Show the drinks of `key`.
    fn press(&mut self, now: Millis, key: Key, client: &Client) {
        if !self.light.touch(now, client) {
            self.look.failure = None;
            self.tone = Some(Tone::Click);
            self.look.deck = key.deck();
            self.is_begun = true;
            self.go(Page::Drinks);
            self.look.sheet = 0;
        }
    }

    /// Get the tone that is due, once.
    #[inline]
    pub fn take_tone(&mut self, client: &Client) -> Option<Tone> {
        let has_tones = client.store().switches().is_some_and(|own| own.has_tones);
        self.tone.take().filter(|_| has_tones)
    }

    /// Follow a touch on the page that `scene` shows.
    #[inline]
    pub fn touch(&mut self, now: Millis, event: Event, scene: &Scene, client: &mut Client) {
        if event != Event::Lost {
            self.touched = now;
        }
        match event {
            Event::Finger(place) => {
                if let Some(ref mut finger) = self.finger {
                    finger.last = place;
                    return;
                }
                // The first touch of a dark display does nothing else.
                let was_dark = self.light.touch(now, client);
                // The same holds for a notice, which hides what is below. Stop
                // always acts.
                let has_notice = self.look.failure.take().is_some();
                let below = scene.action_at(place);
                let is_hasty = self.is_hasty(now, place, below);
                let wakes = was_dark || has_notice && below != Some(Action::Act(Act::Stop));
                let action = below.filter(|_| !wakes && !is_hasty);
                if !is_hasty && (action.is_some() || wakes) {
                    self.last = Some(Tap { action, at: now, place });
                }
                self.finger = Some(Finger { action, first: place, last: place, repeat: now.after(HOLD), wakes });
                if action.is_some() {
                    self.tone = Some(Tone::Click);
                }
                // These do not wait for the end of the touch.
                if let Some(own) = action.filter(|&own| is_quick(own)) {
                    self.apply(own, client);
                }
            },
            Event::Gone => {
                let Some(finger) = self.finger.take().filter(|own| !own.wakes) else { return };
                if finger.action.is_some_and(is_quick) {
                    return;
                }
                if self.turn(&finger, scene, client) {
                    self.last = None;
                    return;
                }
                if let Some(action) = finger.action
                    && scene.action_at(finger.last) == Some(action)
                {
                    self.apply(action, client);
                }
            },
            Event::Key(key) => self.press(now, key, client),
            // Only the chosen key counts.
            Event::Keys(_) => {},
            // Its end is not known, so it does nothing any more.
            Event::Lost => {
                if let Some(ref mut finger) = self.finger {
                    finger.action = None;
                    finger.wakes = true;
                }
            },
        }
    }

    /// Turn the page after a swipe, if it has another part. Returns whether it
    /// was a swipe.
    fn turn(&mut self, finger: &Finger, scene: &Scene, client: &mut Client) -> bool {
        let ([from, _], [to, _]) = (finger.first, finger.last);
        let action = if to < from { Action::Next } else { Action::Previous };
        let is_swipe = from.abs_diff(to) >= SWIPE;
        if is_swipe && scene.offers(action) {
            self.apply(action, client);
        }
        is_swipe
    }

    /// Follow the time and the machine.
    #[inline]
    pub fn update(&mut self, now: Millis, client: &mut Client) {
        self.light.follow(now, client);
        if client.is_linked(now) {
            self.look.linked = now;
        }
        if let Some(failure) = client.take_failure() {
            self.look.failure = Some((failure, now.after(NOTICE)));
            self.tone = Some(Tone::Attention);
        }
        self.look.failure = self.look.failure.filter(|&(_, until)| now < until);
        if let Some(state) = client.state().copied() {
            self.follow(now, &state);
        }
        if !self.is_begun && client.state().is_some_and(|state| state.function != Function::Standby) {
            self.begin(client);
        }
        if now >= self.touched.after(HOME) && self.look.page != Page::Drinks {
            self.go(Page::Drinks);
        }
        if let Some(key) = self.key(client) {
            let order = client.recipe(key);
            if order.is_some() && (!self.look.is_edited || self.look.order == order) {
                self.look.order = order;
                self.look.is_edited = false;
            }
        }
        if let Some(ref mut finger) = self.finger
            && let Some(action @ Action::Change(..)) = finger.action
            && now >= finger.repeat
        {
            finger.repeat = now.after(REPEAT);
            self.touched = now;
            self.apply(action, client);
        }
    }

    /// Use the keyboard.
    fn write(&mut self, letter: Letter) {
        match letter {
            Letter::Add(character) => {
                let longer = self.look.name.text(character.encode_utf8(&mut [0; 4]));
                if Name::new(longer.as_str()).is_some() {
                    self.look.name = longer;
                }
                self.look.is_large = character == ' ';
            },
            Letter::Erase => {
                let name = self.look.name;
                let text = name.as_str();
                let shorter = text.char_indices().next_back().and_then(|(end, _)| text.get(..end));
                self.look.name = Line::new().text(shorter.unwrap_or_default());
            },
            Letter::Other => self.look.has_signs = !self.look.has_signs,
            Letter::Shift => self.look.is_large = !self.look.is_large,
        }
    }
}

/// Get what is chosen for all drinks, or the usual choice before the power
/// board has sent it.
pub(crate) fn choices(client: &Client) -> Choices { client.store().choices().unwrap_or_default() }

/// Whether a place has no beans.
fn is_free(place: Place, client: &Client) -> bool {
    client.store().beans(place).is_none_or(|own| own.name.as_str().is_empty())
}

/// Whether an action does not wait for the end of its touch.
const fn is_quick(action: Action) -> bool { matches!(action, Action::Act(Act::Stop) | Action::Change(..)) }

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
