//! Tests of the pages with a power board that is played.

use crate::{
    action::{Action, Chore, Filter, Key, Letter, Owner, Page, Value, Way},
    client::Client,
    draw::{
        face::Face,
        scene::{Area, Scene, Shape},
    },
    input::touch::Event,
    screen::{Look, Screen, Served},
    tone::Tone,
    topic::Topic,
    words,
};
use alloc::{boxed::Box, format, vec::Vec};
use core::iter;
use ecam_display::exchange::Message;
use ecam_messages::{
    drink::Drink,
    name::Name,
    recipe::{Key as Recipe, Order, Profile, Size, Strength, Tea},
    request::{ANSWER, Act, Brew, Greeting, Outcome, Request, STATE, Stock, VALUES, VERSION},
    setting::{Beans, Choices, Comfort, Favourites, Language, Level, Place, RECIPES, Radio, Setting, Switches, User},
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
        assert!(shapes.len() < 600 && !self.scene.is_full(), "{name} has {} shapes", shapes.len());
        for shape in shapes {
            let area = match *shape {
                Shape::Fill(area, _) => area,
                #[cfg(feature = "surface")]
                Shape::Glow(_, area) => area,
                Shape::Mask(place, glyph, _) => {
                    assert!(
                        [Face::Small, Face::Text].iter().all(|face| face.character('\u{2026}') != Some(glyph)),
                        "{name} has a text without room at {place:?}"
                    );
                    Area::new(place, glyph.size().map(u16::from))
                },
                #[cfg(feature = "surface")]
                _ => {
                    assert_eq!(Some(shape), None, "{name} has no part of the flash");
                    Area::ALL
                },
            };
            let end = [area.x.strict_add(area.width), area.y.strict_add(area.height)];
            assert!(end[0] <= 480 && end[1] <= 320, "{name}: {shape:?}");
        }
    }

    /// Show a page.
    fn go(&mut self, page: Page) {
        self.screen.go(self.now, page);
        self.screen.touched = self.now;
    }

    /// Open the menu by the quick settings.
    fn menu(&mut self) {
        self.tap(Action::Go(Page::Panel));
        self.tap(Action::Go(Page::Menu));
    }

    /// Create a machine with all settings.
    fn new() -> Self {
        let now = Millis::new(1_000);
        let (mut client, screen) = (Client::new([1, 2, 3]), Screen::new(now));
        client.take_panel(true);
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
        bench.run(210);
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

    /// Choose a language.
    fn speak(&mut self, language: Language) {
        let comfort = Comfort { language, ..Comfort::default() };
        self.take(&Setting::Choices(Choices { comfort, ..Choices::default() }));
    }

    /// Move a finger over the display, and wait until the page rests.
    fn swipe(&mut self, from: [u16; 2], to: [u16; 2]) {
        for event in [Event::Finger(from), Event::Finger(to), Event::Gone] {
            self.screen.touch(self.now, event, &self.scene, &mut self.client);
            self.run(20);
        }
        self.run(1_500);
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
/// Get a ready machine.
fn ready() -> State {
    let measures = Measures { coffee: 1_000, milk: 1_200, water: 500, voltage: 230, ..Measures::default() };
    let switches = Fittings { has_container: true, has_tank: true, ..Fittings::default() };
    State { function: Function::Ready, measures, switches, ..State::default() }
}

/// Create a message.
fn message(kind: u8, tag: u8, content: &[u8]) -> Message { Message::new(kind, tag, content).unwrap_or(Message::NONE) }

/// Get the recipe of a drink in its medium size.
fn recipe(number: u8) -> Option<Recipe> {
    Drink::new(number).map(|drink| Recipe { drink, profile: Profile::default(), size: Size::Medium })
}

#[test]
fn each_page_fits() {
    for language in [Language::German, Language::English] {
        let mut bench = Bench::new();
        bench.speak(language);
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
            Page::Chore(Chore::Grounds),
            Page::Chore(Chore::Tank),
            Page::Letters(Owner::User(Profile::default())),
            Page::Menu,
            Page::Panel,
            Page::Settings,
            #[cfg(feature = "surface")]
            Page::Sounds,
            #[cfg(feature = "surface")]
            Page::Test(place),
        ]
        .into_iter()
        .chain(Topic::ALL.iter().copied().map(Page::Topic))
        .chain(programs.map(Page::Ask))
        .chain(Drink::all().flat_map(|drink| [Page::Recipe(drink), Page::Amounts(drink)]));
        for page in pages {
            bench.go(page);
            bench.screen.prepare(&bench.client);
            bench.run(210);
            for part in 0..6_u8 {
                bench.check(&format!("{page:?}, part {part}"));
                bench.swipe([240, 300], [240, 40]);
            }
        }
        for key in [Key::Cold, Key::Favourites, Key::Hot, Key::ToGo] {
            bench.screen.touch(bench.now, Event::Key(key), &bench.scene, &mut bench.client);
            bench.run(300);
            for part in 0..3_u8 {
                bench.check(&format!("{key:?}, part {part}"));
                bench.swipe([300, 100], [100, 100]);
            }
        }
    }
}

#[test]
fn each_view_of_the_information_fits() {
    let usual = ready();
    let fittings = usual.switches;
    let states = [
        usual,
        State { measures: Measures { heater: 100, left: 860, losses: [u16::MAX; 2], ..usual.measures }, ..usual },
        State { switches: Fittings { has_tank: false, ..fittings }, ..usual },
        State { switches: Fittings { has_container: false, ..fittings }, ..usual },
        State { measures: Measures { left: 300, ..usual.measures }, ..usual },
        State { switches: Fittings { is_water_low: true, ..fittings }, ..usual },
        State { switches: Fittings { is_tank_full: true, ..fittings }, ..usual },
    ];
    for language in [Language::German, Language::English] {
        let mut bench = Bench::new();
        bench.speak(language);
        // A long name gets an ellipsis.
        bench.take(&Setting::User(Profile::default(), User::default()));
        bench.go(Page::Information);
        for (number, state) in states.into_iter().enumerate() {
            if number == 1 {
                for (first, count) in [(20, 3), (30, 1), (1_002, 3)] {
                    bench.send(first, [100; 3].get(..count).unwrap_or_default());
                }
                for (first, count) in
                    [(1_007, 1), (1_010, 5), (2_000, 4), (4_000, 4), (7_026, 2), (8_003, 1), (8_005, 1)]
                {
                    bench.send(first, [99_999; 5].get(..count).unwrap_or_default());
                }
                bench.send(8_000, &[9_999_999, 9_999_999, 5_999_999]);
                bench.send(1_003, &[9_999_999]);
                bench.send(8_004, &[9_999_999]);
            }
            bench.show(state);
            for part in 0_i32..6_i32 {
                assert_eq!(bench.screen.look.at, part.strict_mul(480), "a swipe shows the next view");
                bench.check(&format!("{language:?}, state {number}, view {part}"));
                // Two views are seen while the page moves.
                for event in [Event::Finger([300, 150]), Event::Finger([150, 150]), Event::Gone] {
                    bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
                    bench.run(20);
                    assert!(!bench.scene.is_full(), "{language:?}, state {number}, behind view {part}");
                }
                bench.run(1_500);
            }
            assert_eq!(bench.screen.look.at, 2_400_i32, "it stays at the last one");
            for _ in 0..5_u8 {
                bench.swipe([150, 150], [300, 150]);
            }
        }
    }
}

#[test]
fn a_drink_that_is_ready_stays_ready() {
    let mut bench = Bench::new();
    let making = State { drink: Drink::new(1), function: Function::Drink, step: Step::Brew, ..ready() };
    bench.show(making);
    assert!(!bench.screen.look.served.is_ready() && bench.scene.action_at([60, 280]).is_some(), "it can be stopped");
    bench.show(State { step: Step::Finish, ..making });
    assert!(!bench.screen.look.served.is_ready(), "the milk can still follow");
    bench.show(State { step: Step::More, ..making });
    assert!(bench.screen.look.served.is_ready() && bench.scene.action_at([60, 280]).is_some(), "it can be closed");
    bench.show(State { step: Step::Finish, ..making });
    assert!(
        bench.screen.look.served.is_ready() && bench.scene.action_at([60, 280]).is_none(),
        "nothing can be stopped"
    );
    bench.show(State { step: Step::More, ..making });
    bench.show(making);
    assert!(!bench.screen.look.served.is_ready(), "more of it flows");
}

#[test]
fn a_drink_is_ready_after_its_last_part() {
    let mut bench = Bench::new();
    let _first = bench.screen.take_tone(&bench.client);
    // Coffee first, then milk.
    let ordered = [60, 280, 0];
    let coffee = Measures { coffee: 60, milk: 0, ordered, ..ready().measures };
    let making = State { drink: Drink::new(11), function: Function::Drink, measures: coffee, ..ready() };
    bench.show(State { step: Step::More, ..making });
    assert_eq!(bench.screen.look.served, Served::No, "the milk follows");
    assert_eq!(bench.screen.take_tone(&bench.client), None, "without a tone");
    let _plus = bench.place(Action::Act(Act::More));
    let _stop = bench.place(Action::Act(Act::Stop));
    bench.show(State { step: Step::Finish, ..making });
    assert_eq!(bench.screen.look.served, Served::No, "also while the grounds are thrown out");
    for (milk, served) in [(100, Served::No), (279, Served::Milk)] {
        let measures = Measures { milk, ..coffee };
        bench.show(State { measures, step: Step::Milk, ..making });
        assert_eq!(bench.screen.look.served, Served::No, "it flows");
        bench.show(State { measures, step: Step::Finish, ..making });
        assert_eq!(bench.screen.look.served, served, "milk of {milk} tenths");
    }
}

#[test]
fn the_rings_lead_to_their_care_and_back() {
    for goal in [
        Page::Ask(Function::Descaling),
        Page::Ask(Function::Filter),
        Page::Chore(Chore::Grounds),
        Page::Chore(Chore::Tank),
    ] {
        let mut bench = Bench::new();
        bench.go(Page::Information);
        bench.run(1_000);
        bench.tap(Action::Go(goal));
        assert_eq!(bench.screen.look.page, goal, "its page");
        bench.tap(Action::Back);
        assert_eq!(bench.screen.look.page, Page::Information, "{goal:?}");
        bench.tap(Action::Back);
        assert_eq!(bench.screen.look.page, Page::Menu, "{goal:?}");
    }
    let mut bench = Bench::new();
    let usual = ready();
    let missing = Fittings { has_container: false, has_tank: false, ..usual.switches };
    bench.show(State { switches: missing, ..usual });
    for chore in [Chore::Grounds, Chore::Tank] {
        bench.go(Page::Chore(chore));
        bench.run(1_000);
        bench.check("what has to be inserted");
    }
    bench.show(usual);
    bench.go(Page::Care);
    bench.run(1_000);
    bench.tap(Action::Go(Page::Ask(Function::Descaling)));
    bench.tap(Action::Back);
    assert_eq!(bench.screen.look.page, Page::Care, "a program of the care goes back there");
}

#[test]
fn each_state_fits() {
    for language in [Language::German, Language::English] {
        let mut bench = Bench::new();
        bench.speak(language);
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
                    bench.run(210);
                    bench.check(&format!("{function:?} asks {question:?}"));
                }
                for (step, progress) in steps.into_iter().zip((0..).step_by(7)) {
                    bench.state = State { drink, function, progress, step, ..ready() };
                    bench.run(210);
                    bench.check(&format!("{function:?} does {step:?}"));
                }
            }
        }
    }
}

#[test]
fn each_alarm_is_told() {
    for language in [Language::German, Language::English] {
        let mut bench = Bench::new();
        bench.speak(language);
        for number in 0..32_u32 {
            let alarms = Alarms::from_bytes(1_u32.wrapping_shl(number).to_le_bytes());
            bench.state = State { alarms, ..ready() };
            bench.go(Page::Drinks);
            bench.run(210);
            bench.check(&format!("alarm {number}"));
            let is_told = bench.scene.offers(Action::Go(Page::Alarms));
            let is_known = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 14, 15, 19, 20, 26, 29].contains(&number);
            assert_eq!(is_told, is_known, "alarm {number}");
            bench.go(Page::Alarms);
            for fault in [0, 1, 2, 7, 0x15, 0x17, 0x29, 0x2A, 0x40, 0x41, 0xFF] {
                bench.state.fault = fault;
                bench.run(210);
                bench.check(&format!("alarm {number} in words"));
            }
        }
    }
}

#[test]
fn a_drink_starts_as_it_is_or_with_changes() {
    let mut bench = Bench::new();
    let Some((key, drink)) = recipe(8).zip(Drink::new(8)) else { return };
    bench.swipe([300, 100], [200, 100]);
    bench.tap(Action::Go(Page::Recipe(drink)));
    bench.tap(Action::Start);
    assert_eq!(bench.heard, [Request::Brew(Brew::Usual(key))], "the recipe of the power board");
    bench.heard.clear();
    bench.tap(Action::Change(Value::Strength, Way::More));
    bench.tap(Action::Go(Page::Amounts(drink)));
    for (value, way) in [(Value::Coffee, Way::More), (Value::Extra, Way::Less)] {
        bench.tap(Action::Change(value, way));
    }
    bench.tap(Action::Back);
    bench.tap(Action::Start);
    let changed = Order::from_bytes([8, 1 | 5_u8.wrapping_shl(2), 70, 40]);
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
fn a_changed_recipe_goes_back_after_a_question() {
    let mut bench = Bench::new();
    let Some((key, changed)) = recipe(8).zip(Order::from_bytes([8, 1 | 4_u8.wrapping_shl(2), 70, 40])) else { return };
    bench.go(Page::Changes);
    bench.run(750);
    bench.check("no change");
    bench.send(RECIPES, &[0, u32::from_le_bytes(changed.bytes())]);
    bench.run(60);
    bench.tap(Action::Go(Page::Revert(key)));
    bench.check("the question");
    assert_eq!(bench.heard, [], "only asked");
    bench.tap(Action::Revert(key));
    assert_eq!(bench.heard, [Request::Keep(Brew::Usual(key))], "the recipe of the firmware");
    assert_eq!(bench.screen.look.page, Page::Changes, "back to the list");
}

#[test]
fn a_tea_is_chosen_by_its_name() {
    let mut bench = Bench::new();
    let Some((_, drink)) = recipe(18).zip(Drink::new(18)) else { return };
    bench.go(Page::Recipe(drink));
    bench.run(750);
    bench.tap(Action::Go(Page::Teas(drink)));
    bench.check("the kinds of tea");
    bench.tap(Action::Tea(Tea::Black));
    assert!(!bench.screen.look.is_edited, "it is black without a choice");
    bench.tap(Action::Go(Page::Teas(drink)));
    bench.tap(Action::Tea(Tea::Green));
    assert_eq!(bench.screen.look.page, Page::Recipe(drink), "back to the recipe");
    assert!(bench.screen.look.is_edited, "another one is a change");
    bench.tap(Action::Start);
    let changed = Order::from_bytes([18, 1, 0, 30]);
    assert!(changed.is_some(), "150 ml with 78 degrees");
    assert_eq!(bench.heard, changed.map(|own| Request::Brew(Brew::Own(own))).as_slice(), "the chosen tea");
}

#[test]
fn a_gesture_from_an_edge_goes_back_home_or_to_the_panel() {
    let mut bench = Bench::new();
    for (page, from, to, expected) in [
        (Page::Settings, [5, 160], [120, 160], Page::Menu),
        (Page::Settings, [475, 160], [360, 160], Page::Menu),
        (Page::Settings, [240, 315], [240, 200], Page::Drinks),
        (Page::Settings, [240, 4], [240, 120], Page::Panel),
        (Page::Settings, [100, 160], [300, 160], Page::Settings),
        (Page::Settings, [5, 160], [30, 160], Page::Settings),
        (Page::Drinks, [240, 4], [240, 120], Page::Panel),
        (Page::Drinks, [240, 315], [240, 200], Page::Drinks),
    ] {
        bench.go(page);
        bench.run(750);
        for event in [Event::Finger(from), Event::Finger(to)] {
            bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
            bench.run(400);
        }
        assert_eq!(bench.screen.look.page, page, "not before the finger has gone");
        bench.screen.touch(bench.now, Event::Gone, &bench.scene, &mut bench.client);
        bench.run(400);
        assert_eq!(bench.screen.look.page, expected, "{page:?} from {from:?} to {to:?}");
    }
    assert!(bench.heard.is_empty(), "a gesture touches nothing else: {:?}", bench.heard);
}

#[test]
fn a_finger_takes_the_knob_of_a_setting_along() {
    let mut bench = Bench::new();
    bench.go(Page::Panel);
    bench.run(750);
    let [from, to] = [0, 7].map(|number| bench.place(Action::Pick(Topic::Brightness, number)));
    bench.swipe(from, to);
    assert_eq!(Topic::Brightness.chosen(bench.client.store()), Some(7), "the place where it has left");
    assert_eq!(bench.screen.look.page, Page::Panel, "no way back");
}

#[test]
fn a_gesture_does_nothing_while_the_machine_works() {
    let mut bench = Bench::new();
    let step = Step::Brew;
    bench.show(State { drink: Drink::new(1), function: Function::Drink, step, ..ready() });
    for (from, to) in [([5, 160], [200, 160]), ([240, 4], [240, 200]), ([240, 315], [240, 100])] {
        bench.swipe(from, to);
        assert_eq!(bench.screen.look.page, Page::Drinks, "{from:?}");
    }
    assert!(bench.heard.is_empty(), "nothing is asked for");
}

#[test]
fn a_long_touch_makes_a_favourite() {
    let mut bench = Bench::new();
    let Some(Action::Go(Page::Recipe(drink))) = bench.scene.action_at([240, 150]) else { return };
    let is_one = |own: &Bench| own.client.store().user(Profile::default()).map(|user| user.favourites.contains(drink));
    let before = is_one(&bench);
    bench.screen.touch(bench.now, Event::Finger([240, 150]), &bench.scene, &mut bench.client);
    bench.run(600);
    assert_eq!(is_one(&bench), before, "not yet");
    bench.run(300);
    assert_eq!(is_one(&bench), before.map(|own| !own), "now it has changed");
    bench.run(2_000);
    bench.screen.touch(bench.now, Event::Gone, &bench.scene, &mut bench.client);
    bench.run(100);
    assert_eq!(bench.heard.len(), 1, "only once");
    assert_eq!(bench.screen.look.page, Page::Drinks, "the recipe stays closed");
}

#[test]
fn a_change_goes_on_while_it_is_touched() {
    let mut bench = Bench::new();
    let beans = Place::default();
    bench.take(&Setting::Beans(beans, Beans { name: Name::new("A").unwrap_or_default(), ..Beans::default() }));
    bench.go(Page::Blend(beans));
    bench.run(750);
    let place = bench.place(Action::Change(Value::Dial(beans), Way::More));
    bench.screen.touch(bench.now, Event::Finger(place), &bench.scene, &mut bench.client);
    bench.run(400);
    let dial = |own: &Bench| own.client.store().beans(beans).map(|known| known.dial.get());
    assert_eq!(dial(&bench), Some(1), "one step");
    bench.run(3_000);
    assert_eq!(dial(&bench), Some(7), "up to the last one");
    bench.screen.touch(bench.now, Event::Gone, &bench.scene, &mut bench.client);
    let count = bench.heard.len();
    bench.run(1_000);
    assert_eq!(bench.heard.len(), count, "nothing after the touch");
}

#[test]
fn a_swipe_turns_the_page_and_does_nothing_else() {
    let mut bench = Bench::new();
    bench.screen.touch(bench.now, Event::Key(Key::Hot), &bench.scene, &mut bench.client);
    bench.run(20);
    for (from, to, expected) in [
        (300, 200, 480_i32),
        (300, 200, 960_i32),
        (300, 200, 960_i32),
        (200, 300, 480_i32),
        (200, 300, 0_i32),
        (200, 300, 0_i32),
    ] {
        bench.swipe([from, 100], [to, 100]);
        assert_eq!((bench.screen.look.page, bench.screen.look.at), (Page::Drinks, expected), "{from} to {to}");
    }
    bench.press([240, 100]);
    assert!(matches!(bench.screen.look.page, Page::Recipe(_)), "a touch");
}

#[test]
fn a_finger_moves_the_slider_of_a_recipe() {
    let mut bench = Bench::new();
    let Some(drink) = Drink::new(8) else { return };
    bench.go(Page::Recipe(drink));
    bench.run(750);
    bench.go(Page::Amounts(drink));
    bench.run(750);
    let [x, y] = bench.place(Action::Change(Value::Coffee, Way::More));
    let coffee = |own: &Bench| own.screen.look.order.map(|order| order.recipe.coffee);
    bench.press([x, y]);
    bench.run(700);
    assert_eq!(coffee(&bench), Some(70), "a touch is one step");
    bench.swipe([x, y], [x.strict_add(60), y]);
    assert!(coffee(&bench).is_some_and(|own| own > 90 && own.is_multiple_of(5)), "{:?}", coffee(&bench));
    bench.swipe([x, y], [0, y]);
    assert_eq!(coffee(&bench), Some(20), "down to the least");
    let strength = |own: &Bench| own.screen.look.order.map(|order| order.recipe.strength);
    assert_eq!(strength(&bench), Some(Strength::VeryMild), "with less beans");
    bench.swipe([20, y], [460, y]);
    assert_eq!(strength(&bench), Some(Strength::VeryStrong), "and more for more coffee");
    assert!(bench.screen.look.is_edited && bench.heard.is_empty(), "only on the page");
}

#[test]
fn each_setting_can_be_chosen() {
    let mut bench = Bench::new();
    for &topic in Topic::ALL {
        for number in (0..topic.count()).rev() {
            bench.go(Page::Topic(topic));
            bench.run(750);
            bench.tap(Action::Pick(topic, number));
            assert_eq!(topic.chosen(bench.client.store()), Some(number), "{topic:?}");
        }
    }
}

#[test]
fn a_second_press_of_a_key_shows_all_drinks() {
    let mut bench = Bench::new();
    for (key, filter, lit) in [
        (Key::Cold, Key::Cold.filter(), Some(Key::Cold)),
        (Key::Cold, Filter::All, None),
        (Key::Cold, Key::Cold.filter(), Some(Key::Cold)),
        (Key::Favourites, Filter::Favourites, Some(Key::Favourites)),
        (Key::Favourites, Filter::All, None),
    ] {
        bench.screen.touch(bench.now, Event::Key(key), &bench.scene, &mut bench.client);
        bench.run(100);
        assert_eq!((bench.screen.look.filter, bench.screen.lit(bench.now, &bench.client)), (filter, lit), "{key:?}");
    }
}

#[test]
fn the_display_goes_dark_in_the_standby() {
    let mut bench = Bench::new();
    bench.run(40_000);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "the machine is on");
    bench.state.function = Function::Standby;
    bench.run(14_000);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "for a while");
    bench.run(1_100);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 0, "dark");
    assert!(!bench.scene.offers(Action::Run(Function::SwitchOn)), "the machine has its own key");
    let place = bench.place(Action::Go(Page::Panel));
    for event in [Event::Finger(place), Event::Gone] {
        bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
    }
    bench.run(100);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "the first touch wakes it");
    bench.press(place);
    assert_eq!(bench.screen.look.page, Page::Drinks, "and does nothing else, also with a double one");
    bench.run(700);
    bench.tap(Action::Go(Page::Panel));
    assert_eq!(bench.screen.look.page, Page::Panel, "the next one does");
    bench.run(16_000);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 0, "dark again");
    bench.state.function = Function::SwitchOn;
    bench.run(20);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 100, "a program wakes it");
    bench.state.function = Function::Standby;
    bench.run(16_000);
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
    let _first = bench.screen.take_tone(&bench.client);
    let usual = ready();
    let making = State { function: Function::Drink, ..usual };
    let open = State { switches: Fittings::default(), ..usual };
    let mut alarms = Alarms::default();
    alarms.set(Alarm::WaterCircuit, true);
    for (state, tone) in [
        (making, None),
        (State { question: Some(Question::Coffee), ..making }, Some(Tone::Question)),
        (State { step: Step::More, ..making }, Some(Tone::Done)),
        (usual, None),
        (making, None),
        (usual, Some(Tone::Done)),
        (State { function: Function::SwitchOff, ..usual }, Some(Tone::Off)),
        (State { function: Function::SwitchOn, ..usual }, Some(Tone::On)),
        (usual, Some(Tone::Ready)),
        (open, Some(Tone::TakeOut)),
        (usual, Some(Tone::PutIn)),
        (State { alarms, ..usual }, Some(Tone::Alarm)),
    ] {
        bench.state = state;
        bench.run(20);
        assert_eq!(bench.screen.take_tone(&bench.client).map(|own| own.tone), tone, "{state:?}");
    }
    bench.run(700);
    bench.menu();
    assert_eq!(bench.screen.take_tone(&bench.client).map(|own| own.tone), Some(Tone::Click), "a touch");
    bench.take(&Setting::Switches(Switches::default()));
    bench.tap(Action::Back);
    assert_eq!(bench.screen.take_tone(&bench.client), None, "turned off");
    bench.show(usual);
    bench.show(State { alarms, ..usual });
    let alarm = bench.screen.take_tone(&bench.client);
    assert_eq!(alarm.map(|own| (own.tone, own.is_soft)), Some((Tone::Alarm, false)), "an alarm is always loud");
    #[cfg(feature = "surface")]
    {
        bench.go(Page::Sounds);
        bench.run(700);
        bench.tap(Action::Play(Tone::Ready));
        assert_eq!(bench.screen.take_tone(&bench.client).map(|own| own.tone), Some(Tone::Ready), "tried by the user");
    }
}

#[test]
fn a_refused_request_is_shown_for_a_while() {
    let mut bench = Bench::new();
    let empty = bench.scene.shapes().len();
    bench.outcome = Outcome::Unready;
    bench.go(Page::Menu);
    bench.run(10);
    bench.tap(Action::Run(Function::SwitchOff));
    assert!(bench.screen.look.failure.is_some() && bench.scene.shapes().len() > empty, "a notice");
    bench.run(5_000);
    assert!(bench.screen.look.failure.is_none(), "it goes by itself");
    bench.menu();
    bench.tap(Action::Run(Function::SwitchOff));
    bench.tap(Action::Go(Page::Panel));
    assert_eq!((bench.screen.look.page, bench.screen.look.failure), (Page::Drinks, None), "a touch only closes it");
    bench.menu();
    bench.tap(Action::Run(Function::SwitchOff));
    bench.screen.touch(bench.now, Event::Key(Key::Cold), &bench.scene, &mut bench.client);
    let look = &bench.screen.look;
    assert_eq!((look.filter, look.failure), (Key::Cold.filter(), None), "a key closes it and shows its drinks");
}

#[test]
fn a_menu_goes_back_to_the_drinks() {
    let mut bench = Bench::new();
    bench.screen.touch(bench.now, Event::Key(Key::Hot), &bench.scene, &mut bench.client);
    bench.run(20);
    bench.menu();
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
    bench.go(Page::Recipe(drink));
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
    bench.go(Page::Recipe(drink));
    bench.run(750);
    let place = bench.place(Action::Start);
    bench.press(place);
    bench.state = brewing;
    bench.run(60);
    assert_eq!(bench.scene.action_at(place), Some(Action::Act(Act::Stop)), "Stop is there now");
    bench.press(place);
    assert_eq!(bench.heard, [Request::Brew(Brew::Usual(key))], "the second tap is not meant for it");
    bench.press([150, place[1]]);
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
    bench.press([150, place[1]]);
    assert_eq!(bench.heard, [], "more is not meant");
    bench.press([60, place[1]]);
    assert_eq!(bench.heard, [Request::Act(Act::Stop)], "the end always is");
}

#[test]
#[cfg(feature = "surface")]
fn gestures_take_the_place_of_keys() {
    let mut bench = Bench::new();
    let is_single = bench.screen.look.is_single;
    bench.swipe([240, 316], [240, 200]);
    assert_eq!(bench.screen.look.is_single, is_single, "without pictures there is one view");
    bench.swipe([240, 4], [240, 120]);
    assert_eq!(bench.screen.look.page, Page::Panel, "from above");
    bench.tap(Action::Go(Page::Menu));
    bench.tap(Action::Go(Page::Settings));
    for (from, page) in [([4, 160], Page::Menu), ([476, 160], Page::Drinks)] {
        bench.swipe(from, [240, 160]);
        assert_eq!(bench.screen.look.page, page, "the page before");
    }
    bench.menu();
    assert_eq!(bench.scene.action_at([30, 30]), Some(Action::Back), "a touch of the title");
    bench.check("a page without a back key");
}

#[test]
fn the_menu_is_found_in_the_standby() {
    for language in [Language::German, Language::English] {
        let mut bench = Bench::new();
        bench.speak(language);
        bench.show(State { function: Function::Standby, ..ready() });
        bench.check("the standby");
        let own = Action::Go(Page::Panel);
        for place in [[240, 0], [240, 51], [30, 26], [450, 26]] {
            assert_eq!(bench.scene.action_at(place), Some(own), "the hint at {place:?}");
        }
        bench.swipe([240, 4], [240, 120]);
        assert_eq!(bench.screen.look.page, Page::Panel, "from above");
        bench.check("the quick settings in the standby");
        assert!(!bench.scene.offers(Action::Run(Function::SwitchOff)), "it is off");
        assert!(bench.scene.offers(Action::Go(Page::Settings)), "a way to the settings");
        bench.tap(Action::Go(Page::Menu));
        for page in [Page::Care, Page::Settings, Page::Profiles, Page::Beans, Page::Information] {
            assert!(bench.scene.offers(Action::Go(page)), "{page:?}");
        }
        bench.swipe([240, 315], [240, 200]);
        assert_eq!(bench.screen.look.page, Page::Drinks, "from below the standby");
        bench.tap(own);
        assert_eq!(bench.screen.look.page, Page::Panel, "a touch of the hint");
        bench.swipe([5, 20], [120, 20]);
        assert_eq!(bench.screen.look.page, Page::Drinks, "from the side");
        for from in [5, 470] {
            bench.swipe([from, 160], [240, 160]);
            assert_eq!(bench.screen.look.page, Page::Drinks, "nothing beside it");
        }
        assert!(bench.heard.is_empty(), "nothing is asked for: {:?}", bench.heard);
    }
}

#[test]
fn the_brightness_of_the_standby_is_changed_while_it_is_off() {
    let mut bench = Bench::new();
    bench.show(State { function: Function::Standby, ..ready() });
    bench.go(Page::Panel);
    bench.run(750);
    let places = [1, 7, 0].map(|number| bench.place(Action::Pick(Topic::Dim, number)));
    assert!(places.is_sorted(), "that of the day is the brightest: {places:?}");
    bench.press(places[0]);
    bench.run(100);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 10, "seen at once");
    bench.show(ready());
    assert!(bench.scene.offers(Action::Pick(Topic::Brightness, 0)), "that of the day");
    assert!(bench.scene.offers(Action::Run(Function::SwitchOff)), "the key");
}

/// Tell the display a tile with the longest texts.
#[cfg(feature = "surface")]
fn tell_tile(bench: &mut Bench, place: u8) {
    let mut content = Vec::from([0xF6, 2, place, 1, 1, 0]);
    for length in [24_u8, 16, 8] {
        content.push(length);
        content.extend(iter::repeat_n(b'i', length.into()));
    }
    let _has_changed = bench.client.receive(bench.now, &message(7, 9, &content));
}

/// Tell the display that Home Assistant is there.
#[cfg(feature = "surface")]
fn tell_look(bench: &mut Bench) {
    let _has_changed = bench.client.receive(bench.now, &message(7, 9, &[0xF6, 1, 0, 1, 0xCE, 1, 4, 31, 12]));
}

#[test]
#[cfg(feature = "surface")]
fn a_swipe_shows_more_tiles() {
    use ecam_talk::tile::{COUNT, Place as Spot};

    /// Get the first of the places that are shown.
    fn first(bench: &Bench) -> Option<u8> {
        let shown = |own: &Spot| bench.scene.offers(Action::Press(*own));
        (0..COUNT).filter_map(Spot::new).find(shown).map(Spot::get)
    }

    let mut bench = Bench::new();
    bench.show(State { function: Function::Standby, ..ready() });
    tell_tile(&mut bench, 0);
    tell_look(&mut bench);
    bench.run(20);
    bench.swipe([300, 150], [100, 150]);
    assert_eq!((first(&bench), bench.screen.look.at), (Some(0), 0_i32), "a single page stays");
    tell_tile(&mut bench, 17);
    bench.swipe([300, 150], [100, 150]);
    assert_eq!((first(&bench), bench.screen.look.at), (Some(17), 480_i32), "an empty page is left out");
    for place in 0..COUNT {
        tell_tile(&mut bench, place);
    }
    tell_look(&mut bench);
    bench.run(20);
    assert_eq!(first(&bench), Some(3), "all of them");
    bench.check("the second page");
    bench.swipe([5, 150], [200, 150]);
    assert_eq!(first(&bench), Some(0), "also from the edge");
    for (from, to, expected) in [(300, 100, 3), (300, 100, 9), (300, 100, 15), (300, 100, 15), (100, 300, 9)] {
        bench.swipe([from, 150], [to, 150]);
        assert_eq!(first(&bench), Some(expected), "from {from} to {to}");
    }
    assert!(bench.heard.is_empty(), "nothing was switched");
    tell_look(&mut bench);
    bench.state.alarms.set(Alarm::Descale, true);
    bench.run(200);
    for event in [[300, 150], [240, 150], [180, 150], [60, 150]] {
        bench.screen.touch(bench.now, Event::Finger(event), &bench.scene, &mut bench.client);
        bench.run(20);
        let count = bench.scene.shapes().len();
        assert!(count < 512, "{count} shapes at {event:?}");
    }
    bench.screen.touch(bench.now, Event::Gone, &bench.scene, &mut bench.client);
    bench.run(16_000);
    assert_eq!(bench.screen.brightness(bench.now, &bench.client), 0, "dark");
    tell_look(&mut bench);
    bench.run(20);
    bench.press([240, 150]);
    assert_eq!(first(&bench), Some(0), "it begins with the first page");
}

#[test]
#[cfg(feature = "surface")]
fn the_standby_begins_at_its_first_page() {
    let mut bench = Bench::new();
    bench.swipe([300, 100], [100, 100]);
    assert!(bench.screen.look.at > 0_i32, "other drinks");
    bench.show(State { function: Function::Standby, ..ready() });
    assert_eq!(bench.screen.look.at, 0_i32, "the first tiles");
}

#[test]
fn a_second_tap_on_a_tile_starts_nothing() {
    let mut bench = Bench::new();
    let place = [100, 280];
    assert!(matches!(bench.scene.action_at([100, 250]), Some(Action::Go(Page::Recipe(_)))), "a drink is there");
    bench.press([100, 250]);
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
        bench.go(Page::Ask(function));
        bench.run(20);
        let offers = |action| bench.scene.offers(action);
        assert!(!offers(Action::Run(function)) && !offers(Action::Run(Function::SwitchOn)), "{function:?}");
    }
}

#[test]
fn a_filter_can_be_taken_out() {
    let mut bench = Bench::new();
    bench.go(Page::Ask(Function::Filter));
    bench.run(750);
    bench.tap(Action::Unfit);
    let rest = Switches { has_filter: false, has_tones: true, is_saving: false };
    assert_eq!(bench.heard, [Request::Set(Setting::Switches(rest))], "the other switches stay");
    bench.go(Page::Ask(Function::Filter));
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
        bench.go(Page::Alarms);
        bench.show(State { alarms, fault, ..ready() });
        for own in [confirm, Action::Filled] {
            assert_eq!(bench.scene.offers(own), action == Some(own), "{alarm:?} {fault:#X}: {own:?}");
        }
    }
    bench.go(Page::Alarms);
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
        let (found_words, answer) = words::question(question, &state, false);
        let found = found_words.tell(Language::German);
        assert!(found.contains(text), "{question:?} in {:?}: {found}", state.function);
        assert_eq!(answer.is_some(), is_confirmed, "{found}");
    }
    for (progress, has_filter, is_due) in [(50, true, false), (76, true, true), (76, false, false)] {
        let state = State { progress, ..all(Function::Descaling, &[], there) };
        let (text, _) = words::question(Question::FillTank, &state, has_filter);
        let own = text.tell(Language::German);
        assert!(own.contains("Gef\u{e4}\u{df} leeren"), "the vessel holds only one tank");
        assert_eq!(own.contains("Wasserfilter einsetzen"), is_due, "{progress}, {has_filter}");
    }
    let mut bench = Bench::new();
    bench.show(State { question: Some(Question::Refresh), ..all(Function::SwitchOn, &[], (true, true, true)) });
    assert!(bench.scene.offers(Action::Run(Function::SwitchOff)), "nobody has to wait");
}

#[test]
fn new_beans_get_a_name_first_and_are_used() {
    let mut bench = Bench::new();
    let place = Place::default();
    bench.go(Page::Beans);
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
    bench.tap(Action::Go(Page::Discard(place)));
    bench.check("the question");
    bench.tap(Action::Back);
    assert_eq!(bench.screen.look.page, Page::Blend(place), "nothing is deleted without an answer");
    bench.tap(Action::Go(Page::Discard(place)));
    bench.tap(Action::Delete(place));
    assert_eq!(bench.heard.last(), Some(&Request::Set(Setting::Beans(place, Beans::default()))), "the place is free");
    assert_eq!(bench.screen.look.page, Page::Beans, "back to the choice");
}

#[test]
fn the_drinks_stay_where_they_were_left() {
    let mut bench = Bench::new();
    bench.swipe([300, 100], [200, 100]);
    bench.swipe([300, 100], [200, 100]);
    let Some(action) = bench.scene.action_at([80, 100]) else { return };
    bench.tap(action);
    bench.tap(Action::Back);
    assert_eq!((bench.screen.look.page, bench.screen.look.at), (Page::Drinks, 960_i32), "the same part");
    bench.screen.touch(bench.now, Event::Key(Key::Cold), &bench.scene, &mut bench.client);
    assert_eq!(bench.screen.look.at, 0_i32, "a key begins anew");
}

#[test]
fn ground_coffee_has_to_be_filled_in() {
    let mut bench = Bench::new();
    let Some(drink) = Drink::new(1) else { return };
    bench.go(Page::Recipe(drink));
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
fn all_drinks_come_first() {
    let mut bench = Bench::new();
    assert_eq!(bench.screen.look.filter, Filter::All, "after the start");
    let Some(action) = bench.scene.action_at([80, 100]) else { return };
    bench.tap(action);
    bench.tap(Action::Favour);
    bench.tap(Action::Back);
    bench.screen.touch(bench.now, Event::Key(Key::Cold), &bench.scene, &mut bench.client);
    bench.swipe([300, 100], [200, 100]);
    assert_eq!((bench.screen.look.filter, bench.screen.look.at), (Key::Cold.filter(), 480_i32), "the choice stays");
    for (function, deck) in [
        (Function::Standby, Key::Cold.filter()),
        (Function::SwitchOn, Filter::All),
        (Function::Ready, Filter::All),
        (Function::Drink, Filter::All),
    ] {
        bench.state.function = function;
        bench.run(1_500);
        assert_eq!(bench.screen.look.filter, deck, "{function:?}");
    }
    assert_eq!(bench.screen.look.at, 0_i32, "from their begin on");
    bench.screen.touch(bench.now, Event::Key(Key::Hot), &bench.scene, &mut bench.client);
    bench.run(100);
    assert_eq!(bench.screen.look.filter, Key::Hot.filter(), "a key changes them");
}

/// Play an espresso whose coffee flows for a `time` in ms.
#[cfg(feature = "surface")]
fn brew(bench: &mut Bench, time: u32) {
    let brewing = State { drink: Drink::new(1), function: Function::Drink, step: Step::Brew, ..ready() };
    bench.state = State { step: Step::Infuse, ..brewing };
    bench.run(500);
    bench.state = brewing;
    bench.run(time);
    bench.state = State { step: Step::Finish, ..brewing };
    bench.state.measures.coffee = 40;
    bench.state.measures.thickness = 90;
    bench.run(500);
    bench.state = State { measures: bench.state.measures, ..ready() };
    bench.run(800);
}

#[test]
#[cfg(feature = "surface")]
fn a_test_espresso_ends_with_an_advice() {
    use crate::{
        advice::{Advice, Drift, Taste},
        screen::Tasting,
    };

    let mut bench = Bench::new();
    let place = Place::default();
    bench.take(&Setting::Beans(place, Beans { name: Name::new("A").unwrap_or_default(), ..Beans::default() }));
    bench.go(Page::Test(place));
    bench.run(750);
    bench.tap(Action::Test(place));
    let active = |own: &Bench| own.client.store().choices()?.beans;
    assert_eq!(active(&bench), Some(place), "the beans are used");
    assert!(matches!(bench.heard.last(), Some(&Request::Brew(Brew::Own(own))) if own.recipe.coffee == 40), "40 ml");
    brew(&mut bench, 25_000);
    assert!(matches!(bench.screen.look.tasting, Tasting::Asked(time) if (248..=252).contains(&time.get())), "the time");
    bench.check("the taste");
    bench.tap(Action::Taste(Taste::Sour));
    assert!(matches!(bench.screen.look.tasting, Tasting::Known(_, Advice::Hotter)), "the advice");
    bench.check("the advice");
    bench.tap(Action::Adopt);
    let beans = |own: &Bench| own.client.store().beans(place);
    assert_eq!(beans(&bench).and_then(|own| own.temperature), Level::new(1), "one step hotter");
    bench.tap(Action::Test(place));
    brew(&mut bench, 25_000);
    bench.tap(Action::Taste(Taste::Fits));
    bench.tap(Action::Adopt);
    let cup = beans(&bench).and_then(|own| own.cup);
    assert!(cup.is_some_and(|own| own.thickness == 90 && (248..=252).contains(&own.time.get())), "{cup:?}");
    for _ in 0..3_u8 {
        brew(&mut bench, 15_000);
    }
    let drift = cup.and_then(|good| Drift::of(good, bench.screen.look.cups));
    assert_eq!(drift, Some(Drift::Faster), "the last three differ");
}

#[test]
#[cfg(feature = "surface")]
fn a_test_espresso_belongs_to_its_page_and_to_its_drink() {
    use crate::screen::Tasting;

    let places = [0, 1].map(|number| Level::new(number).unwrap_or_default());
    let begin = |outcome: Outcome| {
        let mut bench = Bench::new();
        for place in places {
            bench.take(&Setting::Beans(place, Beans { name: Name::new("A").unwrap_or_default(), ..Beans::default() }));
        }
        bench.go(Page::Test(places[0]));
        bench.run(750);
        bench.outcome = outcome;
        bench.tap(Action::Test(places[0]));
        bench
    };
    let mut refused = begin(Outcome::Water);
    refused.run(5_000);
    assert_eq!(refused.screen.look.tasting, Tasting::None, "the power board has refused it");
    brew(&mut refused, 25_000);
    assert_eq!(refused.screen.look.tasting, Tasting::None, "another espresso");
    refused.run(61_000);
    assert_eq!(refused.screen.look.page, Page::Drinks, "the drinks come back");

    let mut pressed = begin(Outcome::Done);
    pressed.show(State { drink: Drink::new(1), function: Function::Drink, step: Step::Brew, ..ready() });
    pressed.screen.touch(pressed.now, Event::Key(Key::Hot), &pressed.scene, &mut pressed.client);
    brew(&mut pressed, 25_000);
    assert_eq!(pressed.screen.look.page, Page::Test(places[0]), "a key does not disturb it");
    assert!(matches!(pressed.screen.look.tasting, Tasting::Asked(_)), "the question for the taste");
    pressed.screen.touch(pressed.now, Event::Key(Key::Hot), &pressed.scene, &mut pressed.client);
    pressed.go(Page::Test(places[1]));
    assert_eq!(pressed.screen.look.tasting, Tasting::None, "other beans do not get its time");
}

#[test]
fn a_finger_that_trembles_still_answers() {
    for state in [
        State { drink: Drink::new(8), function: Function::Drink, question: Some(Question::PlaceCup), ..ready() },
        State { function: Function::Rinse, question: Some(Question::TakeCup), ..ready() },
    ] {
        let mut bench = Bench::new();
        bench.show(state);
        bench.run(1_000);
        let [x, y] = bench.place(Action::Act(Act::Confirm)).map(|own| own.strict_add(20));
        for event in [Event::Finger([x, y]), Event::Finger([x.strict_add(16), y]), Event::Gone] {
            bench.screen.touch(bench.now, event, &bench.scene, &mut bench.client);
            bench.run(20);
        }
        assert_eq!(bench.heard, [Request::Act(Act::Confirm)], "no hidden page moves");
        assert_eq!(bench.screen.look.at, 0_i32, "and the drinks stay");
    }
}

#[test]
fn a_page_for_work_at_the_machine_waits_longer() {
    for (page, is_there) in [
        (Page::Ask(Function::Descaling), true),
        (Page::Chore(Chore::Tank), true),
        (Page::Ask(Function::Restore), false),
        (Page::Menu, false),
    ] {
        let mut bench = Bench::new();
        bench.go(page);
        bench.run(61_000);
        assert_eq!(bench.screen.look.page == page, is_there, "{page:?}");
        bench.run(540_000);
        assert_eq!(bench.screen.look.page, Page::Drinks, "{page:?}: after 10 minutes");
    }
}

#[test]
fn the_amounts_are_those_that_the_power_board_makes() {
    let state = |ordered: [u16; 3]| State {
        drink: Drink::new(1),
        function: Function::Drink,
        measures: Measures { ordered, ..Measures::default() },
        ..ready()
    };
    assert_eq!(Look::recipe(&state([60, 0, 0])), [60, 0, 0], "a recipe of a profile");
    assert_eq!(Look::recipe(&state([0; 3])), [40, 0, 0], "a power board that does not tell it");
}

#[test]
#[cfg(feature = "surface")]
fn a_list_keeps_the_distance_of_its_lines() {
    use crate::pages;

    let mut bench = Bench::new();
    let mut alarms = Alarms::default();
    for alarm in [Alarm::BrewUnit, Alarm::BeansEmpty, Alarm::MilkDirty, Alarm::Descale, Alarm::Filter] {
        alarms.set(alarm, true);
    }
    bench.show(State { alarms, ..ready() });
    bench.go(Page::Alarms);
    let most = pages::reach(&bench.screen.look, bench.now, &bench.client).most;
    for at in 0_i32..=most.into() {
        bench.screen.look.at = at;
        bench.screen.draw(bench.now.after(1_000), &bench.client, &mut bench.scene);
        let areas = bench
            .scene
            .shapes()
            .iter()
            .filter_map(|shape| if let Shape::Fill(area, _) = *shape { Some(area) } else { None });
        let lines: Vec<_> = areas.filter(|own| own.height == 1 && own.width == 444).map(|own| own.y).collect();
        assert!(lines.is_sorted_by(|one, next| next.strict_sub(*one) == 86), "{lines:?} at {at}");
    }
}

#[test]
#[cfg(feature = "surface")]
fn a_touch_of_a_moving_page_only_stops_it() {
    let mut bench = Bench::new();
    bench.screen.look.is_single = true;
    bench.run(10);
    let way = [[300, 150], [250, 150], [200, 150], [150, 150]];
    for place in way {
        bench.screen.touch(bench.now, Event::Finger(place), &bench.scene, &mut bench.client);
        bench.run(20);
    }
    bench.screen.touch(bench.now, Event::Gone, &bench.scene, &mut bench.client);
    bench.run(50);
    assert!(bench.screen.is_moving(bench.now, &bench.client), "it goes on");
    bench.press([240, 150]);
    bench.run(1_500);
    assert_eq!(bench.screen.look.page, Page::Drinks, "no drink was opened");
    assert!(!bench.screen.roll.is_moving(), "it rests");
    assert_eq!(bench.screen.look.at.strict_rem(170), 0_i32, "at a drink");
    assert!(bench.screen.is_moving(bench.now, &bench.client), "the drink itself moves");
    bench.run(61_000);
    assert!(!bench.screen.is_moving(bench.now, &bench.client), "for a minute");
    bench.press([240, 150]);
    assert!(matches!(bench.screen.look.page, Page::Recipe(_)), "now it opens");
}

#[test]
fn the_language_stays_without_a_link() {
    let mut bench = Bench::new();
    bench.speak(Language::English);
    bench.run(20);
    bench.now = bench.now.after(20_000);
    bench.screen.update(bench.now, &mut bench.client);
    bench.client = Client::new([1, 2, 3]);
    bench.screen.update(bench.now, &mut bench.client);
    bench.screen.draw(bench.now, &bench.client, &mut bench.scene);
    assert_eq!(bench.scene.language(), Language::English, "also before the values have come again");
}

#[test]
fn the_end_of_an_update_sounds_once() {
    let mut bench = Bench::new();
    let tell = |own: &mut Bench, display: u8, pictures: [u8; 2]| {
        let [stage, percent] = pictures;
        let entries = [[0; 8], [0; 8], [display, 0, 0, 4, 3, 0, 4, 3], [stage, percent, 0, 4, 2, 0, 4, 3]].concat();
        let content = [[0xF6, 3].as_slice(), &entries].concat();
        let _has_changed = own.client.receive(own.now, &message(7, 9, &content));
        own.run(20);
        own.screen.take_tone(&own.client).map(|sound| sound.tone)
    };
    let _first = bench.screen.take_tone(&bench.client);
    assert_eq!(tell(&mut bench, 4, [1, 0]), Some(Tone::Updated), "the display is done");
    for percent in [0, 1, 2, 50] {
        assert_eq!(tell(&mut bench, 4, [3, percent]), None, "the pictures come, {percent} %");
    }
    assert_eq!(tell(&mut bench, 4, [4, 0]), Some(Tone::Updated), "they are done, too");
    assert_eq!(tell(&mut bench, 0, [5, 0]), Some(Tone::Question), "or have failed");
}

#[test]
#[cfg(feature = "surface")]
fn a_warm_machine_shows_no_heat_up() {
    let mut bench = Bench::new();
    let usual = ready();
    for (boiler, target, is_brief) in
        [(900, 1_050, true), (900, 1_060, true), (900, 1_070, false), (900, 1_450, false), (300, 960, false)]
    {
        let making = |now: u16, step| {
            let measures = Measures { boiler: now, target, ..usual.measures };
            State { drink: Drink::new(8), function: Function::Drink, measures, step, ..usual }
        };
        bench.show(making(boiler, Step::Move));
        bench.show(making(boiler, Step::Heat));
        assert_eq!(bench.screen.look.is_nearly_warm(), is_brief, "{boiler} to {target}");
        bench.show(making(target, Step::Heat));
        assert_eq!(bench.screen.look.is_nearly_warm(), is_brief, "it does not change on the way");
        let rinsing = |step| State { drink: None, function: Function::Rinse, ..making(boiler, step) };
        bench.show(rinsing(Step::Move));
        bench.show(rinsing(Step::Heat));
        assert_eq!(bench.screen.look.is_nearly_warm(), is_brief, "a rinse from {boiler} to {target}");
    }
}

#[test]
#[cfg(feature = "surface")]
fn the_time_is_shown_while_the_machine_is_on() {
    use ecam_talk::tile::Place as Spot;

    let mut bench = Bench::new();
    bench.swipe([4, 160], [200, 160]);
    assert_eq!(bench.screen.look.page, Page::Drinks, "nothing without Home Assistant");
    for place in [0, 3] {
        tell_tile(&mut bench, place);
    }
    tell_look(&mut bench);
    for from in [4, 476] {
        bench.swipe([from, 160], [240, 160]);
        assert_eq!(bench.screen.look.page, Page::Home, "from {from}");
        bench.check("the time of a machine that is on");
        bench.swipe([from, 160], [240, 160]);
        assert_eq!(bench.screen.look.page, Page::Drinks, "and back from {from}");
    }
    bench.swipe([4, 160], [200, 160]);
    let Some(spot) = Spot::new(0) else { return };
    bench.tap(Action::Press(spot));
    assert_eq!(bench.screen.look.page, Page::Home, "a tile leaves it there");
    tell_look(&mut bench);
    bench.swipe([300, 160], [100, 160]);
    assert_eq!((bench.screen.look.page, bench.screen.look.at), (Page::Home, 480_i32), "the other tiles");
    bench.run(70_000);
    assert_eq!(bench.screen.look.page, Page::Home, "it stays");
    bench.show(State { function: Function::Standby, ..ready() });
    assert_eq!((bench.screen.look.page, bench.screen.look.at), (Page::Drinks, 0_i32), "the standby itself");
}
