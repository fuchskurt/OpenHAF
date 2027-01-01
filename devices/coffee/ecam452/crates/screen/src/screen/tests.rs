//! Tests of the pages with a power board that is played.

use crate::{
    action::{Action, Key, Letter, Owner, Page, Value, Way},
    client::Client,
    face::Face,
    scene::{Area, Scene, Shape},
    screen::{Screen, Tone},
    touch::Event,
    words,
};
use alloc::{boxed::Box, format, vec::Vec};
use core::iter;
use ecam_display::exchange::Message;
use ecam_messages::{
    drink::Drink,
    name::Name,
    recipe::{Key as Recipe, Order, Profile, Size, Strength},
    request::{ANSWER, Act, Brew, Greeting, Outcome, Request, STATE, Stock, VALUES, VERSION},
    setting::{Beans, Brightness, Choices, Favourites, Level, Place, RECIPES, Radio, Setting, Switches, User},
    state::{Function, Measures, State, Step, Switches as Fittings},
    values::Values,
};
use ecam_model::{
    time::Millis,
    view::{Alarm, Alarms, Question},
};

/// Display with a power board that is played.
struct Bench {
    /// Client.
    client:  Client,
    /// Requests that were sent.
    heard:   Vec<Request>,
    /// Changed recipe.
    kept:    Option<Order>,
    /// Time.
    now:     Millis,
    /// Outcome of each request.
    outcome: Outcome,
    /// Drawing.
    scene:   Box<Scene>,
    /// Display.
    screen:  Screen,
    /// State of the machine.
    state:   State,
}

impl Bench {
    /// Answer as the power board does.
    fn answer(&mut self, sent: &Message) -> Message {
        let Ok(request) = Request::read(sent.kind(), sent.content()) else {
            return message(STATE, 1, &self.state.bytes());
        };
        let content = match request {
            Request::Hello => Greeting { version: VERSION, ..Greeting::default() }.bytes().to_vec(),
            Request::Recipe(key) => {
                let usual = Order { key, recipe: key.drink.given(key.size) };
                let order = self.kept.filter(|own| own.key == key).unwrap_or(usual);
                iter::once(Outcome::Done.code()).chain(order.bytes()).collect()
            },
            Request::Act(_)
            | Request::Beans(_)
            | Request::Brew(_)
            | Request::Keep(_)
            | Request::Restart
            | Request::Run(_)
            | Request::Set(_) => {
                self.heard.push(request);
                if let Request::Set(setting) = request {
                    self.take(&setting);
                }
                if let Request::Keep(Brew::Own(order)) = request
                    && self.outcome == Outcome::Done
                {
                    self.kept = Some(order);
                    self.send(RECIPES, &[u32::from_le_bytes(order.bytes())]);
                }
                Vec::from([self.outcome.code()])
            },
        };
        message(sent.kind() | ANSWER, sent.tag(), &content)
    }

    /// Check that all of the page can be seen and touched.
    fn check(&self, name: &str) {
        let shapes = self.scene.shapes();
        assert!(shapes.len() < 600, "{name} has {} shapes", shapes.len());
        for shape in shapes {
            let area = match *shape {
                Shape::Fill(area, _) => area,
                Shape::Mask(place, glyph, _) => {
                    assert!(
                        [Face::Small, Face::Text].iter().all(|face| face.character('\u{2026}') != Some(glyph)),
                        "{name} has a text without room"
                    );
                    Area::new(place, glyph.size().map(u16::from))
                },
            };
            let end = [area.x.strict_add(area.width), area.y.strict_add(area.height)];
            assert!(end[0] <= 480 && end[1] <= 320, "{name}: {shape:?}");
        }
    }

    /// Create a machine with all settings.
    fn new() -> Self {
        let now = Millis::new(1_000);
        let (mut client, screen) = (Client::new([1, 2, 3]), Screen::new(now));
        client.find_panel();
        let mut bench = Self {
            client,
            heard: Vec::new(),
            kept: None,
            now,
            outcome: Outcome::Done,
            scene: Box::default(),
            screen,
            state: ready(),
        };
        bench.run(200);
        let name = Name::new("Gro\u{df}m\u{fc}tterchen").unwrap_or_default();
        for setting in [
            Setting::Choices(Choices::default()),
            Setting::User(Profile::default(), User { favourites: Favourites::default(), name }),
            Setting::Hardness(Level::default()),
            Setting::Temperature(Level::default()),
            Setting::AutoOff(Level::default()),
            Setting::Radio(Radio::On),
            Setting::Switches(Switches { has_filter: true, has_tones: true, is_saving: false }),
        ] {
            bench.take(&setting);
        }
        for number in 0..4 {
            let place = Level::new(number).unwrap_or_default();
            bench.take(&Setting::Beans(place, Beans::default()));
        }
        bench.run(700);
        bench
    }

    /// Get the middle of what does this.
    fn place(&self, action: Action) -> [u16; 2] {
        let places = (0..320).step_by(4).flat_map(|y| (0..480).step_by(4).map(move |x| [x, y]));
        places.into_iter().find(|&place| self.scene.action_at(place) == Some(action)).unwrap_or([0, 319])
    }

    /// Touch a place.
    fn press(&mut self, place: [u16; 2]) {
        for event in [Event::Finger(place), Event::Gone] {
            self.screen.touch(self.now, event, &self.scene, &mut self.client);
        }
        self.run(60);
    }

    /// Let the time pass with blocks of the power board.
    fn run(&mut self, millis: u32) {
        for _ in 0..millis.strict_div(10) {
            self.now = self.now.after(10);
            let sent = self.client.next(self.now);
            let answer = self.answer(&sent);
            let _has_changed = self.client.receive(self.now, &answer);
            self.screen.update(self.now, &mut self.client);
        }
        self.screen.draw(self.now, &self.client, &mut self.scene);
    }

    /// Send values.
    fn send(&mut self, first: u16, values: &[u32]) {
        let mut content = Values::new();
        assert!(content.add(first, values.iter().copied()), "room");
        let _has_changed = self.client.receive(self.now, &message(VALUES, 1, content.as_slice()));
    }

    /// Show what the machine does, after the time in which the page is new.
    fn show(&mut self, state: State) {
        self.state = state;
        self.run(750);
    }

    /// Send the values of a setting.
    fn take(&mut self, setting: &Setting) {
        let (first, values, count) = setting.values();
        self.send(first, values.get(..count).unwrap_or_default());
    }

    /// Touch what does this.
    fn tap(&mut self, action: Action) {
        let place = self.place(action);
        assert_eq!(self.scene.action_at(place), Some(action), "it is on the page");
        self.press(place);
        self.run(700);
    }
}

/// State of a ready machine with the longest numbers.
/// Get a field of a key.
const fn fields(key: Key) -> u8 {
    match key {
        Key::Cold => 0x01,
        Key::Favourites => 0x80,
        Key::Hot => 0x20,
        Key::ToGo => 0x44,
    }
}

/// Get a ready machine.
fn ready() -> State {
    let measures = Measures { coffee: 1_000, milk: 1_200, water: 500, voltage: 230, ..Measures::default() };
    State { function: Function::Ready, measures, ..State::default() }
}

/// Create a message.
fn message(kind: u8, tag: u8, content: &[u8]) -> Message { Message::new(kind, tag, content).unwrap_or(Message::NONE) }

/// Get the recipe of a drink in its medium size.
fn recipe(number: u8) -> Option<Recipe> {
    Drink::new(number).map(|drink| Recipe { drink, profile: Profile::default(), size: Size::Medium })
}

#[test]
fn each_page_fits() {
    let mut bench = Bench::new();
    let place = Level::default();
    let programs = [
        Function::Rinse,
        Function::Cleaning,
        Function::Descaling,
        Function::Filter,
        Function::Emptying,
        Function::Removal,
        Function::Restore,
    ];
    let pages = [
        Page::Alarms,
        Page::Beans,
        Page::Blend(place),
        Page::Care,
        Page::Information,
        Page::Letters(Owner::User(Profile::default())),
        Page::Menu,
        Page::Settings,
    ]
    .into_iter()
    .chain(programs.map(Page::Ask))
    .chain(Drink::all().map(Page::Recipe));
    for page in pages {
        bench.screen.go(page);
        bench.screen.prepare(&bench.client);
        bench.run(100);
        for part in 0..6 {
            bench.screen.look.sheet = part;
            bench.run(10);
            bench.check(&format!("{page:?}, part {part}"));
        }
    }
    for key in [Key::Cold, Key::Favourites, Key::Hot, Key::ToGo] {
        for touched in [fields(key), 0] {
            bench.screen.touch(bench.now, Event::Keys(touched), &bench.scene, &mut bench.client);
        }
        for part in 0..3 {
            bench.screen.look.sheet = part;
            bench.run(10);
            bench.check(&format!("{key:?}, part {part}"));
        }
    }
}

#[test]
fn each_state_fits() {
    let mut bench = Bench::new();
    let questions = [
        Question::BrewUnit,
        Question::Coffee,
        Question::Confirm,
        Question::Done,
        Question::EmptyTank,
        Question::FillTank,
        Question::PlaceCup,
        Question::Refit,
        Question::Refresh,
        Question::TakeCup,
    ];
    let steps = [
        Step::None,
        Step::Heat,
        Step::Grind,
        Step::Move,
        Step::Infuse,
        Step::Brew,
        Step::Milk,
        Step::Water,
        Step::Rinse,
        Step::Descale,
        Step::Empty,
        Step::Finish,
        Step::Wait,
        Step::More,
        Step::Store,
    ];
    for function in (0..=u8::MAX).filter_map(Function::from_code) {
        for drink in [None, Drink::new(13), Drink::new(33)] {
            for question in questions {
                bench.state = State { drink, function, question: Some(question), ..ready() };
                bench.run(10);
                bench.check(&format!("{function:?} asks {question:?}"));
            }
            for (step, progress) in steps.into_iter().zip((0..).step_by(7)) {
                bench.state = State { drink, function, progress, step, ..ready() };
                bench.run(10);
                bench.check(&format!("{function:?} does {step:?}"));
            }
        }
    }
}

#[test]
fn each_alarm_is_told() {
    let mut bench = Bench::new();
    for number in 0..32_u32 {
        let alarms = Alarms::from_bytes(1_u32.wrapping_shl(number).to_le_bytes());
        bench.state = State { alarms, ..ready() };
        bench.screen.go(Page::Drinks);
        bench.run(10);
        bench.check(&format!("alarm {number}"));
        let is_told = bench.scene.offers(Action::Go(Page::Alarms));
        let is_known = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 19, 20, 26, 29].contains(&number);
        assert_eq!(is_told, is_known, "alarm {number}");
        bench.screen.go(Page::Alarms);
        for fault in [0, 1, 2, 7, 0x15, 0x17, 0x29, 0x2A, 0x40, 0x41, 0xFF] {
            bench.state.fault = fault;
            bench.run(10);
            bench.check(&format!("alarm {number} in words"));
        }
    }
}

#[test]
fn a_drink_starts_as_it_is_or_with_changes() {
    let mut bench = Bench::new();
    let Some((key, drink)) = recipe(8).zip(Drink::new(8)) else { return };
    bench.tap(Action::Next);
    bench.tap(Action::Go(Page::Recipe(drink)));
    bench.tap(Action::Start);
    assert_eq!(bench.heard, [Request::Brew(Brew::Usual(key))], "the recipe of the power board");
    bench.heard.clear();
    for (value, way) in [(Value::Coffee, Way::More), (Value::Strength, Way::More), (Value::Extra, Way::Less)] {
        bench.tap(Action::Change(value, way));
    }
    bench.tap(Action::Start);
    let changed = Order::from_bytes([8, 1 | 4_u8.wrapping_shl(2), 70, 40]);
    assert_eq!(bench.heard, changed.map(|own| Request::Brew(Brew::Own(own))).as_slice(), "the changed recipe");
    bench.heard.clear();
    bench.outcome = Outcome::Full;
    bench.tap(Action::Keep);
    assert!(bench.screen.look.is_edited && bench.screen.look.order == changed, "a refused one stays on the page");
    bench.heard.clear();
    bench.run(5_000);
    bench.outcome = Outcome::Done;
    bench.tap(Action::Keep);
    assert_eq!(bench.heard, changed.map(|own| Request::Keep(Brew::Own(own))).as_slice(), "and kept");
    assert!(!bench.screen.look.is_edited && bench.screen.look.order == changed, "as the power board has it");
}

#[test]
fn a_change_goes_on_while_it_is_touched() {
    let mut bench = Bench::new();
    bench.screen.go(Page::Settings);
    bench.run(10);
    let less = Action::Change(Value::Brightness, Way::Less);
    let place = bench.place(less);
    bench.screen.touch(bench.now, Event::Finger(place), &bench.scene, &mut bench.client);
    bench.run(400);
    let brightness = |own: &Bench| own.client.store().choices().map(|choices| choices.brightness.get());
    assert_eq!(brightness(&bench), Some(90), "one step");
    bench.run(3_000);
    assert_eq!(brightness(&bench), Some(Brightness::LEAST.get()), "down to the least");
    bench.screen.touch(bench.now, Event::Gone, &bench.scene, &mut bench.client);
    let count = bench.heard.len();
    bench.run(1_000);
    assert_eq!(bench.heard.len(), count, "nothing after the touch");
}

#[test]
fn a_swipe_turns_the_page_and_does_nothing_else() {
    let mut bench = Bench::new();
    for (from, to, expected) in
        [(300, 200, 1), (300, 200, 2), (300, 200, 2), (200, 300, 1), (200, 300, 0), (200, 300, 0)]
    {
        for event in [Event::Finger([from, 100]), Event::Finger([to, 100]), Event::Gone] {
            bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
        }
        bench.run(20);
        assert_eq!((bench.screen.look.page, bench.screen.look.sheet), (Page::Drinks, expected), "{from} to {to}");
    }
    for event in [Event::Finger([200, 100]), Event::Finger([230, 100]), Event::Gone] {
        bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
    }
    assert!(matches!(bench.screen.look.page, Page::Recipe(_)), "a short way is a touch");
}

#[test]
fn the_display_goes_dark_in_the_standby() {
    let mut bench = Bench::new();
    bench.run(40_000);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "the machine is on");
    bench.state.function = Function::Standby;
    bench.run(29_000);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "for a while");
    bench.run(1_100);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 0, "dark");
    let place = bench.place(Action::Run(Function::SwitchOn));
    for event in [Event::Finger(place), Event::Gone] {
        bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
    }
    bench.run(100);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "the first touch wakes it");
    bench.press(place);
    assert_eq!(bench.heard, [], "and does nothing else, also with a double one");
    bench.run(700);
    bench.tap(Action::Run(Function::SwitchOn));
    assert_eq!(bench.heard, [Request::Run(Function::SwitchOn)], "the next one does");
    bench.run(31_000);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 0, "dark again");
    bench.state.function = Function::SwitchOn;
    bench.run(20);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "a program wakes it");
    bench.state.function = Function::Standby;
    bench.run(31_000);
    bench.now = bench.now.after(600);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "bright without a link");
}

#[test]
fn stop_does_not_wait_for_the_end_of_the_touch() {
    let mut bench = Bench::new();
    bench.state = State { drink: Drink::new(1), function: Function::Drink, step: Step::Brew, ..ready() };
    bench.run(20);
    let place = bench.place(Action::Act(Act::Stop));
    bench.screen.touch(bench.now, Event::Finger(place), &bench.scene, &mut bench.client);
    bench.run(20);
    assert_eq!(bench.heard, [Request::Act(Act::Stop)], "at once");
    bench.screen.touch(bench.now, Event::Gone, &bench.scene, &mut bench.client);
    bench.run(20);
    assert_eq!(bench.heard.len(), 1, "and once");
}

#[test]
fn tones_tell_what_happens() {
    let mut bench = Bench::new();
    bench.tap(Action::Next);
    assert_eq!(bench.screen.take_tone(&bench.client), Some(Tone::Click), "a touch");
    bench.state = State { function: Function::Drink, ..ready() };
    bench.run(20);
    bench.state.question = Some(Question::Coffee);
    bench.run(20);
    assert_eq!(bench.screen.take_tone(&bench.client), Some(Tone::Attention), "a question");
    bench.state = ready();
    bench.run(20);
    assert_eq!(bench.screen.take_tone(&bench.client), Some(Tone::Done), "the end");
    bench.take(&Setting::Switches(Switches::default()));
    bench.tap(Action::Next);
    assert_eq!(bench.screen.take_tone(&bench.client), None, "turned off");
}

#[test]
fn a_refused_request_is_shown_for_a_while() {
    let mut bench = Bench::new();
    let empty = bench.scene.shapes().len();
    bench.outcome = Outcome::Unready;
    bench.screen.go(Page::Menu);
    bench.run(10);
    bench.tap(Action::Run(Function::SwitchOff));
    assert!(bench.screen.look.failure.is_some() && bench.scene.shapes().len() > empty, "a notice");
    bench.run(5_000);
    assert!(bench.screen.look.failure.is_none(), "it goes by itself");
    bench.tap(Action::Go(Page::Menu));
    bench.tap(Action::Run(Function::SwitchOff));
    bench.tap(Action::Go(Page::Menu));
    assert_eq!((bench.screen.look.page, bench.screen.look.failure), (Page::Drinks, None), "a touch only closes it");
    bench.tap(Action::Go(Page::Menu));
    bench.tap(Action::Run(Function::SwitchOff));
    for touched in [fields(Key::Cold), 0] {
        bench.screen.touch(bench.now, Event::Keys(touched), &bench.scene, &mut bench.client);
    }
    let look = &bench.screen.look;
    assert_eq!((look.deck, look.failure), (Key::Cold.deck(), None), "a key closes it and shows its drinks");
}

#[test]
fn a_menu_goes_back_to_the_drinks() {
    let mut bench = Bench::new();
    bench.tap(Action::Go(Page::Menu));
    bench.run(59_000);
    assert_eq!(bench.screen.look.page, Page::Menu, "still there");
    bench.run(1_100);
    assert_eq!(bench.screen.look.page, Page::Drinks, "after a minute");
    assert_eq!(bench.screen.lit(bench.now, &bench.client), Some(Key::Hot), "the light of its key");
}

#[test]
fn a_name_is_written_with_the_keyboard() {
    let mut bench = Bench::new();
    bench.take(&Setting::User(Profile::default(), User::default()));
    bench.tap(Action::Go(Page::Profiles));
    bench.tap(Action::Go(Page::Letters(Owner::User(Profile::default()))));
    for letter in
        [Letter::Add('\u{d6}'), Letter::Add('z'), Letter::Add('x'), Letter::Erase, Letter::Other, Letter::Add('2')]
    {
        bench.tap(Action::Type(letter));
    }
    bench.tap(Action::Name);
    let name = bench.client.store().user(Profile::default()).map(|user| user.name);
    assert_eq!(name, Name::new("\u{d6}z2"), "the power board has it");
    assert_eq!(bench.screen.look.page, Page::Profiles, "back again");
}

#[test]
fn alarms_take_turns() {
    let mut bench = Bench::new();
    let mut alarms = Alarms::default();
    for alarm in [Alarm::Descale, Alarm::BeansEmpty] {
        alarms.set(alarm, true);
    }
    bench.state.alarms = alarms;
    bench.run(3_000);
    let first = bench.scene.shapes().to_vec();
    bench.run(3_000);
    assert_ne!(first, bench.scene.shapes(), "the other one");
}

#[test]
fn a_lost_finger_does_nothing_any_more() {
    let mut bench = Bench::new();
    let Some(drink) = Drink::new(1) else { return };
    bench.screen.go(Page::Recipe(drink));
    bench.run(750);
    let place = bench.place(Action::Start);
    for (event, name) in [
        (Event::Finger(place), "it is down"),
        (Event::Lost, "nothing was heard for long"),
        (Event::Finger(place), "it moves"),
        (Event::Gone, "the same finger leaves"),
    ] {
        bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
        bench.run(60);
        assert_eq!(bench.heard, [], "{name}");
    }
    bench.run(700);
    bench.tap(Action::Start);
    assert_eq!(bench.heard.len(), 1, "a new touch does");
}

#[test]
fn a_double_tap_does_one_thing() {
    let mut bench = Bench::new();
    let Some((drink, key)) = Drink::new(1).zip(recipe(1)) else { return };
    let brewing = State { drink: Some(drink), function: Function::Drink, step: Step::Grind, ..ready() };
    bench.screen.go(Page::Recipe(drink));
    bench.run(750);
    let place = bench.place(Action::Start);
    bench.press(place);
    bench.state = brewing;
    bench.run(60);
    assert_eq!(bench.scene.action_at(place), Some(Action::Act(Act::Stop)), "Stop is there now");
    bench.press(place);
    assert_eq!(bench.heard, [Request::Brew(Brew::Usual(key))], "the second tap is not meant for it");
    bench.press([60, place[1]]);
    assert_eq!(bench.heard.last(), Some(&Request::Act(Act::Stop)), "one at another place is");
    bench.heard.clear();
    bench.run(700);
    bench.press(place);
    assert_eq!(bench.heard, [Request::Act(Act::Stop)], "and a later one");
    bench.heard.clear();
    bench.run(700);
    // The page changes below a finger that wants to stop.
    bench.state.step = Step::More;
    bench.run(20);
    bench.press([60, place[1]]);
    assert_eq!(bench.heard, [], "more is not meant");
    bench.press([400, place[1]]);
    assert_eq!(bench.heard, [Request::Act(Act::Stop)], "the end always is");
}

#[test]
fn a_second_tap_on_a_tile_starts_nothing() {
    let mut bench = Bench::new();
    let place = [400, 290];
    assert!(matches!(bench.scene.action_at([400, 270]), Some(Action::Go(Page::Recipe(_)))), "a drink is there");
    bench.press([400, 270]);
    assert_eq!(bench.scene.action_at(place), Some(Action::Start), "and then its start");
    bench.press(place);
    assert_eq!(bench.heard, [], "the same finger");
    bench.run(700);
    bench.press(place);
    assert_eq!(bench.heard.len(), 1, "a later one");
}

#[test]
fn a_machine_that_is_off_has_to_be_turned_on_first() {
    let mut bench = Bench::new();
    bench.show(State { function: Function::Standby, ..ready() });
    for function in [Function::Descaling, Function::Filter, Function::Restore] {
        bench.screen.go(Page::Ask(function));
        bench.run(20);
        let offers = |action| bench.scene.offers(action);
        assert!(!offers(Action::Run(function)) && offers(Action::Run(Function::SwitchOn)), "{function:?}");
    }
}

#[test]
fn a_filter_can_be_taken_out() {
    let mut bench = Bench::new();
    bench.screen.go(Page::Ask(Function::Filter));
    bench.run(750);
    bench.tap(Action::Unfit);
    let rest = Switches { has_filter: false, has_tones: true, is_saving: false };
    assert_eq!(bench.heard, [Request::Set(Setting::Switches(rest))], "the other switches stay");
    bench.screen.go(Page::Ask(Function::Filter));
    bench.run(20);
    assert!(!bench.scene.offers(Action::Unfit), "there is none now");
}

#[test]
fn alarms_have_a_key_for_what_the_user_can_tell() {
    let mut bench = Bench::new();
    let confirm = Action::Act(Act::Confirm);
    for (alarm, fault, action) in [
        (Alarm::BrewUnit, 0x0B, Some(confirm)),
        (Alarm::WaterCircuit, 0x15, Some(confirm)),
        (Alarm::Service, 0x40, Some(confirm)),
        (Alarm::Service, 0x41, None),
        (Alarm::BeansEmpty, 0, Some(Action::Filled)),
        (Alarm::Descale, 0, None),
    ] {
        let mut alarms = Alarms::default();
        alarms.set(alarm, true);
        bench.screen.go(Page::Alarms);
        bench.show(State { alarms, fault, ..ready() });
        for own in [confirm, Action::Filled] {
            assert_eq!(bench.scene.offers(own), action == Some(own), "{alarm:?} {fault:#X}: {own:?}");
        }
    }
    bench.screen.go(Page::Alarms);
    let mut alarms = Alarms::default();
    alarms.set(Alarm::BeansEmpty, true);
    bench.show(State { alarms, ..ready() });
    bench.tap(Action::Filled);
    assert_eq!(bench.heard, [Request::Beans(Stock::Enough)], "the power board tells it to the radio module");
}

#[test]
fn a_question_names_what_is_missing() {
    let all = |function, known: &[Alarm], (has_tank, has_container, is_water_low)| {
        let mut alarms = Alarms::default();
        for &alarm in known {
            alarms.set(alarm, true);
        }
        let switches = Fittings { has_container, has_tank, is_water_low, ..Fittings::default() };
        State { alarms, drink: Drink::new(8), function, switches, ..ready() }
    };
    let there = (true, true, false);
    for (question, state, text, is_confirmed) in [
        (Question::Coffee, all(Function::Drink, &[Alarm::Waiting], there), "Bohnen", true),
        (Question::Coffee, all(Function::Drink, &[], there), "Kaffeepulver", true),
        (Question::FillTank, all(Function::Drink, &[], (true, true, true)), "geht es weiter", false),
        (Question::FillTank, all(Function::Descaling, &[], there), "aussp\u{fc}len", true),
        (Question::Refit, all(Function::Descaling, &[], there), "Wasserauslauf", false),
        (Question::Refit, all(Function::Drink, &[], there), "Milchbeh\u{e4}lter", false),
        (Question::Refit, all(Function::Drink, &[], (false, true, false)), "Wassertank", false),
        (Question::Refresh, all(Function::SwitchOn, &[], (true, false, false)), "Satzbeh\u{e4}lter einsetzen", false),
        (Question::Refresh, all(Function::SwitchOn, &[], (true, true, true)), "Wassertank f\u{fc}llen", false),
        (Question::Refresh, all(Function::SwitchOn, &[Alarm::GroundsFull], there), "leeren", false),
    ] {
        let (found, answer) = words::question(question, &state);
        assert!(found.contains(text), "{question:?} in {:?}: {found}", state.function);
        assert_eq!(answer.is_some(), is_confirmed, "{found}");
    }
    let mut bench = Bench::new();
    bench.show(State { question: Some(Question::Refresh), ..all(Function::SwitchOn, &[], (true, true, true)) });
    assert!(bench.scene.offers(Action::Run(Function::SwitchOff)), "nobody has to wait");
}

#[test]
fn new_beans_get_a_name_first_and_are_used() {
    let mut bench = Bench::new();
    let place = Place::default();
    bench.screen.go(Page::Beans);
    bench.run(20);
    let open = Action::Go(Page::Letters(Owner::Beans(place)));
    bench.tap(open);
    bench.tap(Action::Back);
    assert_eq!((bench.screen.look.page, bench.heard.len()), (Page::Beans, 0), "nothing without a name");
    bench.tap(open);
    bench.tap(Action::Type(Letter::Add('A')));
    bench.tap(Action::Name);
    let active = |own: &Bench| own.client.store().choices()?.beans;
    assert_eq!((bench.screen.look.page, active(&bench)), (Page::Blend(place), Some(place)), "they are active");
    bench.tap(Action::Delete(place));
    assert_eq!(bench.heard.last(), Some(&Request::Set(Setting::Beans(place, Beans::default()))), "the place is free");
    assert_eq!(bench.screen.look.page, Page::Beans, "back to the choice");
}

#[test]
fn the_drinks_stay_where_they_were_left() {
    let mut bench = Bench::new();
    bench.tap(Action::Next);
    bench.tap(Action::Next);
    let Some(action) = bench.scene.action_at([80, 100]) else { return };
    bench.tap(action);
    bench.tap(Action::Back);
    assert_eq!((bench.screen.look.page, bench.screen.look.sheet), (Page::Drinks, 2), "the same part");
    for touched in [fields(Key::Cold), 0] {
        bench.screen.touch(bench.now, Event::Keys(touched), &bench.scene, &mut bench.client);
    }
    assert_eq!(bench.screen.look.sheet, 0, "a key begins anew");
}

#[test]
fn ground_coffee_has_to_be_filled_in() {
    let mut bench = Bench::new();
    let Some(drink) = Drink::new(1) else { return };
    bench.screen.go(Page::Recipe(drink));
    bench.run(750);
    let before = bench.scene.shapes().len();
    for _ in 0..4_u8 {
        bench.tap(Action::Change(Value::Strength, Way::Less));
    }
    assert!(bench.scene.shapes().len() > before.strict_add(10), "the start tells it");
    bench.check("ground coffee");
    bench.tap(Action::Start);
    let strengths = bench
        .heard
        .iter()
        .map(|request| if let &Request::Brew(Brew::Own(order)) = request { Some(order.recipe.strength) } else { None });
    assert_eq!(strengths.collect::<Vec<_>>(), [Some(Strength::NoBeans)], "without beans");
}

#[test]
fn a_key_has_two_fields_and_does_its_work_once() {
    let mut bench = Bench::new();
    let mut touch = |fields: u8| {
        bench.screen.touch(bench.now, Event::Keys(fields), &bench.scene, &mut bench.client);
        (bench.screen.look.deck, bench.screen.take_tone(&bench.client).is_some())
    };
    let (hot, cold, to_go) = (Key::Hot.deck(), Key::Cold.deck(), Key::ToGo.deck());
    assert_eq!(touch(0x50), (hot, false), "two keys at once tell nothing");
    assert_eq!(touch(0x10), (cold, true), "one of them is left");
    assert_eq!(touch(0x40), (cold, false), "the finger slips to the next one");
    assert_eq!(touch(0), (cold, false), "released");
    assert_eq!(touch(0x40), (to_go, true), "and touched again");
    assert_eq!(touch(0), (to_go, false), "released");
    assert_eq!(touch(0x88), (None, true), "both fields of the favourites");
}
