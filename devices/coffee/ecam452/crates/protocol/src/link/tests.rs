use super::{After, Link, Received, Response, SILENCE, Turn};
use crate::{
    packet::Packet,
    test_support::{Bench, packet},
};
use alloc::vec::Vec;
use ecam_display::exchange::{CONTENT, Message, Program, Sender, User};
use ecam_messages::{
    drink::Drink,
    recipe::{Size, Strength},
    request::VERSION,
    setting::HARDNESS,
    state::{Display, State},
    values::read,
};
use ecam_model::{
    checksum::Software,
    command::{Brew, Command},
    fault::Fault,
    observation::Accessory,
    record::Record,
    report::Tank,
    settings::Storage,
    time::Millis,
    units::{Milligrams, Millilitres},
    view::{Alarm, Function},
};
use ecam_settings::{id::Id, parameters::Parameters};

/// Firmware of a display that nobody touches.
const AWAY: Sender = Sender { program: Program::Firmware, user: User::Away };

/// Loader of the display board.
const LOADER: Sender = Sender { program: Program::Loader, user: User::Away };

/// Kind of the state.
const STATE: u8 = 0x40;
/// Kind of a request to start a program, and of its answer.
const RUN: [u8; 2] = [3, 0x83];

/// Link with a machine, its parameters and a radio module that is on.
struct Setup {
    /// Machine.
    bench:      Bench,
    /// Link.
    link:       Link,
    /// Parameters.
    parameters: Parameters,
    /// State of the EEPROM.
    storage:    Storage,
    /// Tag of the last request of the display board.
    tag:        u8,
    /// Tag of the last request of the radio module.
    turn:       u8,
}

impl Setup {
    /// Send a new request of the display board.
    fn ask(&mut self, now: u32, kind: u8, content: &[u8]) -> Turn {
        self.tag = self.tag.wrapping_add(1);
        self.repeat(now, kind, content)
    }

    /// Complete an exchange with a valid block.
    fn exchange(&mut self, now: u32, sender: Sender, (kind, tag, content): (u8, u8, &[u8])) -> Turn {
        let message = Message::new(kind, tag, content).unwrap_or(Message::NONE);
        self.handle(now, Received::Block(&sender, &message))
    }

    /// Say Hello as the display board, and take all values.
    fn greet(&mut self, now: u32) {
        let mut message = self.exchange(now, AWAY, (1, 1, &[])).reply;
        for _ in 0..40_u8 {
            message = match message.kind() {
                0x42 => self.exchange(now, AWAY, (0xC2, message.tag(), &[])).reply,
                _ => self.poll(now),
            };
        }
        assert_eq!(self.link.silence(Millis::new(now.into())), 0, "it knows the messages");
    }

    /// Complete an exchange.
    fn handle(&mut self, now: u32, received: Received<'_>) -> Turn {
        self.link.handle(Millis::new(now.into()), received, &self.bench.machine(), &mut self.parameters)
    }

    /// Complete an exchange with a damaged block.
    fn lose(&mut self, now: u32) -> Turn { self.handle(now, Received::Damaged) }

    /// Get the state for the radio module.
    fn module_state(&self, now: u32) -> Option<State> {
        let message = self.link.tell(Millis::new(now.into()), &self.bench.machine(), &self.parameters);
        State::from_bytes(message.content())
    }

    /// Get the next values for the radio module.
    fn news(&mut self, now: u32) -> Option<Packet> {
        self.link.news(Millis::new(now.into()), &self.bench.machine(), &mut self.parameters)
    }

    /// Get the outcome of a new request of the display board, and its command.
    fn outcome(&mut self, now: u32, kind: u8, content: &[u8]) -> (Option<u8>, Option<Command>) {
        let turn = self.ask(now, kind, content);
        let is_answer = turn.reply.kind() == kind | 0x80 && turn.reply.tag() == self.tag;
        (turn.reply.content().first().copied().filter(|_| is_answer), turn.command)
    }

    /// Complete an exchange without a message of the display board.
    fn poll(&mut self, now: u32) -> Packet { self.exchange(now, AWAY, (0, 0, &[])).reply }

    /// Create a setup whose machine waits for a drink.
    fn ready() -> Self {
        let mut setup = Self::default();
        setup.bench.view.function = Function::Ready;
        setup.bench.report.tank = Tank { capacity: Millilitres::new(710), left: Millilitres::new(710) };
        setup.greet(0);
        setup
    }

    /// Send the last request of the display board again.
    fn repeat(&mut self, now: u32, kind: u8, content: &[u8]) -> Turn {
        self.exchange(now, AWAY, (kind, self.tag, content))
    }

    /// Send a new request from the radio module, and get the kind and the
    /// content of its answer.
    fn request(&mut self, now: u32, kind: u8, content: &[u8]) -> Option<(u8, Vec<u8>)> {
        self.respond(now, kind, content).reply.as_ref().map(|reply| (reply.kind(), reply.content().to_vec()))
    }

    /// Send a new request from the radio module.
    fn respond(&mut self, now: u32, kind: u8, content: &[u8]) -> Response {
        self.turn = self.turn.wrapping_add(1);
        self.send(now, &packet(kind, self.turn, content))
    }

    /// Send a packet from the radio module.
    fn send(&mut self, now: u32, request: &Packet) -> Response {
        let machine = self.bench.machine();
        self.link.request(Millis::new(now.into()), (request, self.storage), &machine, &mut self.parameters)
    }
}

impl Default for Setup {
    fn default() -> Self {
        let mut parameters = Parameters::default();
        assert_eq!(parameters.set(Id::RADIO, 1), Ok(()), "the module is on");
        let mut link = Link::default();
        link.supervise(Millis::START, &parameters);
        Self { bench: Bench::default(), link, parameters, storage: Storage::Stored, tag: 0, turn: 0 }
    }
}

/// Get the kind, the tag and the content of a message.
fn parts(message: &Packet) -> (u8, u8, Vec<u8>) { (message.kind(), message.tag(), message.content().to_vec()) }

/// Get the state in a `message`.
fn state(message: &Packet) -> Option<State> { State::from_bytes(message.content()).filter(|_| message.kind() == STATE) }

#[test]
fn a_request_is_done_once_for_its_tag() {
    let mut setup = Setup::default();
    setup.greet(0);
    let wanted = Some(Command::Run(Function::SwitchOn));
    let first = setup.ask(0, 3, &[0x6A]);
    assert_eq!(first.command, wanted, "turn on");
    assert_eq!(parts(&first.reply), (0x83, 1, Vec::from([0])), "the answer");
    let second = setup.repeat(10, 3, &[0x6A]);
    assert_eq!((second.command, second.reply), (None, first.reply), "only the answer again");
    assert_eq!(setup.lose(20).reply, first.reply, "also after a damaged block");
    assert_eq!(setup.poll(30).kind(), STATE, "the display board has it");
    assert_eq!(setup.lose(40).reply.kind(), STATE, "it does not come back");
    assert_eq!(setup.repeat(50, 3, &[0x6A]).command, None, "the tag still counts");
    assert_eq!(setup.ask(60, 3, &[0x6A]).command, wanted, "the same with another tag");
}

#[test]
fn the_requests_of_both_clients_have_tags_of_their_own() {
    let mut setup = Setup::ready();
    assert_eq!(setup.parameters.set(Id::RADIO, 3), Ok(()), "the permission");
    let coffee = packet(8, 1, &[1, 1]);
    assert!(setup.ask(100, 8, &[1, 1]).command.is_some(), "tag 1 of the display board");
    let first = setup.send(300, &coffee);
    assert!(first.command.is_some(), "tag 1 of the module");
    let again = setup.send(500, &coffee);
    assert_eq!((again.command, again.reply), (None, first.reply), "one drink, and the answer again");
}

#[test]
fn a_hello_makes_every_tag_a_new_one() {
    let mut setup = Setup::ready();
    setup.bench.board.reset = 0x0C00_0000;
    assert!(setup.ask(0, 8, &[1, 1]).command.is_some(), "a drink with the tag 1");
    setup.poll(190);
    let hello = setup.exchange(200, AWAY, (1, 1, &[])).reply;
    let greeting = hello.content().to_vec();
    assert_eq!((hello.kind(), hello.tag(), greeting.len()), (0x81, 1, 5), "an answer");
    assert_eq!((greeting.first(), greeting.last()), (Some(&VERSION), Some(&0x30)), "version and cause of the reset");
    assert!(setup.exchange(300, AWAY, (8, 1, &[1, 1])).command.is_some(), "the tag 1 is free");
}

#[test]
fn an_answer_ends_with_the_link() {
    let mut setup = Setup::default();
    setup.greet(0);
    assert_eq!(setup.ask(0, 3, &[0x6A]).reply.kind(), 0x83, "the answer");
    assert_eq!(setup.lose(SILENCE.strict_sub(1)).reply.kind(), 0x83, "the display board may still wait");
    assert_eq!(setup.lose(SILENCE).reply.kind(), STATE, "it is silent");
    let late = setup.repeat(10_000, 3, &[0x6A]);
    assert_eq!((late.command, late.reply.kind()), (None, 0x83), "a request that comes back is not done twice");
}

/// Send 20 requests through a line that damages each block whose bit in `noise`
/// is set, for both directions. Get how many commands the program gets, and the
/// number of answers.
fn converse(noise: u32) -> (usize, u8) {
    let mut setup = Setup::default();
    setup.bench.view.function = Function::Rinse;
    let mut done = 0_usize;
    let mut reply = setup.lose(0).reply.to_message().to_block(Sender::default(), &mut Software);
    let mut wave = noise;
    let mut damage = |block: &mut [u8]| {
        wave = wave.rotate_left(1);
        if wave & 1 != 0 {
            block.iter_mut().skip(7).take(1).for_each(|one| *one ^= 4);
        }
    };
    let (mut number, mut now) = (1, 0_u32);
    while number <= 20 && now < 20_000 {
        now = now.strict_add(10);
        let [kind, answered] = [4, 0x84];
        let request = Message::new(kind, number, &[1]).unwrap_or(Message::NONE);
        let mut block = request.to_block(AWAY, &mut Software);
        damage(&mut block);
        let received = Message::read(&block, &mut Software);
        damage(&mut reply);
        // Both directions are at the same time.
        let answer = Message::read(&reply, &mut Software).map(|(_, message)| message);
        let block_of = |(sender, message)| Received::Block(sender, message);
        let turn = setup.handle(now, received.as_ref().map_or(Received::Damaged, |pair| block_of((&pair.0, &pair.1))));
        done = done.strict_add(turn.command.is_some().into());
        reply = turn.reply.to_message().to_block(Sender::default(), &mut Software);
        if answer.is_some_and(|message| message.kind() == answered && message.tag() == number) {
            number = number.strict_add(1);
        }
    }
    (done, number.strict_sub(1))
}

#[test]
fn damaged_blocks_neither_lose_nor_double_a_command() {
    // Patterns of 16 blocks that leave some of each direction whole.
    for half in (0..0x1_0000_u32).step_by(67) {
        let noise = half | half.strict_shl(16);
        if noise & 0x5555_5555 == 0x5555_5555 || noise & 0xAAAA_AAAA == 0xAAAA_AAAA {
            continue;
        }
        assert_eq!(converse(noise), (20, 20), "{half:#X}");
    }
}

#[test]
fn a_damaged_block_is_only_counted() {
    let mut setup = Setup::default();
    let turn = setup.lose(5);
    assert_eq!((turn.command, turn.delivery, turn.reply.kind()), (None, None, STATE), "the state");
    assert_eq!(setup.link.silence(Millis::new(5)), 5, "it is no sign of life");
    setup.link.lose_packet();
    setup.link.lose_packet();
    let shown = state(&setup.handle(6, Received::Nothing).reply);
    assert_eq!(shown.map(|own| own.measures.losses), Some([1, 2]), "blocks and packets");
}

#[test]
fn unknown_requests_get_no_answer() {
    let mut setup = Setup::default();
    for (kind, content) in [(0x0B, &[][..]), (1, &[1]), (8, &[6]), (0x41, &[]), (3, &[]), (2, &[1])] {
        let turn = setup.ask(1, kind, content);
        assert_eq!((turn.command, turn.reply.kind()), (None, STATE), "{kind:#X}");
        assert_eq!(setup.respond(1, kind, content), Response::default(), "{kind:#X}");
    }
}

#[test]
fn a_drink_is_checked_before_it_starts() {
    let mut setup = Setup::ready();
    let cases = [
        (&[0, 1][..], 4, "no such drink"),
        (&[1, 1], 0, "an espresso"),
        (&[8, 1], 7, "no milk container"),
        (&[17, 1], 7, "no spout"),
        (&[1, 0x0D, 10, 0], 4, "too little coffee"),
        (&[1, 0x0D, 20, 0], 0, "its own recipe"),
    ];
    for (now, (content, outcome, name)) in (1_000..).step_by(200).zip(cases) {
        setup.greet(now);
        let (found, command) = setup.outcome(now, 8, content);
        assert_eq!((found, command.is_some()), (Some(outcome), outcome == 0), "{name}");
    }
    setup.bench.report.tank.left = Millilitres::new(260);
    setup.bench.observation.inputs.is_full_sure = true;
    assert_eq!(setup.parameters.set(Id::GROUNDS, 562), Ok(()), "a full container");
    setup.greet(3_000);
    assert_eq!(setup.outcome(3_000, 8, &[33, 2]).0, Some(8), "the water comes before the grounds");
    assert_eq!(setup.outcome(3_010, 8, &[1, 1]).0, Some(9), "the grounds");
    setup.bench.view.function = Function::Rinse;
    assert_eq!(setup.outcome(3_020, 8, &[1, 1]).0, Some(6), "the machine is not ready");
}

#[test]
fn a_drink_gets_the_recipe_of_the_power_board_and_the_beans() {
    let mut setup = Setup::ready();
    assert_eq!(setup.outcome(1, 0x0A, &[0x41, 0x0D, 55, 0]), (Some(0), None), "espresso of the second profile");
    setup.poll(2);
    let recipe = setup.ask(2, 9, &[0x41, 1]).reply;
    assert_eq!(parts(&recipe).2, [0, 0x41, 0x0D, 55, 0], "it is kept");
    let beans = [0x70, 0x23, b'A', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0];
    assert_eq!(setup.outcome(3, 5, &beans).0, Some(0), "beans that are one step stronger");
    assert_eq!(setup.outcome(4, 5, &[0x28, 0x23, 0, 1, 100, 0]).0, Some(0), "are active");
    let started = setup.outcome(5, 8, &[0x41, 1]).1;
    let brewed = started.and_then(|command| {
        let Command::Brew(Brew { code, drink, recipe: own }) = command else { return None };
        Some(((code, drink), (own.coffee, own.dose, own.profile)))
    });
    let own = (Millilitres::new(55), Some(Milligrams::new(10_500)), 2);
    assert_eq!(brewed, Some(((3, 1), own)), "its recipe, a stronger dose, and its profile");
    assert_eq!(setup.outcome(6, 0x0A, &[0x41, 1]).0, Some(0), "back to the firmware");
    setup.poll(7);
    assert_eq!(parts(&setup.ask(7, 9, &[0x41, 1]).reply).2, [0, 0x41, 0x11, 40, 0], "its recipe again");
}

#[test]
fn changed_recipes_have_a_limit() {
    let mut setup = Setup::default();
    let mut kept = 0_usize;
    let mut last = None;
    for first in [0, 0x40_u8] {
        for drink in Drink::all().filter(|own| own.takes(Strength::Normal)) {
            let extra = drink.given(Size::Medium).extra;
            last = setup.outcome(1, 0x0A, &[first | drink.number(), 0x0D, 77, extra]).0;
            kept = kept.strict_add((last == Some(0)).into());
        }
    }
    assert_eq!((kept, last), (47, Some(5)), "no room for another one");
}

#[test]
fn two_boards_start_one_program() {
    let mut setup = Setup::ready();
    assert_eq!(setup.parameters.set(Id::RADIO, 3), Ok(()), "the permission");
    assert_eq!(setup.outcome(100, 8, &[1, 1]).0, Some(0), "a drink");
    // The state of the machine still shows the one before.
    assert_eq!(setup.request(110, 3, &[0x6D]), Some((0x83, Vec::from([6]))), "the program does not get both");
}

#[test]
fn a_program_needs_its_state_of_the_machine() {
    let mut setup = Setup::ready();
    for (function, code, outcome) in [
        (Function::Ready, 0x6A, 6),
        (Function::Ready, 0x6B, 0),
        (Function::Ready, 0x6D, 0),
        (Function::Ready, 0x6E, 7),
        (Function::Ready, 0x67, 4),
        (Function::Standby, 0x6A, 0),
        (Function::Standby, 0x6B, 6),
        (Function::Standby, 0x6D, 6),
        (Function::Drink, 0x6B, 0),
        (Function::Drink, 0x6D, 6),
        (Function::SwitchOff, 0x6B, 6),
    ] {
        let now = u32::from(setup.tag).strict_mul(200).strict_add(1_000);
        setup.greet(now);
        setup.bench.view.function = function;
        let (found, command) = setup.outcome(now, 3, &[code]);
        assert_eq!((found, command.is_some()), (Some(outcome), outcome == 0), "{code:#X} in {function:?}");
    }
    setup.bench.view.function = Function::Ready;
    setup.bench.observation.inputs.accessory = Accessory::ColdMilkCleaning;
    setup.greet(9_000);
    assert_eq!(setup.outcome(9_000, 3, &[0x6E]).0, Some(0), "the container is turned");
}

#[test]
fn nothing_starts_without_the_display_board() {
    let mut setup = Setup::ready();
    assert_eq!(setup.parameters.set(Id::RADIO, 3), Ok(()), "the permission");
    for (function, kind, content) in
        [(Function::Ready, 8, &[1, 1][..]), (Function::Ready, 3, &[0x6D]), (Function::Standby, 3, &[0x6A])]
    {
        setup.bench.view.function = function;
        let answer = setup.respond(1_000, kind, content);
        assert_eq!((answer.command, answer.reply.map(|reply| reply.content().to_vec())), (None, Some(Vec::from([6]))));
    }
    setup.bench.view.function = Function::Ready;
    assert!(setup.respond(1_000, 3, &[0x6B]).command.is_some(), "it can be turned off");
}

#[test]
fn the_user_acknowledges_a_fault_with_the_first_try() {
    let mut setup = Setup::ready();
    assert_eq!(setup.outcome(1, 4, &[1]), (Some(6), None), "nothing to confirm");
    setup.bench.report.fault = Some(Fault::LoadTime);
    setup.bench.view.alarms.set(Alarm::Service, true);
    assert_eq!(setup.outcome(2, 4, &[1]), (Some(0), Some(Command::Confirm)), "a confirmation");
    assert_eq!(setup.outcome(3, 8, &[1, 1]), (Some(10), Some(Command::Confirm)), "a drink does not start yet");
    setup.bench.report.fault = Some(Fault::OverTemperature);
    assert_eq!(setup.outcome(4, 8, &[1, 1]), (Some(6), None), "nobody can acknowledge this one");
    setup.bench.report.fault = None;
    assert_eq!(setup.outcome(5, 8, &[1, 1]).0, Some(0), "the next try does");
}

#[test]
fn a_running_program_listens() {
    let mut setup = Setup::ready();
    setup.bench.view.function = Function::Drink;
    for (number, command) in [(1, Command::Confirm), (2, Command::More), (3, Command::Stop)] {
        assert_eq!(setup.outcome(1, 4, &[number]), (Some(0), Some(command)), "{command:?}");
    }
    assert_eq!(setup.outcome(1, 4, &[4]).0, Some(4), "no such act");
}

#[test]
fn an_unfinished_descaling_needs_no_accessory_of_a_drink() {
    let mut setup = Setup::ready();
    assert_eq!(setup.parameters.set(Id::INTERRUPTED, 1), Ok(()), "a descaling");
    assert_eq!(setup.outcome(1, 8, &[8, 1]).0, Some(0), "it goes on instead");
}

#[test]
fn the_active_user_ends_with_the_link() {
    let mut setup = Setup::default();
    let at = Millis::new;
    let active = Sender { user: User::Active, ..AWAY };
    assert!(!setup.link.is_user_active(at(0)), "nobody yet");
    setup.greet(100);
    let _touched = setup.exchange(100, active, (0, 0, &[]));
    assert!(setup.link.is_user_active(at(599)), "the last block said so");
    assert!(!setup.link.is_user_active(at(600)), "the display board is silent");
    assert_eq!(setup.link.silence(at(600)), SILENCE, "for 500 ms");
    setup.greet(700);
    let _again = (setup.exchange(700, active, (4, 1, &[1])), setup.poll(710));
    assert!(!setup.link.is_user_active(at(710)), "the user left");
}

#[test]
fn the_state_tells_which_program_answers() {
    let mut setup = Setup::default();
    let display = |one: &Setup, now| one.module_state(now).map(|own| own.display);
    assert_eq!(display(&setup, 0), Some(Display::Absent), "nobody yet");
    let touched = Sender { user: User::Active, ..LOADER };
    let turn = setup.exchange(100, touched, (3, 1, &[0x6A]));
    assert_eq!((turn.command, turn.reply.kind()), (None, STATE), "the loader asks for nothing");
    assert_eq!(display(&setup, 100), Some(Display::Loader), "the loader");
    assert_eq!(setup.link.silence(Millis::new(100)), 100, "nothing starts with it");
    assert!(!setup.link.is_user_active(Millis::new(100)), "it has no user");
    setup.poll(200);
    assert_eq!(display(&setup, 699), Some(Display::Firmware), "the firmware");
    assert_eq!(display(&setup, 700), Some(Display::Absent), "silent");
}

#[test]
fn a_change_reaches_both_clients() {
    let mut setup = Setup::default();
    setup.exchange(0, AWAY, (1, 1, &[]));
    assert!(setup.request(0, 1, &[]).is_some(), "both have said Hello");
    let mut now = 10;
    while let Some(values) = setup.news(now) {
        setup.send(now, &packet(0xC2, values.tag(), &[]));
    }
    let mut message = setup.poll(now);
    while message.kind() == 0x42 {
        now = now.strict_add(10);
        message = setup.exchange(now, AWAY, (0xC2, message.tag(), &[])).reply;
    }
    let hardness = |sent: &Packet| read(sent.content()).find(|&(number, _)| number == HARDNESS);
    assert_eq!(setup.request(now, 5, &[5, 0, 1, 0, 0, 0]), Some((0x85, Vec::from([0]))), "the module sets it");
    assert_eq!(setup.news(now).as_ref().and_then(hardness), Some((HARDNESS, 1)), "the module gets it, too");
    message = setup.poll(now.strict_add(10));
    assert_eq!(hardness(&message), Some((HARDNESS, 1)), "and the display board");
    assert_eq!(setup.poll(now.strict_add(20)).kind(), STATE, "one message at a time");
    assert_eq!(setup.poll(now.strict_add(210)), message, "until it is acknowledged");
}

#[test]
fn the_state_asks_a_client_for_its_hello() {
    let mut setup = Setup::default();
    assert_eq!(setup.poll(0).tag(), 0, "the display board has to say Hello");
    setup.exchange(10, AWAY, (1, 1, &[]));
    let tags: Vec<u8> = (2..40)
        .map(|step: u32| setup.poll(step.strict_mul(10)))
        .filter_map(|message| state(&message).map(|_| message.tag()))
        .collect();
    assert!(!tags.is_empty() && tags.iter().all(|&tag| tag == 1), "it has: {tags:?}");
    setup.lose(1_000);
    assert_eq!(setup.poll(1_010).tag(), 0, "a silent one has to say it again");
}

#[test]
fn a_change_of_the_settings_is_told_to_the_program() {
    let mut setup = Setup::default();
    let written = setup.ask(1, 5, &[27, 0, 3, 0, 0, 0]);
    assert!(written.is_changed, "the settings have changed");
    assert_eq!(parts(&written.reply), (0x85, 1, Vec::from([0])), "done");
    assert_eq!(setup.parameters.get(Id::RADIO), 3, "remote control");
    assert!(!setup.repeat(2, 5, &[27, 0, 3, 0, 0, 0]).is_changed, "once");
    let refused = setup.ask(3, 5, &[5, 0, 4, 0, 0, 0]);
    assert_eq!((refused.is_changed, refused.reply.content()), (false, &[4][..]), "no such hardness");
    for (first, name) in [(500_u16, "the identity"), (1_001, "a counter"), (9_001, "a recipe")] {
        let [low, high] = first.to_le_bytes();
        let counter = setup.ask(4, 5, &[low, high, 0, 0, 0, 0]);
        assert_eq!((counter.is_changed, counter.reply.content()), (false, &[4][..]), "{name} cannot be set");
    }
}

#[test]
fn the_display_board_can_do_all_but_an_update() {
    let mut setup = Setup::default();
    setup.poll(0);
    for (kind, content) in [(2, &[0xB0, 7][..]), (6, &[1]), (7, &[1])] {
        assert_eq!(setup.outcome(1, kind, content), (Some(1), None), "{kind}");
    }
}

#[test]
fn the_last_fault_is_kept() {
    let mut setup = Setup::default();
    setup.bench.view.fault = Some(Fault::BoilerSensor);
    setup.bench.view.alarms.set(Alarm::Service, true);
    setup.poll(0);
    assert_eq!(setup.parameters.get(Id::FAULT), 0, "not in standby");
    setup.bench.view.function = Function::Ready;
    setup.poll(1);
    assert_eq!(setup.parameters.get(Id::FAULT), 0x29, "its code");
    let shown = |own: &Setup| own.module_state(2).map(|state| state.fault);
    assert_eq!(shown(&setup), Some(0x29), "the state has it");
    setup.bench.view.fault = None;
    assert_eq!(shown(&setup), Some(0), "the state has no old one");
    setup.bench.view.fault = Some(Fault::LoadTime);
    assert_eq!(shown(&setup), Some(0x40), "a load was on for too long");
    setup.bench.view.fault = None;
    setup.bench.observation.inputs.pb12 = false;
    setup.bench.observation.inputs.is_water_low = true;
    assert_eq!(shown(&setup), Some(0x41), "the tank is full and empty");
    setup.poll(3);
    assert_eq!(setup.parameters.get(Id::FAULT), 0x41, "the last one is kept");
}

#[test]
fn an_update_restarts_only_a_machine_in_standby() {
    let mut setup = Setup { parameters: Parameters::default(), ..Setup::default() };
    for (function, outcome, after) in [
        (Function::Standby, 0, After::Restart),
        (Function::Ready, 1, After::Next),
        (Function::SwitchOff, 1, After::Next),
    ] {
        setup.bench.view.function = function;
        let response = setup.respond(0, 2, &[0xB0, 0x07]);
        assert_eq!(response.after, after, "{function:?}");
        let answer = response.reply.as_ref().map(|reply| (reply.kind(), reply.content().to_vec()));
        assert_eq!(answer, Some((0x82, Vec::from([outcome]))), "{function:?}");
    }
    setup.bench.view.function = Function::Standby;
    setup.storage = Storage::Pending;
    assert_eq!(setup.respond(0, 2, &[0xB0, 0x07]).after, After::Next, "the EEPROM does not have all changes");
    setup.storage = Storage::ReadOnly;
    assert_eq!(setup.respond(0, 2, &[0xB0, 0x07]).after, After::Restart, "one that takes nothing holds up nothing");
    setup.storage = Storage::Stored;
    assert_eq!(setup.parameters.apply(Record::Restore), Ok(()), "a change");
    assert!(setup.parameters.has_changes(), "for the EEPROM");
    assert_eq!(setup.respond(0, 2, &[0xB0, 0x07]).after, After::Next, "it has to be stored first");
}

#[test]
fn a_request_passes_to_the_display_board_and_back() {
    for sender in [AWAY, LOADER] {
        let mut setup = Setup::default();
        assert_eq!(setup.request(0, 7, &[0xF5, 1, 0]), None, "no answer yet");
        let passed = setup.poll(10);
        assert_eq!(parts(&passed), (7, 1, Vec::from([0xF5, 1, 0])), "the next block has it, with a tag of this board");
        assert_eq!(setup.poll(20).kind(), STATE, "the state has its place, too");
        assert_eq!(setup.poll(30), passed, "until the answer is there");
        let turn = setup.exchange(40, sender, (0x87, 1, &[0xF5, 0x81, 0]));
        let answer = Some((0x87, 1, Vec::from([0, 0xF5, 0x81, 0])));
        assert_eq!(turn.delivery.as_ref().map(parts), answer, "{sender:?}: with the tag of the module");
        assert_eq!(turn.reply.kind(), STATE, "it is over");
        let more = setup.exchange(50, sender, (0x87, 1, &[0xF5, 0x81, 0]));
        assert_eq!((more.delivery, more.reply.kind()), (None, STATE), "the answer once");
    }
}

#[test]
fn a_damaged_block_repeats_a_request_soon() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[1]), None, "a request");
    let kinds: Vec<u8> = (1..=4_u32).map(|place| setup.lose(place.strict_mul(10)).reply.kind()).collect();
    assert_eq!(kinds, [7, STATE, 7, STATE], "every second block has it");
}

#[test]
fn an_answer_has_to_fit_its_request() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[1]), None, "a request");
    setup.poll(10);
    for (kind, tag, content) in [(0x87, 0, &[1][..]), (0x87, 9, &[1]), (0x83, 1, &[1]), (0x87, 1, &[0; CONTENT])] {
        let turn = setup.exchange(20, AWAY, (kind, tag, content));
        assert_eq!(turn.delivery, None, "{kind:#X} {tag}, {} bytes", content.len());
    }
    let most = setup.exchange(30, AWAY, (0x87, 1, &[5; CONTENT.strict_sub(1)])).delivery;
    assert_eq!(most.map(|packet| packet.content().len()), Some(CONTENT), "the longest one");
}

#[test]
fn a_silent_display_board_gives_an_answer_after_a_second() {
    let mut setup = Setup::default();
    let answer = |outcome| Some(Vec::from([outcome]));
    let content = |reply: Option<Packet>| reply.map(|own| own.content().to_vec());
    assert_eq!(setup.request(100, 7, &[1]), None, "the first one");
    assert_eq!(setup.request(200, 7, &[2]), Some((0x87, Vec::from([2]))), "there is one place");
    assert_eq!(parts(&setup.poll(300)), (7, 1, Vec::from([1])), "the display board has the first one");
    assert_eq!(setup.link.expire(Millis::new(1_099)), None, "it has its time");
    assert_eq!(setup.poll(1_100).kind(), STATE, "a late request does not go out");
    assert_eq!(content(setup.link.expire(Millis::new(1_100))), answer(3), "it is over");
    assert_eq!(setup.link.expire(Millis::new(1_101)), None, "once");
    assert_eq!(setup.request(1_101, 7, &[2]), None, "the place is free");
    assert_eq!(parts(&setup.poll(1_110)), (7, 2, Vec::from([2])), "for the next one");
    assert_eq!(setup.exchange(1_120, AWAY, (0x87, 1, &[1])).delivery, None, "a late answer is none");
    let right = setup.exchange(1_130, AWAY, (0x87, 2, &[2])).delivery;
    assert_eq!(content(right), Some(Vec::from([0, 2])), "the answer to it");
}

#[test]
fn a_display_board_that_always_asks_still_gets_everything() {
    let mut setup = Setup::default();
    setup.exchange(0, AWAY, (1, 1, &[]));
    setup.poll(1);
    assert_eq!(setup.request(1, 7, &[1]), None, "a request");
    let kinds: Vec<u8> = (2..8).map(|now| setup.ask(now, 9, &[1, 1]).reply.kind()).collect();
    assert_eq!(kinds, [0x89, 7, 0x89, 7, 0x89, 7], "the answer comes first, and then the request");
    assert_eq!(setup.exchange(8, AWAY, (0x87, 1, &[])).reply.kind(), STATE, "nothing else is due");
    let later: Vec<u8> = (202..205).map(|now| setup.ask(now, 9, &[1, 1]).reply.kind()).collect();
    assert_eq!(later, [0x89, 0x42, 0x89], "the values have their place, too");
    assert_eq!(setup.repeat(205, 9, &[1, 1]).reply.kind(), 0x89, "no answer is lost");
}

#[test]
fn a_module_that_is_off_still_reaches_the_display_board() {
    for (sender, radio) in [(AWAY, 0), (LOADER, 0), (LOADER, 2)] {
        let mut setup = Setup { storage: Storage::ReadOnly, ..Setup::default() };
        assert_eq!(setup.parameters.set(Id::RADIO, radio), Ok(()), "the module is turned off");
        for now in [0, 90_000] {
            setup.poll(now);
        }
        assert!(!setup.link.module().is_on(), "it is off");
        assert_eq!(setup.request(90_000, 7, &[1]), None, "a request");
        assert_eq!(parts(&setup.exchange(90_001, sender, (0, 0, &[])).reply), (7, 1, Vec::from([1])), "it goes on");
        let answer = setup.exchange(90_002, sender, (0x87, 1, &[2])).delivery;
        assert_eq!(answer.map(|reply| reply.content().to_vec()), Some(Vec::from([0, 2])), "and so does the answer");
        assert_eq!(setup.respond(90_003, 3, &[0x6A]).command, None, "it controls nothing");
        assert_eq!(setup.respond(90_004, 2, &[0xB0, 7]).after, After::Restart, "the power board takes an update, too");
        assert_eq!(setup.request(90_005, 5, &[27, 0, 1, 0, 0, 0]), Some((0x85, Vec::from([0]))), "a setting");
        setup.poll(90_006);
        assert!(setup.link.module().is_on(), "it turns itself on");
    }
}

#[test]
fn a_silent_module_is_asked_and_then_an_alarm() {
    let mut setup = Setup::default();
    let alarm = |one: &Setup, now| one.module_state(now).map(|own| own.alarms.contains(Alarm::Module));
    assert!(setup.request(0, 1, &[]).is_some(), "a Hello");
    while let Some(values) = setup.news(0) {
        setup.send(0, &packet(0xC2, values.tag(), &[]));
    }
    assert_eq!(setup.news(59_999), None, "nothing new");
    let sign = setup.news(60_000);
    assert_eq!(sign.as_ref().map(|message| (message.kind(), message.content().len())), Some((0x42, 0)), "a question");
    assert_eq!(setup.news(60_200), sign, "again");
    assert_eq!((setup.news(119_999).is_some(), alarm(&setup, 119_999)), (true, Some(false)), "it has its time");
    assert_eq!((setup.news(120_000), alarm(&setup, 120_000)), (None, Some(true)), "it is missing");
    assert!(setup.request(120_001, 9, &[1, 1]).is_some(), "it is back");
    assert_eq!(alarm(&setup, 120_002), Some(false), "the alarm ends");
    let message = setup.link.tell(Millis::new(120_002), &setup.bench.machine(), &setup.parameters);
    assert_eq!(message.tag(), 0, "it has to say Hello again");
}

#[test]
fn the_count_of_the_beans_holds_until_the_module_is_missing() {
    let mut setup = Setup::ready();
    let alarm = |one: &Setup, now| one.module_state(now).map(|own| own.alarms.contains(Alarm::BeansEmpty));
    assert_eq!(alarm(&setup, 0), Some(false), "nobody counts");
    assert_eq!(setup.request(1, 6, &[1]), Some((0x86, Vec::from([0]))), "accepted");
    setup.poll(120_000);
    assert_eq!(alarm(&setup, 120_000), Some(true), "few are left");
    setup.bench.view.function = Function::Drink;
    assert_eq!(alarm(&setup, 120_000), Some(false), "it does not disturb a drink");
    setup.bench.view.function = Function::Ready;
    setup.poll(120_001);
    assert_eq!(alarm(&setup, 120_001), Some(false), "the module is silent");
    setup.request(120_002, 6, &[1]);
    setup.request(120_003, 6, &[0]);
    assert_eq!(alarm(&setup, 120_004), Some(false), "filled up");
    setup.request(120_005, 6, &[1]);
    let refills = |one: &Setup| one.module_state(120_006).map(|own| own.refills);
    assert_eq!((alarm(&setup, 120_006), refills(&setup)), (Some(true), Some(0)), "few again");
    assert_eq!(setup.outcome(120_006, 6, &[0]).0, Some(0), "somebody at the display has filled it up");
    assert_eq!((alarm(&setup, 120_006), refills(&setup)), (Some(false), Some(1)), "the module counts from there on");
}

#[test]
fn a_display_board_with_other_messages_starts_nothing() {
    let mut setup = Setup::default();
    assert_eq!(setup.parameters.set(Id::RADIO, 3), Ok(()), "the permission");
    setup.exchange(0, AWAY, (1, 1, &[]));
    for now in (10..2_000).step_by(10) {
        setup.poll(now);
    }
    assert_eq!(setup.module_state(2_000).map(|own| own.display), Some(Display::Firmware), "it answers");
    assert_eq!(setup.link.silence(Millis::new(2_000)), 2_000, "but it takes no values");
    assert_eq!(setup.request(2_000, 3, &[0x6A]), Some((0x83, Vec::from([6]))), "the machine stays off");
    setup.bench.view.function = Function::Ready;
    assert_eq!(setup.request(2_000, 8, &[1, 1]), Some((0x88, Vec::from([6]))), "no drink");
    assert_eq!(setup.request(2_000, 3, &[0x6B]), Some((0x83, Vec::from([0]))), "it can be turned off");
}

#[test]
fn the_module_needs_the_permission() {
    let mut setup = Setup::ready();
    for (radio, outcome) in [(1, 1), (3, 0)] {
        let now = u32::strict_mul(radio, 1_000);
        assert_eq!(setup.parameters.set(Id::RADIO, radio), Ok(()), "the permission");
        setup.greet(now);
        for (kind, content) in [(8, &[1, 1][..]), (RUN[0], &[0x6B]), (5, &[27, 0, 3, 0, 0, 0])] {
            let response = setup.respond(now, kind, content);
            let answer = response.reply.as_ref().and_then(|reply| reply.content().first().copied());
            assert_eq!(answer, Some(outcome), "{kind} with {radio}");
            assert_eq!(response.command.is_some(), outcome == 0 && kind != 5, "{kind} with {radio}");
        }
    }
    assert_eq!(setup.parameters.set(Id::RADIO, 1), Ok(()), "no permission");
    for (kind, content) in [(9, &[1, 1][..]), (0x0A, &[1, 1]), (5, &[16, 0, 2, 0, 0, 0]), (6, &[0])] {
        let answer = setup.request(4_000, kind, content).and_then(|(_, list)| list.first().copied());
        assert_eq!(answer, Some(0), "{kind} controls nothing");
    }
    assert_eq!(RUN[1], RUN[0] | 0x80, "an answer has the highest bit");
}
