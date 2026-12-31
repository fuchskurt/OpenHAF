//! Link to the control board, and the requests of the radio module.

#[cfg(test)] mod tests;

use crate::{
    answer::{Answer, Grants, SERVICE, action, answer, write},
    check::Check,
    exchange::HEADER,
    frame::{Draft, Frame},
    machine::{Machine, STANDBY},
    module::Supervisor,
    notice::Notice,
    packet::Packet as Message,
    radio::{self, Outcome, Stock},
    recipe::{self, errors},
    request::{Header, Packet, Request},
    status::{Beans, Receipt, status},
    tunnel::{REMOTE, TIMEOUT, Tunnel},
};
use ecam_model::{checksum::Checksum, command::Command, settings::Storage, time::Millis, units::Millilitres};
use ecam_settings::{id::Id, parameters::Parameters};

/// First function code that is not a command.
const FUNCTIONS: u8 = 0x7A;
/// Function code of the ready machine.
const READY: u8 = 0x67;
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
/// Type of the frames that contain another frame.
const TUNNEL: u8 = 3;

/// Time in milliseconds without a valid frame after which the control board is
/// silent: the time that the original gives it for an answer.
pub const SILENCE: u32 = TIMEOUT;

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

/// Result of a request from the radio module.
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
    pub reply:      Option<Message>,
}

/// Result of an exchange with the control board.
#[derive(Clone, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_structs, reason = "the firmware takes it apart")]
pub struct Turn {
    /// Command for the running program.
    pub command:    Option<Command>,
    /// Message for the radio module.
    pub delivery:   Option<Message>,
    /// Whether the settings have changed.
    pub is_changed: bool,
    /// Frame for the next exchange.
    pub reply:      Frame,
}

/// What a reply follows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cause {
    /// Command with this action, which the reply confirms.
    Command(u8),
    /// Any other request.
    Other,
    /// Poll.
    Poll,
}

/// Link to the control board.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Link {
    /// End of the message that few beans are left.
    beans:          Option<Millis>,
    /// Errors of the last recipe.
    errors:         u8,
    /// Last function of the machine.
    function:       u8,
    /// Whether the user sets the amounts of the last beverage, or has set them.
    is_learned:     bool,
    /// Whether the last poll reported an active user.
    is_user_active: bool,
    /// Time of the last valid frame.
    last:           Option<Millis>,
    /// Operation of the last request that was given up, whose answer may still
    /// come.
    late:           Option<u8>,
    /// Radio module.
    module:         Supervisor,
    /// Notice about changed settings.
    notice:         Notice,
    /// Pulses and volume of the pump job before the last command that the ready
    /// machine took. They count as 0 until the next job.
    past:           Option<(u32, Millilitres)>,
    /// Current reply with its time. It is repeated if its exchange fails, but
    /// an old one must not reach a control board that comes back.
    reply:          Option<(Millis, Frame)>,
    /// Request that waits for an answer of the control board.
    tunnel:         Option<Tunnel>,
}

impl Link {
    /// Get the bits of the alarms that only the link knows.
    fn alarms(&self, parameters: &Parameters) -> u8 {
        let module = if self.module.is_failing() { MODULE_FAULT } else { 0 };
        let eeprom = if parameters.is_faulty() { EEPROM_FAULT } else { 0 };
        module | eeprom
    }

    /// Tell the control board that the parameter `written` has changed.
    const fn announce(&mut self, now: Millis, written: Option<Id>) {
        if let Some(id) = written {
            self.notice.announce(now, id);
        }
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

    /// Get what the link adds to the state.
    fn context(&self, machine: &Machine<'_>, parameters: &Parameters) -> radio::Context {
        let volume = if self.past.is_none() { machine.report.dispensed } else { Millilitres::ZERO };
        radio::Context { alarms: self.alarms(parameters), volume }
    }

    /// Give up a request that the control board did not answer in time, and get
    /// the answer for the radio module.
    #[inline(never)]
    #[must_use = "the radio module waits for the answer"]
    pub fn expire(&mut self, now: Millis) -> Option<Message> {
        let tunnel = self.tunnel.take_if(|tunnel| tunnel.is_late(now))?;
        self.late = tunnel.is_asked().then_some(tunnel.opcode());
        tunnel.has_answer().then(|| radio::display(tunnel.tag(), Outcome::Silent))
    }

    /// Pass an `operation` with its data on to the control board, and get the
    /// answer that needs no wait.
    fn forward(
        &mut self,
        now: Millis,
        tag: u8,
        operation: (u8, &[u8]),
        checksum: &mut dyn Checksum,
    ) -> Option<Message> {
        if self.tunnel.is_some() {
            return Some(radio::display(tag, Outcome::Busy));
        }
        let Some(tunnel) = Tunnel::new(now, tag, operation, checksum) else {
            return Some(radio::display(tag, Outcome::Refused));
        };
        let answer = (!tunnel.has_answer()).then(|| radio::display(tag, Outcome::Done));
        self.tunnel = Some(tunnel);
        answer
    }

    /// Handle the `request` of a complete exchange, `None` for one that was
    /// given up, and get the next reply.
    #[inline(never)]
    #[must_use = "the reply and the command have to be handled"]
    pub fn handle(
        &mut self,
        now: Millis,
        request: Option<&Frame>,
        machine: &Machine<'_>,
        parameters: &mut Parameters,
        checksum: &mut dyn Checksum,
    ) -> Turn {
        self.watch(now, machine, parameters);
        let mut turn = Turn { command: None, delivery: None, is_changed: false, reply: Frame::empty() };
        let content = request.and_then(|frame| frame.content(Check::Crc, checksum)).and_then(<[u8]>::split_first_chunk);
        let Some((&[HEADER, _, kind], rest)) = content else {
            // The control board did not get the last reply for certain.
            if let Some(last) = self.reply.as_ref().filter(|last| now.since(last.0) < TIMEOUT) {
                turn.reply = last.1.clone();
                return turn;
            }
            turn.reply = self.reply(now, Cause::Other, machine, parameters, checksum);
            self.reply = Some((now, turn.reply.clone()));
            return turn;
        };
        if self.silence(now) >= SILENCE {
            // What the control board knew before is over.
            self.is_user_active = false;
        }
        self.last = Some(now);
        let mut local = None;
        let mut cause = Cause::Other;
        match kind {
            0 | 1 => {
                cause = Cause::Poll;
                self.is_user_active = rest.first().is_some_and(|&user| user != 0);
            },
            2 => {
                turn.command =
                    rest.split_first_chunk().and_then(|(head, list)| self.command(*head, list, machine, parameters));
            },
            TUNNEL => {
                if let Some(packet) = Packet::from_inner(rest) {
                    local = self.inner(now, packet, parameters, &mut turn, checksum);
                }
            },
            _ => {},
        }
        if let Some(command) = turn.command.as_ref() {
            cause = Cause::Command(command.number);
        }
        turn.reply = local.unwrap_or_else(|| self.reply(now, cause, machine, parameters, checksum));
        self.reply = Some((now, turn.reply.clone()));
        turn
    }

    /// Handle a frame inside of a frame, and get the reply if this board
    /// answers it.
    fn inner(
        &mut self,
        now: Millis,
        packet: Packet<'_>,
        parameters: &mut Parameters,
        turn: &mut Turn,
        checksum: &mut dyn Checksum,
    ) -> Option<Frame> {
        match (packet.opcode, packet.subcode, packet.data) {
            (opcode, 0x0F, _) => {
                let header = Header::new(packet.header)?;
                let request = Request::new(packet)?;
                let Answer { draft, written } = answer((header, opcode), request, parameters);
                turn.is_changed = written.is_some();
                if matches!(header, Header::Crc | Header::Xor) {
                    self.announce(now, written);
                }
                return Some(wrap(&draft.seal(Check::Crc, checksum), checksum));
            },
            (0xEC, REMOTE, &[seen, ..]) => self.notice.acknowledge(seen),
            (opcode, REMOTE, data) => {
                let is_late = self.late.take_if(|given_up| *given_up == opcode).is_some();
                let is_answer = |tunnel: &Tunnel| tunnel.is_asked() && (!is_late || tunnel.opcode() == opcode);
                if let Some(tunnel) = self.tunnel.take_if(|tunnel| is_answer(tunnel)) {
                    // The answers come in the order of the requests.
                    self.late = None;
                    let mut answer = radio::display(tunnel.tag(), Outcome::Done);
                    answer.extend(&[opcode]);
                    answer.extend(data);
                    turn.delivery = Some(answer);
                } else {
                    turn.delivery = Some(radio::notice(opcode, REMOTE, data));
                }
            },
            (opcode @ (0xE9 | 0xEF), subcode @ 0xBF, data) => {
                turn.delivery = Some(radio::notice(opcode, subcode, data));
            },
            _ => {},
        }
        None
    }

    /// Whether the user touched the control board. Only true while the control
    /// board is not silent.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn is_user_active(&self, now: Millis) -> bool {
        self.is_user_active && self.last.is_some_and(|last| now.since(last) < SILENCE)
    }

    /// Get the supervision of the radio module.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn module(&self) -> &Supervisor { &self.module }

    /// Tell the control board that settings have changed without a request,
    /// once they are in the EEPROM.
    #[inline]
    pub const fn remind(&mut self, now: Millis) { self.notice.remind(now); }

    /// Get the next reply. The receipt of a command comes first, so that the
    /// control board does not repeat the command. Only a poll may repeat a
    /// notice.
    fn reply(
        &mut self,
        now: Millis,
        cause: Cause,
        machine: &Machine<'_>,
        parameters: &Parameters,
        checksum: &mut dyn Checksum,
    ) -> Frame {
        if !matches!(cause, Cause::Command(_)) {
            if let Some(request) = self
                .tunnel
                .as_mut()
                .filter(|tunnel| !tunnel.is_late(now))
                .and_then(Tunnel::take)
                .map(|inner| wrap(inner, checksum))
            {
                self.tunnel.take_if(|tunnel| tunnel.is_over());
                return request;
            }
            if self.tunnel.is_none()
                && (cause == Cause::Poll || self.notice.is_new())
                && let Some(notice) = self.notice.take(now)
            {
                return wrap(&notice.seal(Check::Crc, checksum), checksum);
            }
        }
        let action = if let Cause::Command(number) = cause { number } else { 0 };
        let alarms = self.alarms(parameters);
        let beans = if self.beans.is_some_and(|end| now < end) { Beans::Low } else { Beans::Enough };
        let receipt = Receipt { action, alarms, beans, errors: self.errors, is_learned: self.is_learned };
        status(machine.view, &machine.observation.inputs, receipt, checksum)
    }

    /// Handle a `packet` of the radio module. `storage` tells whether the
    /// EEPROM has all changes.
    #[inline(never)]
    #[must_use = "the answer and the command have to be handled"]
    pub fn request(
        &mut self,
        now: Millis,
        (packet, storage): (&Message, Storage),
        machine: &Machine<'_>,
        parameters: &mut Parameters,
        checksum: &mut dyn Checksum,
    ) -> Response {
        self.watch(now, machine, parameters);
        self.module.receive(now);
        let mut response = Response::default();
        let Some(request) = radio::Request::new(packet) else { return response };
        let mut answer = radio::answer(packet);
        let outcome = match request {
            radio::Request::Beans(stock) => {
                self.beans = (stock == Stock::Low).then(|| now.after(BEANS_HOLD));
                Outcome::Done
            },
            radio::Request::Display { data, opcode } => {
                response.reply = self.forward(now, packet.tag(), (opcode, data), checksum);
                return response;
            },
            radio::Request::Hello => {
                radio::hello(&mut answer, machine);
                response.reply = Some(answer);
                return response;
            },
            radio::Request::Power(direction) if parameters.settings().is_remote => {
                let command = direction.command();
                self.take(&command, machine);
                response.command = Some(command);
                Outcome::Done
            },
            radio::Request::Read { count, first } => {
                radio::values(&mut answer, count, first, parameters);
                response.reply = Some(answer);
                return response;
            },
            radio::Request::Restart if machine.view.function == STANDBY && is_kept(storage, parameters) => {
                response.after = After::Restart;
                Outcome::Done
            },
            radio::Request::Power(_) | radio::Request::Restart => Outcome::Refused,
            radio::Request::Write { external, value } => {
                answer.extend(&external.to_le_bytes());
                let is_identity = Id::from_external(external).is_some_and(|id| Id::IDENTITY.contains(&id));
                let (written, is_refused) =
                    if is_identity { (None, true) } else { write(Grants::Nothing, external, value, parameters) };
                response.is_changed = written.is_some();
                self.announce(now, written);
                if is_refused { Outcome::Refused } else { Outcome::Done }
            },
        };
        answer.extend(&[outcome.code()]);
        response.reply = Some(answer);
        response
    }

    /// Get the milliseconds since the last valid frame, or since the start.
    #[inline]
    #[must_use = "the time is only read"]
    pub fn silence(&self, now: Millis) -> u32 { now.since(self.last.unwrap_or_default()) }

    /// Get the message with the state for the radio module.
    #[inline(never)]
    #[must_use = "the message is only made"]
    pub fn state(&self, machine: &Machine<'_>, parameters: &Parameters) -> Message {
        radio::state(self.context(machine, parameters), machine, parameters)
    }

    /// Handle the time and the settings of the radio module. One that is off
    /// waits for nothing.
    #[inline(never)]
    pub fn supervise(&mut self, now: Millis, parameters: &Parameters) {
        self.module.step(now, parameters);
        if !self.module.is_on() {
            self.tunnel = None;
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

/// Get the frame for the control board with the frame `inner`.
fn wrap(inner: &Frame, checksum: &mut dyn Checksum) -> Frame {
    let mut draft = Draft::new(HEADER);
    draft.extend(&[TUNNEL]);
    draft.extend(inner.bytes());
    draft.seal(Check::Crc, checksum)
}

/// Get a number that differs after nearly every change that a message with the
/// state tells at once.
#[inline]
#[must_use = "the number is only computed"]
pub fn told(state: &Message) -> u32 { radio::told(state) }
