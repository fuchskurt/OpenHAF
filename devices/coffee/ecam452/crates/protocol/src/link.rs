//! Link to the display board and the radio module, which have the same
//! requests.

#[cfg(test)] mod tests;

use crate::{
    machine::{Machine, STANDBY},
    message::{self, ANSWER, Amounts, Context, Grants, HELLO, NOTICE, Outcome, PASS, READY, Request, Stock},
    module::Supervisor,
    packet::Packet,
    passage::{self, Passage},
    recipe::{self, errors},
};
use ecam_display::exchange::{Message, Program, Sender, User};
use ecam_model::{
    command::{Action, Command},
    settings::Storage,
    time::Millis,
    units::Millilitres,
};
use ecam_settings::parameters::Parameters;

/// First function code that is not a command.
const FUNCTIONS: u8 = 0x7A;
/// Function code of the service.
const SERVICE: u8 = 0x65;
/// Function code of the program that switches off.
const SWITCH_OFF: u8 = 0x6B;

/// Time in milliseconds for which the count of the radio module holds.
const BEANS_HOLD: u32 = 120_000;

/// Error of a recipe with an invalid value.
const INVALID: u8 = 0x01;
/// Bit of the fourth byte of the alarms: a fault of the radio module.
const MODULE_FAULT: u8 = 0x04;
/// Bit of the fourth byte of the alarms: the EEPROM does not keep the changes.
const EEPROM_FAULT: u8 = 0x20;

/// Time in milliseconds without a valid block of its firmware after which the
/// display board is silent.
pub const SILENCE: u32 = 500;

/// What follows an answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_enums, reason = "the firmware handles all")]
pub enum After {
    /// The next request.
    #[default]
    Next,
    /// The restart of the chip, for an update.
    Restart,
}

/// Board that asks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Client {
    /// Display board.
    Display,
    /// Radio module, and whether the EEPROM has all changes.
    Module(Storage),
}

impl Client {
    /// Get what it may do.
    const fn grants(self) -> Grants {
        match self {
            Self::Display => Grants::All,
            Self::Module(_) => Grants::Few,
        }
    }

    /// Whether it may control the machine.
    fn is_remote(self, parameters: &Parameters) -> bool {
        match self {
            Self::Display => true,
            Self::Module(_) => parameters.settings().is_remote,
        }
    }

    /// Whether it may restart the chip, which loses no change then. Only the
    /// radio module can install an update.
    fn is_restarting(self, machine: &Machine<'_>, parameters: &Parameters) -> bool {
        match self {
            Self::Display => false,
            Self::Module(storage) => machine.view.function == STANDBY && is_kept(storage, parameters),
        }
    }
}

/// Result of a request.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_structs, reason = "the firmware takes it apart")]
pub struct Response {
    /// What follows the answer.
    pub after:      After,
    /// Command for the running program.
    pub command:    Option<Command>,
    /// Whether the settings have changed.
    pub is_changed: bool,
    /// Answer.
    pub reply:      Option<Packet>,
}

/// Result of an exchange with the display board.
#[derive(Clone, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_structs, reason = "the firmware takes it apart")]
pub struct Turn {
    /// Command for the running program.
    pub command:    Option<Command>,
    /// Message for the radio module.
    pub delivery:   Option<Packet>,
    /// Whether the settings have changed.
    pub is_changed: bool,
    /// Message for the next exchange.
    pub reply:      Packet,
}

/// Last request of the display board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Asked {
    /// Its answer. The request is not done again while its tag stays.
    answer:     Packet,
    /// Whether the last block still had the request.
    is_waiting: bool,
}

impl Asked {
    /// Whether `message` is this request again. A display board that says hello
    /// has started, and its tags begin anew.
    const fn is_same(&self, message: &Message) -> bool {
        self.answer.tag() == message.tag() && self.answer.kind() != HELLO | ANSWER && message.kind() != HELLO
    }
}

/// What the last message for the display board was.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Sent {
    /// Answer to its request.
    Answer,
    /// Request of the radio module.
    Passage,
    /// State of the machine.
    #[default]
    State,
}

/// Link to the display board and the radio module.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Link {
    /// Last request of the display board that has an answer.
    asked:          Option<Asked>,
    /// End of the message that few beans are left.
    beans:          Option<Millis>,
    /// Errors of the last recipe.
    errors:         u8,
    /// Last function of the machine.
    function:       u8,
    /// Whether the user sets the amounts of the last beverage, or has set them.
    is_learned:     bool,
    /// Whether the last block reported an active user.
    is_user_active: bool,
    /// Time of the last valid block of the firmware of the display board.
    last:           Option<Millis>,
    /// Radio module.
    module:         Supervisor,
    /// Request of the radio module that waits for the display board.
    passage:        Option<Passage>,
    /// Pulses and volume of the pump job before the last command that the ready
    /// machine took. They count as 0 until the next job.
    past:           Option<(u32, Millilitres)>,
    /// What the last message for the display board was.
    sent:           Sent,
    /// Tag of the last request of the radio module for the display board.
    tag:            u8,
}

impl Link {
    /// Get the bits of the alarms that only the link knows.
    fn alarms(&self, parameters: &Parameters) -> u8 {
        let module = if self.module.is_failing() { MODULE_FAULT } else { 0 };
        let eeprom = if parameters.is_faulty() { EEPROM_FAULT } else { 0 };
        module | eeprom
    }

    /// Handle the request of a `client`.
    fn answer(
        &mut self,
        now: Millis,
        client: Client,
        (kind, tag, content): (u8, u8, &[u8]),
        machine: &Machine<'_>,
        parameters: &mut Parameters,
    ) -> Response {
        let mut response = Response::default();
        let Some(request) = Request::new(kind, content) else { return response };
        let mut answer = Packet::new(kind | ANSWER, tag);
        match request {
            Request::Beans(stock) => {
                self.beans = (stock == Stock::Low).then(|| now.after(BEANS_HOLD));
                answer.add(&[Outcome::Done.code()]);
            },
            Request::Command { code, list, number } => {
                response.command = client
                    .is_remote(parameters)
                    .then(|| self.command([code, number], list, machine, parameters))
                    .flatten();
                let (outcome, errors) =
                    response.command.as_ref().map_or((Outcome::Refused, 0), |command| (Outcome::Done, command.errors));
                answer.add(&[outcome.code(), number, errors]);
            },
            Request::Hello => message::hello(&mut answer, machine),
            Request::Power(direction) => {
                response.command = client.is_remote(parameters).then(|| direction.command());
                if let Some(command) = response.command.as_ref() {
                    self.take(command, machine);
                }
                let outcome = if response.command.is_some() { Outcome::Done } else { Outcome::Refused };
                answer.add(&[outcome.code()]);
            },
            Request::Read { count, first } => message::values(&mut answer, count, first, parameters),
            Request::Restart => {
                let is_possible = client.is_restarting(machine, parameters);
                response.after = if is_possible { After::Restart } else { After::Next };
                let outcome = if is_possible { Outcome::Done } else { Outcome::Refused };
                answer.add(&[outcome.code()]);
            },
            Request::Write { external, value } => {
                let (is_written, outcome) = message::write(client.grants(), external, value, parameters);
                response.is_changed = is_written;
                answer.add(&external.to_le_bytes());
                answer.add(&[outcome.code()]);
            },
        }
        response.reply = Some(answer);
        response
    }

    /// Handle a command with the parameters `list`.
    fn command(
        &mut self,
        [code, number]: [u8; 2],
        list: &[u8],
        machine: &Machine<'_>,
        parameters: &Parameters,
    ) -> Option<Command> {
        if code >= FUNCTIONS {
            return None;
        }
        let mut recipe = None;
        if code == SERVICE || matches!(number, 1 | 2 | 7 | 8) {
            self.is_learned = number == 2;
            self.errors = 0;
            if code != SERVICE && !list.is_empty() {
                recipe = recipe::parse(code, list).ok();
                self.errors = match (recipe.as_ref(), number) {
                    (None, _) => INVALID,
                    (Some(valid), 7 | 8) => errors::errors(valid, machine, parameters),
                    (Some(_), _) => 0,
                };
            }
        }
        let command = Command { action: action(number), code, errors: self.errors, number, recipe };
        self.take(&command, machine);
        Some(command)
    }

    /// Get what the link adds to the state, with the count of the `beans`.
    fn context(&self, beans: Stock, machine: &Machine<'_>, parameters: &Parameters) -> Context {
        let volume = if self.past.is_none() { machine.report.dispensed } else { Millilitres::ZERO };
        Context { alarms: self.alarms(parameters), beans, volume }
    }

    /// Give up a request that the display board did not answer in time, and get
    /// the answer for the radio module.
    #[inline(never)]
    #[must_use = "the radio module waits for the answer"]
    pub fn expire(&mut self, now: Millis) -> Option<Packet> {
        self.passage.take_if(|passage| passage.is_late(now)).map(|passage| passage.give_up())
    }

    /// Handle a valid block of the display board, `None` for a damaged one or
    /// for none, and get the message for the next exchange.
    #[inline(never)]
    #[must_use = "the message and the command have to be handled"]
    pub fn handle(
        &mut self,
        now: Millis,
        block: Option<&(Sender, Message)>,
        machine: &Machine<'_>,
        parameters: &mut Parameters,
    ) -> Turn {
        self.watch(now, machine, parameters);
        let mut response = Response::default();
        let mut delivery = None;
        if let Some(received) = block {
            let (sender, message) = (received.0, &received.1);
            if sender.program == Program::Firmware {
                self.last = Some(now);
                self.is_user_active = sender.user == User::Active;
            }
            match message.kind() {
                0 => self.settle(),
                NOTICE => {
                    self.settle();
                    let mut notice = Packet::new(NOTICE, 0);
                    notice.add(message.content());
                    delivery = Some(notice);
                },
                kind if kind & ANSWER != 0 => {
                    self.settle();
                    delivery = self.passage.as_ref().and_then(|passage| passage.answer(message));
                    if delivery.is_some() {
                        self.passage = None;
                    }
                },
                _ if sender.program == Program::Firmware => {
                    response = self.serve(now, message, machine, parameters);
                },
                // The loader only answers.
                _ => self.settle(),
            }
        } else if self.silence(now) >= SILENCE {
            self.settle();
        } else {
            // A lost block changes nothing.
        }
        let reply = self.next(now, machine, parameters);
        Turn { command: response.command, delivery, is_changed: response.is_changed, reply }
    }

    /// Whether the user touches the display. Only true while the display board
    /// is not silent.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn is_user_active(&self, now: Millis) -> bool {
        self.is_user_active && self.last.is_some_and(|last| now.since(last) < SILENCE)
    }

    /// Get the supervision of the radio module.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn module(&self) -> &Supervisor { &self.module }

    /// Get the message for the next exchange. The answer comes first, and a
    /// request of the radio module has at least every second block.
    fn next(&mut self, now: Millis, machine: &Machine<'_>, parameters: &Parameters) -> Packet {
        let answer = self.asked.filter(|asked| asked.is_waiting).map(|asked| asked.answer);
        let request = self.passage.filter(|passage| !passage.is_late(now)).map(|passage| passage.request());
        let (sent, packet) = match (answer, request) {
            (Some(packet), None) => (Sent::Answer, packet),
            (Some(packet), Some(_)) if self.sent != Sent::Answer => (Sent::Answer, packet),
            (_, Some(packet)) if self.sent != Sent::Passage => (Sent::Passage, packet),
            _ => {
                let beans = if self.beans.is_some_and(|end| now < end) { Stock::Low } else { Stock::Enough };
                let amounts = if self.is_learned { Amounts::Shown } else { Amounts::Hidden };
                (Sent::State, message::shown(amounts, self.context(beans, machine, parameters), machine, parameters))
            },
        };
        self.sent = sent;
        packet
    }

    /// Pass a `packet` of the radio module on to the display board, and get the
    /// answer that needs no wait.
    fn pass(&mut self, now: Millis, packet: &Packet) -> Option<Packet> {
        if self.passage.is_some() {
            return Some(passage::outcome(packet.tag(), Outcome::Busy));
        }
        // An answer to the request before has another tag.
        self.tag = self.tag.wrapping_add(1);
        self.passage = Some(Passage::new(now, self.tag, packet));
        None
    }

    /// Handle a `packet` of the radio module. `storage` tells whether the
    /// EEPROM has all changes.
    #[inline(never)]
    #[must_use = "the answer and the command have to be handled"]
    pub fn request(
        &mut self,
        now: Millis,
        (packet, storage): (&Packet, Storage),
        machine: &Machine<'_>,
        parameters: &mut Parameters,
    ) -> Response {
        self.watch(now, machine, parameters);
        self.module.receive(now);
        if packet.kind() == PASS {
            return Response { reply: self.pass(now, packet), ..Response::default() };
        }
        let asked = (packet.kind(), packet.tag(), packet.content());
        self.answer(now, Client::Module(storage), asked, machine, parameters)
    }

    /// Handle a request of the display board, once for each tag.
    fn serve(
        &mut self,
        now: Millis,
        message: &Message,
        machine: &Machine<'_>,
        parameters: &mut Parameters,
    ) -> Response {
        if let Some(asked) = self.asked.as_mut().filter(|asked| asked.is_same(message)) {
            asked.is_waiting = true;
            return Response::default();
        }
        let asked = (message.kind(), message.tag(), message.content());
        let response = self.answer(now, Client::Display, asked, machine, parameters);
        self.asked = response.reply.map(|answer| Asked { answer, is_waiting: true });
        response
    }

    /// Keep the last answer back, which the display board has.
    const fn settle(&mut self) {
        if let Some(asked) = self.asked.as_mut() {
            asked.is_waiting = false;
        }
    }

    /// Get the milliseconds since the last valid block of the firmware of the
    /// display board, or since the start.
    #[inline]
    #[must_use = "the time is only read"]
    pub fn silence(&self, now: Millis) -> u32 { now.since(self.last.unwrap_or_default()) }

    /// Get the message with the state for the radio module.
    #[inline(never)]
    #[must_use = "the message is only made"]
    pub fn state(&self, machine: &Machine<'_>, parameters: &Parameters) -> Packet {
        message::state(self.context(Stock::Enough, machine, parameters), machine, parameters)
    }

    /// Handle the time and the settings of the radio module. One that is off
    /// waits for nothing.
    #[inline(never)]
    pub fn supervise(&mut self, now: Millis, parameters: &Parameters) {
        self.module.step(now, parameters);
        if !self.module.is_on() {
            self.passage = None;
        }
    }

    /// Follow a command that the ready machine takes, which forgets the last
    /// pump job.
    const fn take(&mut self, command: &Command, machine: &Machine<'_>) {
        let is_taken = match command.number {
            7 => false,
            8 => command.errors & !errors::TOO_LARGE == 0,
            _ => command.errors & INVALID == 0,
        };
        if machine.view.function == READY && is_taken {
            self.past = Some(job(machine));
        }
    }

    /// Follow the state of the machine.
    fn watch(&mut self, now: Millis, machine: &Machine<'_>, parameters: &mut Parameters) {
        machine.keep_fault(parameters);
        self.past.take_if(|last| *last != job(machine));
        let function = machine.view.function;
        if self.function != function && matches!(function, STANDBY | SWITCH_OFF) {
            self.is_learned = false;
        }
        self.function = function;
        self.supervise(now, parameters);
    }
}

/// Get the action with this `number`.
const fn action(number: u8) -> Action {
    match number {
        1 => Action::Start,
        2 => Action::Learn,
        3 => Action::More,
        4 => Action::Confirm,
        5 => Action::Stop,
        7 => Action::Check,
        8 => Action::StartChecked,
        _ => Action::None,
    }
}

/// Whether no change is lost with a restart. An EEPROM that takes none keeps
/// nothing anyway.
fn is_kept(storage: Storage, parameters: &Parameters) -> bool {
    match storage {
        Storage::Failed | Storage::ReadOnly => true,
        Storage::Pending => false,
        Storage::Stored => !parameters.has_changes(),
    }
}

/// Get pulses and volume of the current or last pump job.
const fn job(machine: &Machine<'_>) -> (u32, Millilitres) { (machine.report.pulses, machine.report.dispensed) }

/// Get a number that differs after nearly every change that a message with the
/// state tells at once.
#[inline]
#[must_use = "the number is only computed"]
pub fn told(state: &Packet) -> u32 { message::told(state) }
