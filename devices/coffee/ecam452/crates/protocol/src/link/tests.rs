use super::{After, Link, Response, SILENCE, Turn};
use crate::{
    packet::Packet,
    test_support::{Bench, packet},
};
use alloc::vec::Vec;
use ecam_display::exchange::{CONTENT, Message, Program, Sender, User};
use ecam_model::{
    checksum::Software,
    command::{Action, Command, Recipe},
    fault::Fault,
    record::Record,
    report::Tank,
    settings::Storage,
    time::Millis,
    units::Millilitres,
    view::Alarm,
};
use ecam_settings::{id::Id, parameters::Parameters};

/// Firmware of a display that nobody touches.
const AWAY: Sender = Sender { program: Program::Firmware, user: User::Away };

/// Loader of the display board.
const LOADER: Sender = Sender { program: Program::Loader, user: User::Away };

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
}

impl Setup {
    /// Send a new request of the display board.
    fn ask(&mut self, now: u32, kind: u8, content: &[u8]) -> Turn {
        self.tag = self.tag.wrapping_add(1);
        self.repeat(now, kind, content)
    }

    /// Send a command of the display board, and get it and its receipt.
    fn command(&mut self, now: u32, content: &[u8]) -> (Option<Command>, Vec<u8>) {
        let turn = self.ask(now, 8, content);
        (turn.command, turn.reply.content().to_vec())
    }

    /// Complete an exchange with a valid block.
    fn exchange(&mut self, now: u32, sender: Sender, (kind, tag, content): (u8, u8, &[u8])) -> Turn {
        let message = Message::new(kind, tag, content).map(|sent| (sender, sent));
        self.link.handle(Millis::new(now.into()), message.as_ref(), &self.bench.machine(), &mut self.parameters)
    }

    /// Complete an exchange with a damaged block, or wait without one.
    fn lose(&mut self, now: u32) -> Turn {
        self.link.handle(Millis::new(now.into()), None, &self.bench.machine(), &mut self.parameters)
    }

    /// Complete an exchange without a message of the display board.
    fn poll(&mut self, now: u32) -> Packet { self.exchange(now, AWAY, (0, 0, &[])).reply }

    /// Send the last request of the display board again.
    fn repeat(&mut self, now: u32, kind: u8, content: &[u8]) -> Turn {
        self.exchange(now, AWAY, (kind, self.tag, content))
    }

    /// Send a request from the radio module, and get the kind, the tag and the
    /// content of its answer.
    fn request(&mut self, now: u32, kind: u8, content: &[u8]) -> Option<(u8, u8, Vec<u8>)> {
        self.respond(now, kind, content).reply.as_ref().map(parts)
    }

    /// Send a request from the radio module.
    fn respond(&mut self, now: u32, kind: u8, content: &[u8]) -> Response {
        let (request, machine) = (packet(kind, content), self.bench.machine());
        self.link.request(Millis::new(now.into()), (&request, self.storage), &machine, &mut self.parameters)
    }
}

impl Default for Setup {
    fn default() -> Self {
        let mut parameters = Parameters::default();
        assert_eq!(parameters.set(Id::RADIO, 1), Ok(()), "the module is on");
        let mut link = Link::default();
        link.supervise(Millis::START, &parameters);
        Self { bench: Bench::default(), link, parameters, storage: Storage::Stored, tag: 0 }
    }
}

/// Get the kind, the tag and the content of a message.
fn parts(message: &Packet) -> (u8, u8, Vec<u8>) { (message.kind(), message.tag(), message.content().to_vec()) }

/// Get the byte of a `message` at `place`.
fn byte(message: &Packet, place: usize) -> Option<u8> { message.content().get(place).copied() }

#[test]
fn a_command_is_done_once_for_its_tag() {
    let mut setup = Setup::default();
    let wanted = Command { action: Action::Start, code: 0x6A, number: 1, ..Command::default() };
    let first = setup.ask(0, 8, &[0x6A, 1]);
    assert_eq!(first.command, Some(wanted), "turn on");
    assert_eq!(parts(&first.reply), (0x88, 1, Vec::from([0, 1, 0])), "the receipt");
    let second = setup.repeat(10, 8, &[0x6A, 1]);
    assert_eq!((second.command, second.reply), (None, first.reply), "only the receipt again");
    assert_eq!(setup.lose(20).reply, first.reply, "also after a damaged block");
    assert_eq!(setup.poll(30).kind(), 0x40, "the display board has it");
    assert_eq!(setup.lose(40).reply.kind(), 0x40, "it does not come back");
    assert_eq!(setup.repeat(50, 8, &[0x6A, 1]).command, None, "the tag still counts");
    assert_eq!(setup.ask(60, 8, &[0x6A, 1]).command, Some(wanted), "the same with another tag");
}

#[test]
fn a_display_board_that_starts_begins_its_tags_anew() {
    let mut setup = Setup::default();
    setup.bench.board.reset = 0x0C00_0000;
    assert!(setup.ask(0, 8, &[6, 5]).command.is_some(), "a command with the tag 1");
    let hello = setup.exchange(10, AWAY, (1, 1, &[])).reply;
    let content = (hello.kind(), hello.tag(), hello.content().len(), byte(&hello, 0), byte(&hello, 4));
    assert_eq!(content, (0x81, 1, 5, Some(2), Some(0x30)), "versions and the cause of the reset");
    assert_eq!(setup.exchange(20, AWAY, (1, 1, &[])).reply, hello, "again");
    assert!(setup.exchange(30, AWAY, (8, 1, &[6, 5])).command.is_some(), "the tag 1 is free");
}

#[test]
fn an_answer_ends_with_the_link() {
    let mut setup = Setup::default();
    assert_eq!(setup.ask(0, 8, &[6, 5]).reply.kind(), 0x88, "the receipt");
    assert_eq!(setup.lose(SILENCE.strict_sub(1)).reply.kind(), 0x88, "the display board may still wait");
    assert_eq!(setup.lose(SILENCE).reply.kind(), 0x40, "it is silent");
    let late = setup.repeat(10_000, 8, &[6, 5]);
    assert_eq!((late.command, late.reply.kind()), (None, 0x88), "a request that comes back is not done twice");
}

/// Send 20 commands through a line that damages each block whose bit in `noise`
/// is set, for both directions. Get the numbers of the actions that the program
/// gets, and those with a receipt.
fn converse(noise: u32) -> (Vec<u8>, Vec<u8>) {
    let mut setup = Setup::default();
    let (mut done, mut confirmed) = (Vec::new(), Vec::new());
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
        let request = Message::new(8, number, &[6, number]).unwrap_or(Message::NONE);
        let mut block = request.to_block(AWAY, &mut Software);
        damage(&mut block);
        let received = Message::read(&block, &mut Software);
        damage(&mut reply);
        // Both directions are at the same time.
        let answer = Message::read(&reply, &mut Software).map(|(_, message)| message);
        let (machine, parameters) = (setup.bench.machine(), &mut setup.parameters);
        let turn = setup.link.handle(Millis::new(now.into()), received.as_ref(), &machine, parameters);
        done.extend(turn.command.map(|command| command.number));
        reply = turn.reply.to_message().to_block(Sender::default(), &mut Software);
        if answer.is_some_and(|message| message.kind() == 0x88 && message.tag() == number) {
            confirmed.push(number);
            number = number.strict_add(1);
        }
    }
    (done, confirmed)
}

#[test]
fn damaged_blocks_neither_lose_nor_double_a_command() {
    let all: Vec<u8> = (1..=20).collect();
    // Patterns of 16 blocks that leave some of each direction whole.
    for half in (0..0x1_0000_u32).step_by(67) {
        let noise = half | half.strict_shl(16);
        if noise & 0x5555_5555 == 0x5555_5555 || noise & 0xAAAA_AAAA == 0xAAAA_AAAA {
            continue;
        }
        assert_eq!(converse(noise), (all.clone(), all.clone()), "{half:#X}");
    }
}

#[test]
fn a_damaged_block_does_nothing() {
    let mut setup = Setup::default();
    let turn = setup.lose(5);
    assert_eq!((turn.command, turn.delivery, turn.reply.kind()), (None, None, 0x40), "the state");
    assert_eq!(setup.link.silence(Millis::new(5)), 5, "it is no sign of life");
}

#[test]
fn unknown_requests_get_no_answer() {
    let mut setup = Setup::default();
    for (kind, content) in [(9, &[][..]), (7, &[1]), (1, &[1]), (8, &[6]), (0x40, &[]), (4, &[1, 0, 41]), (2, &[1])] {
        let turn = setup.ask(1, kind, content);
        assert_eq!((turn.command, turn.reply.kind()), (None, 0x40), "{kind:#X}");
    }
}

#[test]
fn a_function_has_to_exist() {
    let mut setup = Setup::default();
    assert_eq!(setup.command(0, &[0x7A, 1]), (None, Vec::from([1, 1, 0])), "refused");
    assert!(setup.command(1, &[0x79, 1]).0.is_some(), "the last one");
}

#[test]
fn a_recipe_belongs_to_its_command() {
    let mut setup = Setup::default();
    setup.bench.report.tank = Tank { capacity: Millilitres::new(710), left: Millilitres::new(710) };
    let recipe = Recipe { coffee: Millilitres::new(40), cups: 1, ..Recipe::default() };
    for (number, action) in [(1, Action::Start), (2, Action::Learn), (7, Action::Check), (8, Action::StartChecked)] {
        let sent = setup.command(0, &[6, number, 1, 0, 40, 30, 1]);
        let command = Command { action, code: 6, number, recipe: Some(recipe), ..Command::default() };
        assert_eq!(sent, (Some(command), Vec::from([0, number, 0])), "action {number}");
    }
    for (number, action) in [(0, Action::None), (3, Action::More), (4, Action::Confirm), (5, Action::Stop)] {
        let sent = setup.command(0, &[6, number, 50, 1]);
        let command = Command { action, code: 6, number, ..Command::default() };
        assert_eq!(sent, (Some(command), Vec::from([0, number, 0])), "action {number}: no recipe");
    }
}

#[test]
fn an_invalid_recipe_is_reported() {
    let mut setup = Setup::default();
    let invalid = Command { action: Action::Start, code: 6, errors: 1, number: 1, ..Command::default() };
    let sent = setup.command(0, &[6, 1, 50, 1, 2, 3]);
    assert_eq!(sent, (Some(invalid), Vec::from([0, 1, 1])), "without a recipe");
    assert_eq!(setup.command(2, &[6, 5]).1, [0, 5, 1], "a stop is no recipe");
    assert_eq!(setup.command(3, &[6, 7]).1, [0, 7, 0], "until the next one, also an empty one");
    assert_eq!(setup.command(4, &[6, 7, 99]).1, [0, 7, 1], "invalid again");
    assert_eq!(setup.command(5, &[0x65, 4]).1, [0, 4, 0], "or the service");
}

#[test]
fn a_recipe_is_checked_with_its_receipt() {
    let mut setup = Setup::default();
    setup.bench.observation.inputs.is_full_sure = true;
    setup.bench.report.tank = Tank { capacity: Millilitres::new(710), left: Millilitres::new(300) };
    // Water of 294 and of 295 ml, which takes 6 ml more.
    for (water, errors) in [(294, 0), (295, 2), (704, 2), (705, 0x12)] {
        let [high, low] = u16::to_be_bytes(water);
        let (command, receipt) = setup.command(0, &[5, 7, 15, high, low]);
        assert_eq!(receipt, [0, 7, errors], "{water} ml, at once");
        assert_eq!(command.map(|check| check.errors), Some(errors), "{water} ml, for the program");
        assert_eq!(setup.command(1, &[5, 1, 15, high, low]).1, [0, 1, 0], "{water} ml: a start only looks at values");
    }
}

#[test]
fn the_active_user_ends_with_the_link() {
    let mut setup = Setup::default();
    let at = Millis::new;
    let active = Sender { user: User::Active, ..AWAY };
    assert!(!setup.link.is_user_active(at(0)), "nobody yet");
    let _touched = setup.exchange(100, active, (0, 0, &[]));
    assert!(setup.link.is_user_active(at(599)), "the last block said so");
    assert!(!setup.link.is_user_active(at(600)), "the display board is silent");
    assert_eq!(setup.link.silence(at(600)), SILENCE, "for 500 ms");
    let _again = (setup.exchange(700, active, (8, 1, &[6, 5])), setup.exchange(710, AWAY, (0, 0, &[])));
    assert!(!setup.link.is_user_active(at(710)), "the user left");
}

#[test]
fn a_loader_is_no_display_board_that_works() {
    let mut setup = Setup::default();
    setup.poll(100);
    let touched = Sender { user: User::Active, ..LOADER };
    let turn = setup.exchange(500, touched, (8, 1, &[6, 1]));
    assert_eq!((turn.command, turn.reply.kind()), (None, 0x40), "it asks for nothing");
    assert_eq!(setup.link.silence(Millis::new(600)), 500, "nothing starts with it");
    assert!(!setup.link.is_user_active(Millis::new(500)), "it has no user");
}

#[test]
fn the_display_reads_and_writes_parameters() {
    let mut setup = Setup::default();
    let read = setup.ask(0, 4, &[50, 0, 2]).reply;
    assert_eq!(parts(&read), (0x84, 1, Vec::from([50, 0, 3, 0, 0, 0, 44, 0, 0, 0])), "two values");
    let written = setup.ask(1, 5, &[45, 0, 3, 0, 0, 0]);
    assert!(written.is_changed, "the settings have changed");
    assert_eq!(parts(&written.reply), (0x85, 2, Vec::from([45, 0, 0])), "with the permission");
    assert!(setup.parameters.settings().is_remote, "for remote control");
    assert!(!setup.repeat(2, 5, &[45, 0, 3, 0, 0, 0]).is_changed, "once");
    assert!(setup.ask(3, 5, &[205, 0, 1, 0, 0, 0]).is_changed, "it may change the identity");
}

#[test]
fn the_display_needs_no_permission() {
    let mut setup = Setup::default();
    let on = setup.ask(0, 3, &[1]);
    let wanted = Command { action: Action::Start, code: 0x6A, number: 1, ..Command::default() };
    assert_eq!((on.command, parts(&on.reply)), (Some(wanted), (0x83, 1, Vec::from([0]))), "on");
    let restart = setup.ask(1, 2, &[0xB0, 7]).reply;
    assert_eq!(parts(&restart), (0x82, 2, Vec::from([1])), "but it cannot restart the chip");
}

#[test]
fn the_last_fault_is_kept() {
    let mut setup = Setup::default();
    setup.bench.report.fault = Some(Fault::BoilerSensor);
    setup.bench.view.alarms.set(Alarm::Service, true);
    setup.poll(0);
    assert_eq!(setup.parameters.get(Id::FAULT), 0, "not in standby");
    setup.bench.view.function = 0x67;
    setup.poll(1);
    assert_eq!(setup.parameters.get(Id::FAULT), 0x29, "the code of the original");
}

#[test]
fn learned_amounts_stay_until_the_next_recipe() {
    let mut setup = Setup::default();
    let has_amounts = |one: &mut Setup, now| byte(&one.poll(now), 38) == Some(1);
    let _learn = setup.ask(0, 8, &[5, 2, 15, 0, 100]);
    setup.bench.view.function = 5;
    assert!(has_amounts(&mut setup, 1), "during the beverage");
    setup.bench.view.function = 0x67;
    assert!(has_amounts(&mut setup, 2), "after it");
    let _stop = setup.ask(3, 8, &[5, 5]);
    assert!(has_amounts(&mut setup, 4), "a command without a recipe");
    setup.bench.view.function = 0x6B;
    assert!(!has_amounts(&mut setup, 5), "switching off ends it");
    let _again = setup.ask(6, 8, &[5, 2]);
    assert!(has_amounts(&mut setup, 7), "again");
    let _check = setup.ask(8, 8, &[5, 7]);
    assert!(!has_amounts(&mut setup, 9), "the next recipe ends it");
}

#[test]
fn a_command_of_the_ready_machine_forgets_the_last_pump_job() {
    let mut setup = Setup::default();
    setup.bench.view.function = 0x67;
    setup.bench.report.pulses = 0x0123;
    setup.bench.report.dispensed = Millilitres::new(0x0045);
    let pumped = |one: &Setup| {
        let message = one.link.state(&one.bench.machine(), &one.parameters);
        message.content().get(29..31).and_then(|bytes| bytes.first_chunk()).copied().map(u16::from_le_bytes)
    };
    assert_eq!(pumped(&setup), Some(0x0045), "the last job");
    let _check = setup.ask(0, 8, &[5, 7]);
    assert_eq!(pumped(&setup), Some(0x0045), "a check starts nothing");
    let _start = setup.ask(0, 8, &[5, 1]);
    assert_eq!(pumped(&setup), Some(0), "a start does");
    setup.bench.report.pulses = 1;
    setup.poll(0);
    assert_eq!(pumped(&setup), Some(0x0045), "until the next job");
}

#[test]
fn an_update_restarts_only_a_machine_in_standby() {
    let mut setup = Setup { parameters: Parameters::default(), ..Setup::default() };
    for (function, outcome, after) in [(0x69, 0, After::Restart), (0x67, 1, After::Next), (0x6B, 1, After::Next)] {
        setup.bench.view.function = function;
        let response = setup.respond(0, 2, &[0xB0, 0x07]);
        assert_eq!(response.after, after, "{function:#X}");
        assert_eq!(response.reply.as_ref().map(parts), Some((0x82, 9, Vec::from([outcome]))), "{function:#X}");
    }
    setup.bench.view.function = 0x69;
    for content in [&[][..], &[0xB0], &[0xB0, 7, 0], &[7, 0xB0]] {
        assert_eq!(setup.respond(0, 2, content), Response::default(), "{content:?}");
    }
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
        assert_eq!(setup.poll(20).kind(), 0x40, "the state has its place, too");
        assert_eq!(setup.poll(30), passed, "until the answer is there");
        let turn = setup.exchange(40, sender, (0x87, 1, &[0xF5, 0x81, 0]));
        let answer = Some((0x87, 9, Vec::from([0, 0xF5, 0x81, 0])));
        assert_eq!(turn.delivery.as_ref().map(parts), answer, "{sender:?}: with the tag of the module");
        assert_eq!(turn.reply.kind(), 0x40, "it is over");
        let more = setup.exchange(50, sender, (0x87, 1, &[0xF5, 0x81, 0]));
        assert_eq!((more.delivery, more.reply.kind()), (None, 0x40), "the answer once");
    }
}

#[test]
fn a_damaged_block_repeats_a_request_soon() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[1]), None, "a request");
    let kinds: Vec<u8> = (1..=4_u32).map(|place| setup.lose(place.strict_mul(10)).reply.kind()).collect();
    assert_eq!(kinds, [7, 0x40, 7, 0x40], "every second block has it");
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
    let answer = |outcome| Some((0x87, 9, Vec::from([outcome])));
    assert_eq!(setup.request(100, 7, &[1]), None, "the first one");
    assert_eq!(setup.request(200, 7, &[2]), answer(2), "there is one place");
    assert_eq!(parts(&setup.poll(300)), (7, 1, Vec::from([1])), "the display board has the first one");
    assert_eq!(setup.link.expire(Millis::new(1_099)), None, "it has its time");
    assert_eq!(setup.poll(1_100).kind(), 0x40, "a late request does not go out");
    assert_eq!(setup.link.expire(Millis::new(1_100)).as_ref().map(parts), answer(3), "it is over");
    assert_eq!(setup.link.expire(Millis::new(1_101)), None, "once");
    assert_eq!(setup.request(1_101, 7, &[2]), None, "the place is free");
    assert_eq!(parts(&setup.poll(1_110)), (7, 2, Vec::from([2])), "for the second one");
    assert_eq!(setup.exchange(1_120, AWAY, (0x87, 1, &[1])).delivery, None, "a late answer is none");
    let right = setup.exchange(1_130, AWAY, (0x87, 2, &[2])).delivery;
    assert_eq!(right.as_ref().map(parts), Some((0x87, 9, Vec::from([0, 2]))), "the answer to the second one");
}

#[test]
fn a_display_board_that_always_asks_still_gets_a_request() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[1]), None, "a request");
    let kinds: Vec<u8> = (1..=4).map(|now| setup.ask(now, 4, &[50, 0, 1]).reply.kind()).collect();
    assert_eq!(kinds, [0x84, 7, 0x84, 7], "the answer comes first, and then the request");
    assert_eq!(setup.repeat(5, 4, &[50, 0, 1]).reply.kind(), 0x84, "no answer is lost");
}

#[test]
fn the_display_can_write_to_the_module() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[1]), None, "a request");
    setup.poll(1);
    let news = setup.exchange(2, AWAY, (0x41, 3, &[1, 2])).delivery;
    assert_eq!(news.as_ref().map(parts), Some((0x41, 0, Vec::from([1, 2]))), "news");
    let answer = setup.exchange(3, AWAY, (0x87, 1, &[])).delivery;
    assert_eq!(answer.as_ref().map(parts), Some((0x87, 9, Vec::from([0]))), "do not take the place of the answer");
}

#[test]
fn a_module_that_is_off_still_reaches_the_display_board() {
    for (sender, radio) in [(AWAY, 0), (LOADER, 0), (LOADER, 2)] {
        let mut setup = Setup { storage: Storage::ReadOnly, ..Setup::default() };
        assert_eq!(setup.parameters.set(Id::RADIO, radio), Ok(()), "the module is turned off");
        assert_eq!(setup.request(0, 7, &[1]), None, "a request");
        assert!(!setup.link.module().is_on(), "it is off");
        assert_eq!(parts(&setup.exchange(1, sender, (0, 0, &[])).reply), (7, 1, Vec::from([1])), "it goes on");
        let answer = setup.exchange(2, sender, (0x87, 1, &[2])).delivery;
        assert_eq!(answer.as_ref().map(parts), Some((0x87, 9, Vec::from([0, 2]))), "and so does the answer");
        assert_eq!(setup.respond(3, 3, &[1]).command, None, "it controls nothing");
        assert_eq!(setup.respond(4, 2, &[0xB0, 7]).after, After::Restart, "the power board takes an update, too");
        assert_eq!(setup.request(5, 5, &[45, 0, 1, 0, 0, 0]), Some((0x85, 9, Vec::from([45, 0, 0]))), "a setting");
        setup.poll(6);
        assert!(setup.link.module().is_on(), "it turns itself on");
    }
}

#[test]
fn a_silent_module_is_an_alarm() {
    let mut setup = Setup::default();
    let alarms = |one: &mut Setup, now| byte(&one.poll(now), 8);
    assert_eq!(alarms(&mut setup, 0), Some(0x20), "nothing was read from the EEPROM");
    assert_eq!(alarms(&mut setup, 119_999), Some(0x20), "the module has its time");
    assert_eq!(alarms(&mut setup, 120_000), Some(0x24), "it is missing");
    assert!(setup.request(120_001, 4, &[50, 0, 1]).is_some(), "it is back");
    assert_eq!(alarms(&mut setup, 120_002), Some(0x20), "the alarm ends");
}

#[test]
fn the_count_of_the_beans_holds_for_two_minutes() {
    let mut setup = Setup::default();
    let alarm = |one: &mut Setup, now| byte(&one.poll(now), 5).map(|bits| bits & 0x20);
    let done = Some((0x86, 9, Vec::from([0])));
    setup.bench.view.function = 0x67;
    assert_eq!(alarm(&mut setup, 0), Some(0), "nobody counts");
    assert_eq!(setup.request(1, 6, &[1]), done, "accepted");
    assert_eq!(alarm(&mut setup, 120_000), Some(0x20), "few are left");
    let known = setup.link.state(&setup.bench.machine(), &setup.parameters);
    assert_eq!(byte(&known, 5), Some(0), "the module knows it itself");
    assert_eq!(alarm(&mut setup, 120_001), Some(0), "the module is silent");
    assert_eq!(setup.request(120_002, 6, &[1]), done, "again");
    assert_eq!(setup.request(120_003, 6, &[0]), done, "enough");
    assert_eq!(alarm(&mut setup, 120_004), Some(0), "filled up");
}

#[test]
fn the_module_says_hello() {
    let mut setup = Setup::default();
    setup.bench.board.reset = 0x0C00_0000;
    let hello = setup.request(0, 1, &[]);
    let content = hello.map(|(kind, tag, list)| (kind, tag, list.len(), list.first().copied(), list.last().copied()));
    assert_eq!(content, Some((0x81, 9, 5, Some(2), Some(0x30))), "versions and the cause of the reset");
}

#[test]
fn the_module_needs_the_permission() {
    let mut setup = Setup::default();
    for (kind, content, code, refused, done) in [
        (3, &[1][..], 0x6A, &[1][..], &[0][..]),
        (3, &[0], 0x6B, &[1], &[0]),
        (8, &[0x6A, 1], 0x6A, &[1, 1, 0], &[0, 1, 0]),
    ] {
        assert_eq!(setup.parameters.set(Id::RADIO, 1), Ok(()), "no permission");
        let first = setup.respond(0, kind, content);
        let answer = kind | 0x80;
        assert_eq!(first.command, None, "{code:#X}");
        assert_eq!(first.reply.as_ref().map(parts), Some((answer, 9, refused.to_vec())), "{code:#X}");
        assert_eq!(setup.parameters.set(Id::RADIO, 3), Ok(()), "the permission");
        let allowed = setup.respond(0, kind, content);
        let command = Command { action: Action::Start, code, number: 1, ..Command::default() };
        assert_eq!(allowed.command, Some(command), "{code:#X}");
        assert_eq!(allowed.reply.as_ref().map(parts), Some((answer, 9, done.to_vec())), "{code:#X}");
    }
    assert_eq!(setup.respond(0, 3, &[2]), Response::default(), "no such direction");
}

#[test]
fn the_module_reads_and_writes_parameters() {
    let mut setup = Setup::default();
    let one = setup.request(0, 4, &[50, 0, 1]);
    assert_eq!(one, Some((0x84, 9, Vec::from([50, 0, 3, 0, 0, 0]))), "the hardness");
    assert_eq!(setup.request(0, 4, &[50, 0, 40]).map(|(.., list)| list.len()), Some(162), "the most values");
    assert_eq!(
        setup.request(0, 4, &[0xFF, 0xFF, 2]).map(|(.., list)| list),
        Some(Vec::from([0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0,])),
        "there is nothing behind the last identifier"
    );
    for content in [&[50, 0, 0][..], &[50, 0, 41], &[50, 0]] {
        assert_eq!(setup.respond(0, 4, content), Response::default(), "{content:?}");
    }
    let outcome = |response: &Response| response.reply.as_ref()?.content().last().copied();
    let written = setup.respond(0, 5, &[50, 0, 2, 0, 0, 0]);
    assert_eq!((written.is_changed, outcome(&written)), (true, Some(0)), "stored");
    let refused = setup.respond(0, 5, &[50, 0, 4, 0, 0, 0]);
    assert_eq!((refused.is_changed, outcome(&refused)), (false, Some(1)), "no such hardness");
    assert_eq!(setup.parameters.get(Id::HARDNESS), 2, "the first value stays");
    let permission = setup.respond(0, 5, &[45, 0, 3, 0, 0, 0]);
    assert_eq!((permission.is_changed, outcome(&permission)), (true, Some(1)), "a part is refused");
    assert_eq!(setup.parameters.get(Id::RADIO), 1, "the module cannot allow itself to control the machine");
}

#[test]
fn the_module_cannot_change_the_identity() {
    let mut setup = Setup::default();
    let before = Id::IDENTITY.map(|id| setup.parameters.get(id));
    for number in 0..5_u8 {
        let written = setup.respond(0, 5, &[205_u8.strict_add(number), 0, 1, 0, 0, 0]);
        assert!(!written.is_changed, "part {number}");
        assert_eq!(written.reply.as_ref().and_then(|reply| reply.content().last()), Some(&1), "refused");
    }
    assert_eq!(Id::IDENTITY.map(|id| setup.parameters.get(id)), before, "it stays");
}
