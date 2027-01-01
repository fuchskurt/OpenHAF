//! Tests of the talk with the power board.

use super::{Client, Failure, Peer, message};
use alloc::vec::Vec;
use core::{iter, ops::RangeInclusive};
use ecam_display::exchange::{Message, Sender};
use ecam_messages::{
    drink::Drink,
    recipe::{Key, Order, Profile, Size},
    request::{Act, Brew, Greeting, Outcome, Request, VERSION},
    setting::{HARDNESS, Level, RECIPES, Setting},
    state::{Function, State},
    values::Values,
};
use ecam_model::{
    command::Command,
    demand::Demand,
    observation::{Accessory, Inputs, Observation},
    report::{Report, Tank},
    time::Millis,
    units::Millilitres,
    view::View,
};
use ecam_protocol::{
    link::{Link, Received},
    machine::{Board, Machine},
};
use ecam_settings::parameters::Parameters;

/// State of a ready machine.
fn state() -> State { State { function: Function::Ready, ..State::default() } }

/// Get a time.
const fn at(millis: u64) -> Millis { Millis::new(millis) }

/// Create a client whose Hello was answered at 100 ms.
fn greeted() -> Client {
    let mut client = Client::new([1, 0, 0]);
    client.find_panel();
    let hello = client.next(at(90));
    assert_eq!(hello.kind(), 1, "the first block has a Hello");
    let greeting = Greeting { firmware: [1, 2, 3], reset: 0, version: VERSION };
    assert!(client.receive(at(100), &message(0x81, hello.tag(), &greeting.bytes())), "the version is new");
    assert_eq!(client.peer(), Peer::Known(greeting), "both fit");
    client
}

/// Get the key of a cappuccino.
fn key() -> Option<Key> { Some(Key { drink: Drink::new(8)?, profile: Profile::default(), size: Size::Medium }) }

#[test]
fn a_hello_is_repeated_until_its_answer() {
    let mut client = Client::new([1, 0, 0]);
    client.find_panel();
    let kinds = [0, 10, 90, 100, 110, 200].map(|now| client.next(at(now)).kind());
    assert_eq!(kinds, [1, 0, 0, 1, 0, 1], "not in each block");
    assert!(!client.receive(at(210), &message(0x40, 0, &state().bytes())), "no state before the answer");
    assert_eq!(client.state(), None, "its layout is not known");
}

#[test]
fn another_version_gets_nothing_else() {
    let mut client = Client::new([1, 0, 0]);
    client.find_panel();
    let hello = client.next(at(0));
    assert!(client.receive(at(10), &message(0x81, hello.tag(), &[2, 0, 1, 0, 4, 9])), "an answer");
    assert!(matches!(client.peer(), Peer::Foreign(own) if own.version == 2), "another version");
    client.ask(Request::Act(Act::Confirm));
    assert_eq!(client.next(at(20)), Message::NONE, "no request");
    assert!(!client.receive(at(30), &message(0x40, 1, &state().bytes())), "no state");
    let _nothing = client.receive(at(40), &message(0x07, 9, &[0xF5, 1]));
    assert_eq!(client.next(at(50)).kind(), 0x87, "but an update always works");
}

#[test]
fn an_unknown_client_says_hello_again() {
    let mut client = greeted();
    assert!(client.receive(at(110), &message(0x40, 0, &state().bytes())), "an older block");
    assert!(client.state().is_some(), "it has the state all the same");
    assert!(client.receive(at(300), &message(0x40, 0, &state().bytes())), "the power board was reset");
    assert!(client.state().is_none() && client.next(at(310)).kind() == 1, "everything anew");
}

#[test]
fn a_power_board_that_was_silent_is_greeted() {
    let mut client = greeted();
    assert!(client.receive(at(110), &message(0x40, 1, &state().bytes())), "a state");
    assert!(!client.receive(at(590), &Message::NONE) && client.state().is_some(), "a short pause");
    let _nothing = client.receive(at(1_200), &Message::NONE);
    assert_eq!((client.peer(), client.next(at(1_210)).kind()), (Peer::Unknown, 1), "a long one");
}

#[test]
fn a_request_has_the_same_tag_until_its_answer() {
    let mut client = greeted();
    client.ask(Request::Run(Function::Rinse));
    client.ask(Request::Act(Act::Confirm));
    let [first, again] = [110, 120].map(|now| client.next(at(now)));
    assert_eq!((first.kind(), first.content(), first), (3, &[0x6D][..], again), "repeated");
    assert!(!client.receive(at(130), &message(0x83, first.tag().wrapping_add(1), &[0])), "another tag");
    assert!(client.receive(at(140), &message(0x83, first.tag(), &[0])), "its answer");
    let second = client.next(at(150));
    assert_eq!((second.kind(), second.tag()), (4, first.tag().wrapping_add(1)), "the next one");
    assert_eq!(client.take_failure(), None, "nothing failed");
    assert!(client.receive(at(160), &message(0x84, second.tag(), &[6])), "refused");
    assert_eq!(client.take_failure(), Some(Failure::Refused(Outcome::Unready, Request::Act(Act::Confirm))), "told");
    assert_eq!(client.take_failure(), None, "once");
}

#[test]
fn a_request_without_an_answer_is_given_up() {
    let mut client = greeted();
    client.ask(Request::Run(Function::Rinse));
    for now in (110..1_110).step_by(10) {
        assert_eq!(client.next(at(now)).kind(), 3, "at {now} ms");
        let _nothing = client.receive(at(now), &Message::NONE);
    }
    assert_eq!((client.next(at(1_110)), client.take_failure()), (Message::NONE, Some(Failure::Silent)), "after 1 s");
}

#[test]
fn stop_goes_before_all_others() {
    let mut client = greeted();
    for _ in 0..3_u8 {
        client.ask(Request::Run(Function::Rinse));
    }
    client.ask(Request::Act(Act::Stop));
    assert_eq!((client.next(at(110)).content(), client.waiting.iter().flatten().count()), (&[3][..], 1), "at once");
}

#[test]
fn changed_values_are_acknowledged_first() {
    let mut client = greeted();
    client.ask(Request::Run(Function::Rinse));
    let mut values = Values::new();
    assert!(values.add(HARDNESS, iter::once(2)), "room");
    assert!(client.receive(at(110), &message(0x42, 77, values.as_slice())), "a change");
    assert_eq!(client.next(at(120)), message(0xC2, 77, &[]), "acknowledged");
    assert_eq!(client.next(at(130)).kind(), 3, "then the request");
    assert_eq!(client.store().hardness().map(Level::get), Some(2), "kept");
}

#[test]
fn a_recipe_is_asked_again_after_a_change() {
    let mut client = greeted();
    let Some(key) = key() else { return };
    let order = Order { key, recipe: key.drink.given(key.size) };
    assert_eq!(client.recipe(key), None, "not yet");
    let first = client.next(at(110));
    assert_eq!((first.kind(), first.content()), (9, &[8, 1][..]), "asked");
    let content = iter::once(0).chain(order.bytes()).collect::<Vec<u8>>();
    assert!(client.receive(at(120), &message(0x89, first.tag(), &content)), "the answer");
    assert_eq!((client.recipe(key), client.next(at(130))), (Some(order), Message::NONE), "kept");
    let mut values = Values::new();
    assert!(values.add(RECIPES, iter::once(0)), "room");
    assert!(client.receive(at(140), &message(0x42, 1, values.as_slice())), "a changed recipe");
    assert_eq!([150, 160].map(|now| client.next(at(now)).kind()), [0xC2, 9], "asked again");
}

#[test]
fn a_refused_drink_is_named() {
    let mut client = greeted();
    let Some(key) = key() else { return };
    client.ask(Request::Brew(Brew::Usual(key)));
    let sent = client.next(at(110));
    assert!(client.receive(at(120), &message(0x88, sent.tag(), &[7])), "the answer");
    assert_eq!(
        client.take_failure(),
        Some(Failure::Refused(Outcome::Accessory, Request::Brew(Brew::Usual(key)))),
        "with its drink"
    );
}

/// Exchange blocks with the link of the power board for a while, and get what
/// it has started.
fn talk(client: &mut Client, link: &mut Link, parameters: &mut Parameters, times: RangeInclusive<u64>) -> Vec<Command> {
    let inputs = Inputs {
        accessory: Accessory::HotMilk,
        container: true,
        is_full_sure: true,
        is_low_sure: true,
        tank: true,
        ..Inputs::default()
    };
    let observation = Observation { inputs, ..Observation::default() };
    let room = Millilitres::new(710);
    let report = Report { tank: Tank { capacity: room, left: room }, ..Report::default() };
    let view = View { function: Function::Ready, ..View::default() };
    let (board, demand) = (Board::default(), Demand::default());
    let machine = Machine { board, demand: &demand, observation: &observation, report: &report, view: &view };
    // The power board notices a silent display without a block of it.
    let begin = link.handle(at(*times.start()), Received::Nothing, &machine, parameters);
    let mut reply = begin.reply.to_message();
    let mut commands = Vec::new();
    for now in times.step_by(10).map(at) {
        let sent = client.next(now);
        // The power board answers in the next exchange.
        let _has_changed = client.receive(now, &reply);
        let turn = link.handle(now, Received::Block(&Sender::default(), &sent), &machine, parameters);
        commands.extend(turn.command);
        reply = turn.reply.to_message();
    }
    commands
}

#[test]
fn it_talks_with_the_link_of_the_power_board() {
    let (mut link, mut parameters) = (Link::default(), Parameters::default());
    let mut client = Client::new([1, 0, 0]);
    client.find_panel();
    let Some(key) = key() else { return };
    assert_eq!(talk(&mut client, &mut link, &mut parameters, 0..=1_000), [], "nothing was asked");
    assert!(client.state().is_some_and(|own| own.function == Function::Ready), "the state");
    let store = client.store();
    assert!(store.hardness().is_some() && store.choices().is_some() && store.get(8_005).is_some(), "all values");
    assert_eq!(client.recipe(key), None, "a recipe is asked");
    client.ask(Request::Set(Setting::Hardness(Level::new(2).unwrap_or_default())));
    assert_eq!(talk(&mut client, &mut link, &mut parameters, 1_010..=1_500), [], "two requests");
    let order = Order { key, recipe: key.drink.given(key.size) };
    assert_eq!(client.recipe(key), Some(order), "the recipe of the firmware");
    assert_eq!(client.store().hardness().map(Level::get), Some(2), "the change comes back");
    client.ask(Request::Brew(Brew::Usual(key)));
    let commands = talk(&mut client, &mut link, &mut parameters, 1_510..=2_000);
    assert!(matches!(commands[..], [Command::Brew(_)]), "one drink: {commands:?}");
    assert_eq!(client.take_failure(), None, "no failure");
    let _pause = talk(&mut client, &mut link, &mut parameters, 3_000..=4_000);
    assert!(client.store().get(8_005).is_some(), "all values after a pause");
    for now in [5_000, 7_000] {
        client = Client::new([1, 0, 0]);
        client.find_panel();
        let _restart = talk(&mut client, &mut link, &mut parameters, now..=now.strict_add(1_000));
        assert!(client.store().get(8_005).is_some(), "all values after a restart at {now} ms");
    }
    link = Link::default();
    let _reset = talk(&mut client, &mut link, &mut parameters, 8_010..=9_000);
    assert!(client.store().get(8_005).is_some() && client.state().is_some(), "after a reset of the power board");
}

#[test]
fn nothing_is_asked_without_a_touch_panel() {
    let mut client = Client::new([1, 0, 0]);
    assert_eq!(client.next(at(0)), Message::NONE, "it is sought");
    client.miss_panel();
    assert_eq!(client.next(at(100)), Message::NONE, "it is broken");
    let _nothing = client.receive(at(110), &message(0x07, 9, &[0xF5, 1]));
    assert_eq!(client.next(at(120)).kind(), 0x87, "an update always works");
    client.find_panel();
    assert_eq!(client.next(at(200)).kind(), 1, "a Hello");
}
