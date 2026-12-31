use super::{After, Link, Response, SILENCE, Turn};
use crate::{
    check::Check,
    frame::Frame,
    packet::Packet,
    test_support::{Bench, frame, packet},
};
use alloc::vec::Vec;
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
}

impl Setup {
    /// Give an exchange up.
    fn abort(&mut self, now: u32) -> Turn {
        self.link.handle(Millis::new(now.into()), None, &self.bench.machine(), &mut self.parameters, &mut Software)
    }

    /// Complete an exchange with a request whose check value is wrong.
    fn damage(&mut self, now: u32) -> Turn {
        let mut damaged = Frame::empty();
        for &byte in frame(0xF0, &[2, 0x6A, 1]).bytes().iter().rev().skip(1).rev().chain(&[0]) {
            damaged.append(byte);
        }
        self.link.handle(
            Millis::new(now.into()),
            Some(&damaged),
            &self.bench.machine(),
            &mut self.parameters,
            &mut Software,
        )
    }

    /// Complete an exchange with the request `content`.
    fn exchange(&mut self, now: u32, content: &[u8]) -> Turn {
        let request = frame(0xF0, content);
        self.link.handle(
            Millis::new(now.into()),
            Some(&request),
            &self.bench.machine(),
            &mut self.parameters,
            &mut Software,
        )
    }

    /// Poll and get the bytes of the next reply without its check value.
    fn poll(&mut self, now: u32) -> Vec<u8> { content(&self.exchange(now, &[0, 0]).reply) }

    /// Send a request from the radio module, and get the kind, the tag and the
    /// content of its answer.
    fn request(&mut self, now: u32, kind: u8, content: &[u8]) -> Option<(u8, u8, Vec<u8>)> {
        self.respond(now, kind, content).reply.as_ref().map(parts)
    }

    /// Send a request from the radio module.
    fn respond(&mut self, now: u32, kind: u8, content: &[u8]) -> Response {
        let (request, machine) = (packet(kind, content), self.bench.machine());
        let stored = (&request, self.storage);
        self.link.request(Millis::new(now.into()), stored, &machine, &mut self.parameters, &mut Software)
    }
}

impl Default for Setup {
    fn default() -> Self {
        let mut parameters = Parameters::default();
        assert_eq!(parameters.set(Id::RADIO, 1), Ok(()), "the module is on");
        let mut link = Link::default();
        link.supervise(Millis::START, &parameters);
        Self { bench: Bench::default(), link, parameters, storage: Storage::Stored }
    }
}

/// Get the kind, the tag and the content of a message.
fn parts(message: &Packet) -> (u8, u8, Vec<u8>) { (message.kind(), message.tag(), message.content().to_vec()) }

/// Get the bytes in front of the check value of `reply`.
fn content(reply: &Frame) -> Vec<u8> { reply.content(Check::Crc, &mut Software).map_or_default(<[u8]>::to_vec) }

/// Get the type and the action of a status frame.
fn receipt(reply: &Frame) -> (u8, u8) {
    let bytes = reply.bytes();
    (bytes.get(2).copied().unwrap_or_default(), bytes.get(4).copied().unwrap_or_default())
}

/// Get `inner` as the content of a frame of the control board.
fn tunnelled(inner: &Frame) -> Vec<u8> { [&[3], inner.bytes()].concat() }

#[test]
fn an_action_is_acknowledged_exactly_once() {
    let mut setup = Setup::default();
    let turn = setup.exchange(0, &[2, 0x6A, 1]);
    assert_eq!(
        turn.command,
        Some(Command { action: Action::Start, code: 0x6A, number: 1, ..Command::default() }),
        "turn on"
    );
    assert_eq!(receipt(&turn.reply), (1, 1), "the next status has the action");
    assert_eq!(receipt(&setup.exchange(20, &[0, 0]).reply), (1, 0), "the one after it has none");
}

#[test]
fn a_lost_receipt_is_repeated() {
    let mut setup = Setup::default();
    assert_eq!(receipt(&setup.exchange(0, &[2, 6, 5]).reply), (1, 5), "the receipt");
    let turn = setup.abort(40);
    assert_eq!((turn.command, receipt(&turn.reply)), (None, (1, 5)), "again, without the command");
    assert_eq!(receipt(&setup.damage(60).reply), (1, 5), "also after a damaged request");
    assert_eq!(receipt(&setup.exchange(80, &[0, 0]).reply), (1, 0), "then it is done");
    assert_eq!(receipt(&setup.abort(120).reply), (1, 0), "and does not come back");
}

#[test]
fn a_damaged_request_does_nothing() {
    let mut setup = Setup::default();
    let turn = setup.damage(5);
    assert_eq!((turn.command, receipt(&turn.reply)), (None, (1, 0)), "no command and no receipt");
    assert_eq!(setup.link.silence(Millis::new(5)), 5, "it is no sign of life");
}

#[test]
fn unknown_requests_get_a_fresh_status() {
    let mut setup = Setup::default();
    let status = setup.poll(0);
    assert_eq!(status.len(), 16, "without the check value");
    for request in [&[4, 1, 2][..], &[2, 0x7A, 1], &[255, 0], &[3, 0], &[2, 6], &[3, 0x0D, 200, 0x75, 0x0F, 0, 0]] {
        let turn = setup.exchange(1, request);
        assert_eq!((turn.command, content(&turn.reply)), (None, status.clone()), "{request:?}");
    }
}

#[test]
fn a_recipe_belongs_to_its_command() {
    let mut setup = Setup::default();
    setup.bench.report.tank = Tank { capacity: Millilitres::new(710), left: Millilitres::new(710) };
    let recipe = Recipe { coffee: Millilitres::new(40), cups: 1, ..Recipe::default() };
    for (action, expected) in [(1, Action::Start), (2, Action::Learn), (7, Action::Check), (8, Action::StartChecked)] {
        let turn = setup.exchange(0, &[2, 6, action, 1, 0, 40, 30, 1]);
        let command = Command { action: expected, code: 6, number: action, recipe: Some(recipe), ..Command::default() };
        assert_eq!(turn.command, Some(command), "action {action}");
    }
    for (action, expected) in [(0, Action::None), (3, Action::More), (4, Action::Confirm), (5, Action::Stop)] {
        let turn = setup.exchange(0, &[2, 6, action, 50, 1]);
        assert_eq!(
            turn.command,
            Some(Command { action: expected, code: 6, number: action, ..Command::default() }),
            "action {action}"
        );
        assert_eq!(turn.reply.bytes().get(15), Some(&0), "its parameters do not matter");
    }
}

#[test]
fn an_invalid_recipe_is_reported() {
    let mut setup = Setup::default();
    let turn = setup.exchange(0, &[2, 6, 1, 50, 1, 2, 3]);
    assert_eq!(
        turn.command,
        Some(Command { action: Action::Start, code: 6, errors: 1, number: 1, ..Command::default() }),
        "without a recipe"
    );
    assert_eq!(turn.reply.bytes().get(15), Some(&1), "at once");
    assert_eq!(setup.poll(1).get(15), Some(&1), "and later");
    assert_eq!(setup.exchange(2, &[2, 6, 5]).reply.bytes().get(15), Some(&1), "a stop is no recipe");
    assert_eq!(setup.exchange(3, &[2, 6, 7]).reply.bytes().get(15), Some(&0), "until the next one, also an empty one");
    let _invalid = setup.exchange(4, &[2, 6, 7, 99]);
    assert_eq!(setup.exchange(5, &[2, 0x65, 4]).reply.bytes().get(15), Some(&0), "or the service");
}

#[test]
fn the_active_user_ends_with_the_link() {
    let mut setup = Setup::default();
    let at = Millis::new;
    assert!(!setup.link.is_user_active(at(0)), "nobody yet");
    let _active = setup.exchange(100, &[0, 1]);
    assert!(setup.link.is_user_active(at(599)), "the last poll said so");
    assert!(!setup.link.is_user_active(at(600)), "the control board is silent");
    assert_eq!(setup.link.silence(at(600)), SILENCE, "for 500 ms");
    let _stop = setup.exchange(5_000, &[2, 6, 5]);
    assert!(!setup.link.is_user_active(at(5_000)), "another frame does not bring the user back");
    let _polls = (setup.exchange(5_010, &[1, 1]), setup.exchange(5_020, &[1, 0]));
    assert!(!setup.link.is_user_active(at(5_020)), "the user left");
}

#[test]
fn a_stop_is_executed_while_a_request_waits() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[0xA4]), None, "a request");
    setup.link.remind(Millis::START);
    let turn = setup.exchange(10, &[2, 6, 5]);
    assert_eq!(turn.command.map(|command| command.action), Some(Action::Stop), "the machine stops");
    assert_eq!(receipt(&turn.reply), (1, 5), "the control board knows it");
    assert_eq!(setup.poll(20).get(5), Some(&0xA4), "then the request follows");
}

#[test]
fn a_lost_request_is_repeated() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[0xA4]), None, "a request");
    let first = setup.poll(10);
    assert_eq!(content(&setup.abort(50).reply), first, "the exchange was given up");
    assert_eq!(content(&setup.abort(400).reply), first, "still within the time for an answer");
    for now in [510, 5_000] {
        assert_eq!(setup.abort(now).reply.bytes().get(2), Some(&1), "{now} ms: a status, no old request");
    }
}

#[test]
fn a_control_board_that_comes_back_gets_the_present_state() {
    let mut setup = Setup::default();
    setup.bench.view.function = 7;
    assert!(setup.exchange(0, &[0, 0]).reply.bytes().contains(&7), "a beverage");
    setup.bench.view.function = 0x69;
    assert!(setup.abort(10_000).reply.bytes().contains(&0x69), "standby");
}

#[test]
fn the_control_board_reads_and_writes_parameters() {
    let mut setup = Setup::default();
    let turn = setup.exchange(0, &tunnelled(&frame(0x0D, &[0x90, 0x0F, 0, 45, 0, 0, 0, 3])));
    assert!(turn.is_changed, "the settings have changed");
    assert_eq!(setup.parameters.get(Id::RADIO), 1, "without the permission");
    let written = [0xF0, 0x0D, 3, 0xD0, 8, 0x90, 0x0F, 0, 45, 1];
    assert!(content(&turn.reply).starts_with(&written), "the reply has the answer");
    let plain = setup.exchange(0, &tunnelled(&frame(0x0A, &[0x90, 0x0F, 0, 45, 0, 0, 0, 3])));
    assert_eq!(content(&plain.reply).get(9), Some(&0), "another header");
    assert!(setup.parameters.settings().is_remote, "may give the permission");
    for opcode in [0x95, 0xA1, 0xA2] {
        let read = setup.exchange(1, &tunnelled(&frame(0x0A, &[opcode, 0x0F, 0, 50, 2])));
        let expected = [0xF0, 0x14, 3, 0xA0, 0x0F, opcode, 0x0F, 0, 50, 0, 0, 0, 3, 0, 0, 0, 44];
        assert!(content(&read.reply).starts_with(&expected), "{opcode:#X}: {:?}", read.reply);
    }
}

#[test]
fn requests_of_the_service_get_the_status() {
    let mut setup = Setup::default();
    for content in
        [&[0x84, 0x0F, 2, 1][..], &[0x75, 0x0F], &[0x77, 0x0F], &[0x7A, 0x0F], &[0x8A, 0x0F], &[0x8B, 0x0F], &[
            0xF5, 0x0F, 0xB0, 7,
        ]]
    {
        let turn = setup.exchange(0, &tunnelled(&frame(0x0D, content)));
        assert_eq!((turn.command, receipt(&turn.reply)), (None, (1, 0)), "{content:X?} is no request of it");
    }
}

#[test]
fn the_control_board_gets_the_settings_that_it_starts_with() {
    let mut setup = Setup::default();
    let inner = frame(0x0B, &[0xA1, 0x0F, 0, 0x3D, 5]);
    assert_eq!(inner.bytes(), [0x0B, 8, 0xA1, 0x0F, 0, 0x3D, 5, 0x29, 0xA8], "recorded from the machine");
    let turn = setup.exchange(0, &tunnelled(&inner));
    let answer = [
        0xF0, 0x20, 3, 0xB0, 0x1B, 0xA1, 0x0F, 0, 0x3D, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0x1D, 0, 0, 0, 0, 0, 0, 0, 0,
        0x92, 0x0E, 0xBD, 0xFB,
    ];
    assert_eq!(turn.reply.bytes(), answer, "the answer of the original");
}

#[test]
fn a_change_is_announced_until_it_is_acknowledged() {
    let mut setup = Setup::default();
    let written = setup.respond(0, 5, &[45, 0, 1, 0, 0, 0]);
    assert!(written.is_changed, "the module changes a setting");
    let notice = [0xF0, 0x0B, 3, 0x0C, 6, 0xEC, 0xF0, 0x20, 0xBF, 0x8F];
    assert_eq!(setup.poll(10), notice, "the notice of the original");
    assert_eq!(setup.poll(20).get(2), Some(&1), "the status");
    assert_eq!(setup.poll(510), notice, "again");
    let turn = setup.exchange(520, &tunnelled(&frame(0xD0, &[0xEC, 0xF0, 0x20])));
    assert_eq!(receipt(&turn.reply), (1, 0), "it is acknowledged");
    assert_eq!(setup.poll(2_000).get(2), Some(&1), "for good");
}

#[test]
fn a_notice_waits_for_a_free_tunnel() {
    let mut setup = Setup::default();
    setup.link.remind(Millis::START);
    assert_eq!(setup.request(0, 7, &[0xA4]), None, "a request");
    assert_eq!(setup.poll(1).get(5), Some(&0xA4), "the request comes first");
    assert_eq!(setup.poll(2).get(2), Some(&1), "the notice waits");
    assert!(setup.link.expire(Millis::new(500)).is_some(), "the request has ended");
    assert_eq!(setup.poll(500).get(5..8), Some(&[0xEC, 0xF0, 0][..]), "now it goes out");
    assert_eq!(setup.exchange(1_000, &[2, 6, 5]).reply.bytes().get(2), Some(&1), "a command");
    assert_eq!(setup.exchange(1_001, &[4, 0]).reply.bytes().get(2), Some(&1), "and other requests repeat nothing");
    assert_eq!(setup.poll(1_002).get(5), Some(&0xEC), "a poll does");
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
fn a_recipe_is_checked_with_its_receipt() {
    let mut setup = Setup::default();
    setup.bench.observation.inputs.is_full_sure = true;
    setup.bench.report.tank = Tank { capacity: Millilitres::new(710), left: Millilitres::new(300) };
    // Water of 294 and of 295 ml, which takes 6 ml more.
    for (water, expected) in [(294, 0), (295, 2), (704, 2), (705, 0x12)] {
        let [high, low] = u16::to_be_bytes(water);
        let turn = setup.exchange(0, &[2, 5, 7, 15, high, low]);
        assert_eq!(turn.reply.bytes().get(15), Some(&expected), "{water} ml, at once");
        assert_eq!(turn.command.map(|command| command.errors), Some(expected), "{water} ml, for the program");
        let start = setup.exchange(1, &[2, 5, 1, 15, high, low]);
        assert_eq!(start.reply.bytes().get(15), Some(&0), "{water} ml: a start only looks at the values");
    }
}

#[test]
fn learned_amounts_stay_until_the_next_recipe() {
    let mut setup = Setup::default();
    let long = |one: &mut Setup, now| one.poll(now).len() > 16;
    assert_eq!(setup.exchange(0, &[2, 5, 2, 15, 0, 100]).reply.bytes().len(), 27, "already the receipt");
    setup.bench.view.function = 5;
    assert!(long(&mut setup, 1), "during the beverage");
    setup.bench.view.function = 0x67;
    assert!(long(&mut setup, 2), "after it");
    let _stop = setup.exchange(3, &[2, 5, 5]);
    assert!(long(&mut setup, 4), "a command without a recipe");
    setup.bench.view.function = 0x6B;
    assert!(!long(&mut setup, 5), "switching off ends it");
    let _learn = setup.exchange(6, &[2, 5, 2]);
    assert!(long(&mut setup, 7), "again");
    let _check = setup.exchange(8, &[2, 5, 7]);
    assert!(!long(&mut setup, 9), "the next recipe ends it");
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
    let _check = setup.exchange(0, &[2, 5, 7]);
    assert_eq!(pumped(&setup), Some(0x0045), "a check starts nothing");
    let _start = setup.exchange(0, &[2, 5, 1]);
    assert_eq!(pumped(&setup), Some(0), "a start does");
    setup.bench.report.pulses = 1;
    let _poll = setup.exchange(0, &[0, 0]);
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
fn a_request_goes_through_the_control_board() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[0xA4, 1, 2]), None, "no answer yet");
    let expected = [0xF0, 0x0C, 3, 0x0D, 7, 0xA4, 0xF0, 1, 2, 0xC8, 0x0F];
    assert_eq!(setup.poll(10), expected, "the next reply has the request");
    assert_eq!(setup.poll(20).get(2), Some(&1), "only once");
    let answer = tunnelled(&frame(0xD0, &[0xA4, 0xF0, 0xAA, 0xBB]));
    let delivery = setup.exchange(30, &answer).delivery;
    assert_eq!(delivery.as_ref().map(parts), Some((0x87, 9, Vec::from([0, 0xA4, 0xAA, 0xBB]))), "with its tag");
    let more = setup.exchange(40, &answer).delivery;
    let news = Some((0x41, 0, Vec::from([0xA4, 0xF0, 0xAA, 0xBB])));
    assert_eq!(more.as_ref().map(parts), news, "a frame without a request is a notice");
}

#[test]
fn a_silent_control_board_gives_an_answer_after_500_ms() {
    let mut setup = Setup::default();
    let answer = |outcome| Some((0x87, 9, Vec::from([outcome])));
    assert_eq!(setup.request(100, 7, &[0xA4]), None, "the first one");
    assert_eq!(setup.request(200, 7, &[0xA5]), answer(2), "there is one place");
    assert_eq!(setup.poll(300).get(5), Some(&0xA4), "the control board has it");
    assert_eq!(setup.link.expire(Millis::new(599)), None, "it has its time");
    assert_eq!(setup.link.expire(Millis::new(600)).as_ref().map(parts), answer(3), "it is over");
    assert_eq!(setup.link.expire(Millis::new(601)), None, "once");
    assert_eq!(setup.request(601, 7, &[0xA5]), None, "the place is free");
    assert_eq!(setup.poll(610).get(5), Some(&0xA5), "for the second one");
    let late = setup.exchange(620, &tunnelled(&frame(0xD0, &[0xA4, 0xF0]))).delivery;
    assert_eq!(late.map(|message| message.kind()), Some(0x41), "a late answer is a notice");
    let right = setup.exchange(630, &tunnelled(&frame(0xD0, &[0xA5, 0xF0]))).delivery;
    assert_eq!(right.map(|message| message.kind()), Some(0x87), "the answer to the second one");
}

#[test]
fn an_old_request_does_not_reach_a_control_board_that_comes_back() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[0xA4]), None, "a request");
    assert_eq!(setup.poll(500).get(2), Some(&1), "the status");
}

#[test]
fn news_for_the_control_board_wait_for_no_answer() {
    for opcode in [0xE8, 0xE9, 0xED, 0xEF] {
        let mut setup = Setup::default();
        let done = setup.request(0, 7, &[opcode]);
        assert_eq!(done, Some((0x87, 9, Vec::from([0]))), "{opcode:#X}: news");
        assert_eq!(setup.request(1, 7, &[0xA4]).map(|(.., list)| list), Some(Vec::from([2])), "they take the place");
        assert_eq!(setup.poll(2).get(5), Some(&opcode), "{opcode:#X}: until the control board has them");
        assert_eq!(setup.request(3, 7, &[0xA4]), None, "{opcode:#X}: then it is free");
    }
}

#[test]
fn a_request_has_to_be_known_and_to_fit() {
    let mut setup = Setup::default();
    let refused = Some((0x87, 9, Vec::from([1])));
    for opcode in [0x00, 0x75, 0x84, 0x8A, 0x8B, 0xEC] {
        assert_eq!(setup.request(0, 7, &[opcode]), refused, "{opcode:#X}");
    }
    let mut long = Vec::from([0xA4]);
    long.resize(141, 1);
    assert_eq!(setup.request(0, 7, &long), refused, "146 bytes for the control board");
    assert_eq!(setup.poll(0).get(2), Some(&1), "it takes no place");
    long.pop();
    assert_eq!(setup.request(0, 7, &long), None, "145 bytes");
    assert_eq!(setup.poll(1).len(), 148, "a full frame");
}

#[test]
fn the_control_board_can_write_to_the_module() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[0xA4]), None, "a request");
    assert_eq!(setup.poll(1).get(5), Some(&0xA4), "goes out");
    let news = setup.exchange(2, &tunnelled(&frame(0xD0, &[0xE9, 0xBF, 1, 2]))).delivery;
    assert_eq!(news.as_ref().map(parts), Some((0x41, 0, Vec::from([0xE9, 0xBF, 1, 2]))), "news");
    let answer = setup.exchange(3, &tunnelled(&frame(0xD0, &[0xA4, 0xF0]))).delivery;
    assert_eq!(answer.map(|message| message.kind()), Some(0x87), "do not take the place of the answer");
}

#[test]
fn a_module_that_is_off_gets_nothing() {
    let mut setup = Setup::default();
    assert_eq!(setup.request(0, 7, &[0xA4]), None, "a request");
    assert_eq!(setup.parameters.set(Id::RADIO, 0), Ok(()), "the module is turned off");
    assert_eq!(setup.poll(1).get(2), Some(&1), "the request is gone");
    assert_eq!(setup.link.expire(Millis::new(1_000)), None, "without an answer");
}

#[test]
fn a_silent_module_is_an_alarm() {
    let mut setup = Setup::default();
    let alarms = |one: &mut Setup, now| one.poll(now).get(9).copied();
    assert_eq!(alarms(&mut setup, 0), Some(0x20), "nothing was read from the EEPROM");
    assert_eq!(alarms(&mut setup, 119_999), Some(0x20), "the module has its time");
    assert_eq!(alarms(&mut setup, 120_000), Some(0x24), "it is missing");
    assert!(setup.request(120_001, 4, &[50, 0, 1]).is_some(), "it is back");
    assert_eq!(alarms(&mut setup, 120_002), Some(0x20), "the alarm ends");
}

#[test]
fn the_ready_machine_shows_that_few_beans_are_left() {
    let mut setup = Setup::default();
    let alarm = |one: &mut Setup, now| one.poll(now).get(6).map(|bits| bits & 0x20);
    let done = Some((0x86, 9, Vec::from([0])));
    setup.bench.view.function = 0x67;
    assert_eq!(alarm(&mut setup, 0), Some(0), "nobody counts");
    assert_eq!(setup.request(1, 6, &[1]), done, "accepted");
    assert_eq!(alarm(&mut setup, 2), Some(0x20), "few are left");
    setup.bench.view.function = 3;
    assert_eq!(alarm(&mut setup, 3), Some(0), "not during a beverage");
    setup.bench.view.function = 0x67;
    assert_eq!(alarm(&mut setup, 120_000), Some(0x20), "afterwards again");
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
    assert_eq!(content, Some((0x81, 9, 5, Some(1), Some(0x30))), "versions and the cause of the reset");
}

#[test]
fn the_power_needs_the_permission() {
    let mut setup = Setup::default();
    for (direction, code) in [(1, 0x6A), (0, 0x6B)] {
        assert_eq!(setup.parameters.set(Id::RADIO, 1), Ok(()), "no permission");
        let refused = setup.respond(0, 3, &[direction]);
        assert_eq!(
            (refused.command, refused.reply.as_ref().map(parts)),
            (None, Some((0x83, 9, Vec::from([1])))),
            "{code}"
        );
        assert_eq!(setup.parameters.set(Id::RADIO, 3), Ok(()), "the permission");
        let allowed = setup.respond(0, 3, &[direction]);
        let command = Command { action: Action::Start, code, number: 1, ..Command::default() };
        assert_eq!(allowed.command, Some(command), "{code:#X}");
        assert_eq!(allowed.reply.as_ref().map(parts), Some((0x83, 9, Vec::from([0]))), "{code:#X}");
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
