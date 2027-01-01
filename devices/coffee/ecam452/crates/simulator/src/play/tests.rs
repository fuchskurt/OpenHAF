//! Plays of a user at the display.

use super::{Deed, Play};
use alloc::vec::Vec;
use core::num::NonZeroU8;
use ecam_display::{
    exchange::{Message, Sender},
    trial::Program,
    update::REQUEST,
};
use ecam_messages::{
    drink::Drink,
    recipe::{Key, Profile, Size},
    request::{ANSWER, Act, Brew, Request, STATE, VALUES},
    setting::Language,
    state::{Function, State},
};
use ecam_model::{observation::Accessory, view::Question};
use ecam_talk::{
    answer::{Glance, Outcome, Press, glance, plain},
    request::{Clock, Look, Request as Talk},
    tile::Place,
};

/// Time in ms from one exchange to the next one.
const PERIOD: u32 = 10;

/// Noon of a Friday.
const CLOCK: Clock = Clock { day: 1, minutes: 720, month: 1, weekday: 4 };

/// Display board that only talks.
struct Display {
    /// Message for the next exchange.
    answer: Option<Message>,
    /// Last Look of the radio module.
    look:   Option<Look>,
    /// Machine.
    play:   Play,
    /// Press for the next Look.
    press:  Option<Press>,
    /// Last state of the machine.
    state:  State,
    /// Tag of the last request.
    tag:    u8,
    /// Tiles in the order in which they came.
    tiles:  Vec<(u8, bool)>,
}

impl Display {
    /// Send a request.
    fn ask(&mut self, request: &Request) {
        self.tag = self.tag.strict_add(1);
        let (kind, content) = request.message();
        self.answer = Message::new(kind, self.tag, content.as_slice());
        self.run(PERIOD);
    }

    /// Start a display whose Hello is answered.
    fn new() -> Self {
        let play = Play::new(Language::English, CLOCK);
        let state = State::default();
        let mut own = Self { answer: None, look: None, play, press: None, state, tag: 0, tiles: Vec::new() };
        own.run(500);
        own.ask(&Request::Hello);
        own.run(3_000);
        own
    }

    /// Switch the machine on and wait until it is ready.
    fn ready() -> Self {
        let mut own = Self::new();
        assert_eq!(own.state.function, Function::Standby, "it begins in standby");
        own.play.act(Deed::PressPower);
        own.until(200_000, |state| state.function == Function::Ready);
        own
    }

    /// Let the time pass, with an exchange each 10 ms.
    fn run(&mut self, millis: u32) {
        for _ in (0..millis).step_by(10) {
            for _ in 0..PERIOD {
                self.play.step();
            }
            let message = self.answer.take().unwrap_or(Message::NONE);
            let received = self.play.exchange(Sender::default(), &message);
            self.take(&received);
        }
    }

    /// Take a message of the power board.
    fn take(&mut self, message: &Message) {
        let tag = message.tag();
        match message.kind() {
            STATE => self.state = State::from_bytes(message.content()).unwrap_or_default(),
            VALUES => self.answer = Message::new(VALUES | ANSWER, tag, &[]),
            REQUEST => match Talk::read(message.content()) {
                Some((_, Some(Talk::Look(look)))) => {
                    self.look = Some(look);
                    self.press = self.press.filter(|own| own.number.get() != look.taken);
                    let program = Program::Fast;
                    let own = Glance { has_tiles: true, needs_plug: false, pictures: None, press: self.press, program };
                    self.answer = Some(glance(tag, own));
                },
                Some((command, Some(Talk::Tile(place, Some(tile))))) => {
                    self.tiles.push((place.get(), tile.is_on));
                    self.answer = Some(plain(tag, command, Outcome::Done));
                },
                other => assert!(other.is_none(), "a request that is not expected: {other:?}"),
            },
            _ => {},
        }
    }

    /// Wait until the state `is_reached`.
    fn until(&mut self, limit: u32, is_reached: impl Fn(&State) -> bool) {
        for _ in (0..limit).step_by(100) {
            if is_reached(&self.state) {
                return;
            }
            self.run(100);
        }
        assert!(is_reached(&self.state), "in {limit} ms: {:?}", self.state);
    }
}

/// Get the request for a drink with its usual recipe.
fn drink(number: u8) -> Option<Request> {
    let key = Key { drink: Drink::new(number)?, profile: Profile::default(), size: Size::Medium };
    Some(Request::Brew(Brew::Usual(key)))
}

#[test]
fn a_latte_macchiato_is_made() {
    let mut own = Display::ready();
    own.play.act(Deed::Fit(Accessory::HotMilk));
    own.run(1_000);
    let water = own.play.water();
    own.ask(&drink(9).unwrap_or(Request::Hello));
    own.until(1_000, |state| state.function == Function::Drink);
    own.until(300_000, |state| state.measures.coffee > 50 && state.measures.milk > 0);
    own.until(300_000, |state| state.function == Function::Ready);
    assert!(own.play.water() < water.strict_sub(60), "it took water");
    assert!(own.play.bench.breaches().is_empty(), "no rule is broken: {:?}", own.play.bench.breaches());
}

#[test]
fn a_tea_waits_for_the_tank() {
    let mut own = Display::ready();
    own.play.act(Deed::Fit(Accessory::Spout));
    own.run(1_000);
    own.ask(&drink(18).unwrap_or(Request::Hello));
    own.until(300_000, |state| state.measures.water > 30);
    own.play.act(Deed::TakeTank);
    own.until(5_000, |state| state.question == Some(Question::Refit));
    own.play.act(Deed::PutTank);
    own.until(300_000, |state| state.measures.water > 60 && state.question.is_none());
    own.until(300_000, |state| state.function == Function::Ready);
}

#[test]
fn all_water_leaves_the_machine() {
    let mut own = Display::ready();
    own.play.act(Deed::Fit(Accessory::Spout));
    own.run(1_000);
    own.ask(&Request::Run(Function::Emptying));
    own.until(300_000, |state| state.question == Some(Question::EmptyTank));
    own.play.act(Deed::TakeTank);
    own.run(2_000);
    own.play.act(Deed::EmptyTank);
    own.play.act(Deed::PutTank);
    own.run(2_000);
    own.ask(&Request::Act(Act::Confirm));
    own.until(600_000, |state| state.question == Some(Question::Done));
    own.ask(&Request::Act(Act::Confirm));
    own.until(300_000, |state| state.function == Function::Standby);
    assert_eq!(own.play.water(), 0, "the tank is empty");
    assert!(own.play.bench.breaches().is_empty(), "no rule is broken: {:?}", own.play.bench.breaches());
}

#[test]
fn an_empty_hopper_asks_for_beans() {
    let mut own = Display::ready();
    own.play.act(Deed::EmptyHopper);
    own.run(1_000);
    own.ask(&drink(1).unwrap_or(Request::Hello));
    own.until(300_000, |state| state.question == Some(Question::Coffee));
    own.play.act(Deed::FillHopper);
    own.ask(&Request::Act(Act::Confirm));
    own.until(300_000, |state| state.measures.coffee > 20);
    own.until(300_000, |state| state.function == Function::Ready);
}

#[test]
fn a_tile_switches_once() {
    let mut own = Display::new();
    assert_eq!(own.look, Some(Look { clock: Some(CLOCK), is_linked: true, taken: 0 }), "the time");
    assert!(own.tiles.iter().map(|&(place, _)| place).eq(0..15), "all tiles once: {:?}", own.tiles);
    assert_eq!(own.tiles.first(), Some(&(0, true)), "the light is on");
    own.press = NonZeroU8::new(1).zip(Place::new(0)).map(|(number, place)| Press { number, place });
    own.run(2_000);
    assert_eq!(own.tiles.get(15..), Some(&[(0, false)][..]), "and off after a press");
}

#[test]
fn it_works_after_two_hours() {
    let mut own = Display::new();
    // 32 bits hold the microseconds of 71 minutes.
    own.run(7_200_000);
    own.play.act(Deed::PressPower);
    own.until(200_000, |state| state.function == Function::Ready);
    own.ask(&drink(1).unwrap_or(Request::Hello));
    own.until(300_000, |state| state.measures.coffee > 30);
    own.until(300_000, |state| state.function == Function::Ready);
    assert!(own.play.bench.breaches().is_empty(), "no rule is broken: {:?}", own.play.bench.breaches());
}
