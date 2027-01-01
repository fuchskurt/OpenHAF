//! Link to the display board and the radio module, two clients with the same
//! requests.

#[cfg(test)] mod tests;

use crate::{
    check::check,
    client::{Answer, Client, Sign},
    machine::{self, Machine},
    module::Supervisor,
    packet::Packet,
    passage::{self, Passage},
};
use ecam_display::exchange::{Message, Program, Sender, User};
use ecam_messages::{
    recipe::Order,
    request::{ANSWER, Act, Brew, Outcome, PASS, Request, STATE, Stock, Unread, VALUES},
    setting::{Radio, Setting},
    state::{Display, Function, TOLD},
};
use ecam_model::{
    command::{self, Command},
    observation::Accessory,
    settings::Storage,
    time::Millis,
    view::Alarm,
};
use ecam_settings::{id::Id, parameters::Parameters};

/// Time in milliseconds without a valid block of a firmware that knows these
/// messages after which the display board is silent.
pub const SILENCE: u32 = 500;
/// Time in milliseconds after a start in which the state of the machine may
/// not show it yet.
const STARTING: u32 = 100;

/// Alarms of a fault that the user can acknowledge.
const FAULTS: [Alarm; 3] = [Alarm::BrewUnit, Alarm::Service, Alarm::WaterCircuit];

/// Tag and first bytes of a message with the state, whose change the radio
/// module gets at once.
pub type Told = (u8, [u8; TOLD]);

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
enum Origin {
    /// Display board.
    Display,
    /// Radio module, and whether the EEPROM has all changes.
    Module(Storage),
}

impl Origin {
    /// Whether it may do the `request`. Only the radio module can install an
    /// update. It controls the machine with the permission of the user, and
    /// cannot give this permission itself.
    fn may(self, request: &Request, parameters: &Parameters) -> bool {
        let radio = Radio::from_value(parameters.get(Id::RADIO));
        match (self, *request) {
            (Self::Display, Request::Beans(Stock::Low) | Request::Restart) => false,
            (
                Self::Module(_),
                Request::Act(_) | Request::Brew(_) | Request::Run(_) | Request::Set(Setting::Radio(Radio::Remote)),
            ) => radio == Radio::Remote,
            (Self::Display | Self::Module(_), _) => true,
        }
    }
}

/// What came with an exchange of the display board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "the firmware builds it")]
pub enum Received<'block> {
    /// A valid block.
    Block(&'block Sender, &'block Message),
    /// A damaged block.
    Damaged,
    /// No block in time.
    Nothing,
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
    /// Changed values.
    Values,
}

/// Link to the display board and the radio module.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Link {
    /// Display board.
    display:        Client,
    /// Program that sent the last valid block of the display board, and its
    /// time.
    heard:          Option<(Program, Millis)>,
    /// Whether the last block reported an active user.
    is_user_active: bool,
    /// Time of the last valid block of a firmware of the display board that
    /// knows these messages.
    last:           Option<Millis>,
    /// Last start of a program.
    launched:       Option<Millis>,
    /// Damaged blocks of the display board and packets of the radio module.
    losses:         [u16; 2],
    /// Radio module.
    module:         Client,
    /// Request of the radio module that waits for the display board.
    passage:        Option<Passage>,
    /// How often the user has told at the display that the hopper is full.
    refills:        u8,
    /// What the last message for the display board was.
    sent:           Sent,
    /// Beans that the radio module has counted.
    stock:          Stock,
    /// Supervision of the radio module.
    supervisor:     Supervisor,
    /// Tag of the last request of the radio module for the display board.
    tag:            u8,
}

impl Link {
    /// Tell the running program something, or acknowledge a fault of the ready
    /// machine.
    fn act(act: Act, machine: &Machine<'_>) -> Result<Command, Outcome> {
        let (alarms, function) = (machine.view.alarms, machine.view.function);
        let is_running = if function == Function::Ready {
            FAULTS.iter().any(|&alarm| alarms.contains(alarm))
        } else {
            !matches!(function, Function::Standby | Function::Start)
        };
        if !is_running {
            return Err(Outcome::Unready);
        }
        Ok(match act {
            Act::Confirm => Command::Confirm,
            Act::More => Command::More,
            Act::Stop => Command::Stop,
        })
    }

    /// Handle the request of a client, once for its tag.
    fn answer(
        &mut self,
        now: Millis,
        origin: Origin,
        (kind, tag, content): (u8, u8, &[u8]),
        machine: &Machine<'_>,
        parameters: &mut Parameters,
    ) -> Response {
        let repeated = self.client(origin).repeat(kind, tag);
        if repeated.is_some() {
            return Response { reply: repeated, ..Response::default() };
        }
        let mut response = Response::default();
        let mut answer = Answer::new();
        // No answer is longer than its room.
        _ = match Request::read(kind, content) {
            Err(Unread::Unknown) if kind != PASS => return response,
            Err(Unread::Unknown) => answer.append(&[Outcome::Refused.code()]),
            Err(Unread::Invalid) => answer.append(&[Outcome::Invalid.code()]),
            Ok(Request::Hello) => {
                self.client(origin).greet();
                answer.append(&machine.greeting().bytes())
            },
            Ok(Request::Recipe(key)) => {
                let order = Order { key, recipe: parameters.recipe(key) };
                answer.append(&[Outcome::Done.code()]).and_then(|()| answer.append(&order.bytes()))
            },
            Ok(request) if !origin.may(&request, parameters) => answer.append(&[Outcome::Refused.code()]),
            Ok(request) => {
                let outcome = self.serve(now, origin, request, machine, parameters, &mut response);
                answer.append(&[outcome.code()])
            },
        };
        response.reply = Some(self.client(origin).reply(kind, tag, answer));
        response
    }

    /// Start a drink, or get why it cannot start.
    fn brew(
        &self,
        now: Millis,
        brew: Brew,
        machine: &Machine<'_>,
        parameters: &Parameters,
    ) -> Result<Command, Outcome> {
        let order = match brew {
            Brew::Own(order) => order,
            Brew::Usual(key) => Order { key, recipe: parameters.recipe(key) },
        };
        let drink = order.key.drink;
        self.ready(now, machine)?;
        let recipe = order.program(parameters.beans().shift);
        // An unfinished descaling goes on instead of any drink.
        if !parameters.settings().is_descaling {
            if !drink.fits(machine.observation.inputs.accessory) {
                return Err(Outcome::Accessory);
            }
            let outcome = check(&recipe, machine, parameters);
            if outcome != Outcome::Done {
                return Err(outcome);
            }
        }
        Ok(Command::Brew(command::Brew { code: drink.code(), drink: drink.number(), recipe }))
    }

    /// Get what is kept of the client.
    const fn client(&mut self, origin: Origin) -> &mut Client {
        match origin {
            Origin::Display => &mut self.display,
            Origin::Module(_) => &mut self.module,
        }
    }

    /// Give up a request that the display board did not answer in time, and get
    /// the answer for the radio module.
    #[inline(never)]
    #[must_use = "the radio module waits for the answer"]
    pub fn expire(&mut self, now: Millis) -> Option<Packet> {
        self.passage.take_if(|passage| passage.is_late(now)).map(|passage| passage.give_up())
    }

    /// Handle what came from the display board, and get the message for the
    /// next exchange.
    #[inline(never)]
    #[must_use = "the message and the command have to be handled"]
    pub fn handle(
        &mut self,
        now: Millis,
        received: Received<'_>,
        machine: &Machine<'_>,
        parameters: &mut Parameters,
    ) -> Turn {
        let mut response = Response::default();
        let mut delivery = None;
        match received {
            Received::Block(sender, message) => {
                self.heard = Some((sender.program, now));
                self.watch(now, machine, parameters);
                let kind = message.kind();
                if kind != 0 && kind & ANSWER == 0 && sender.program == Program::Firmware {
                    let asked = (kind, message.tag(), message.content());
                    response = self.answer(now, Origin::Display, asked, machine, parameters);
                } else {
                    // The loader only answers.
                    self.display.settle();
                }
                if kind == VALUES | ANSWER {
                    self.display.acknowledge(message.tag());
                }
                if sender.program == Program::Firmware && self.display.follows() {
                    self.last = Some(now);
                    self.is_user_active = sender.user == User::Active;
                }
                delivery = self.passage.as_ref().and_then(|passage| passage.answer(message));
                if delivery.is_some() {
                    self.passage = None;
                }
            },
            Received::Damaged | Received::Nothing => {
                self.watch(now, machine, parameters);
                if received == Received::Damaged {
                    let [blocks, packets] = self.losses;
                    self.losses = [blocks.wrapping_add(1), packets];
                }
                if self.program(now).is_none() {
                    self.display.settle();
                }
            },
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

    /// Count a damaged packet of the radio module.
    #[inline]
    pub const fn lose_packet(&mut self) {
        let [blocks, packets] = self.losses;
        self.losses = [blocks, packets.wrapping_add(1)];
    }

    /// Get the supervision of the radio module.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn module(&self) -> &Supervisor { &self.supervisor }

    /// Get the message with changed values that is due for the radio module.
    #[inline(never)]
    #[must_use = "the message has to be sent"]
    pub fn news(&mut self, now: Millis, machine: &Machine<'_>, parameters: &mut Parameters) -> Option<Packet> {
        self.watch(now, machine, parameters);
        let sign = self.supervisor.sign(now);
        self.module.values(now, sign, parameters)
    }

    /// Get the message for the next exchange. The answer comes first, a request
    /// of the radio module has at least every second block, and the state fills
    /// the others.
    fn next(&mut self, now: Millis, machine: &Machine<'_>, parameters: &Parameters) -> Packet {
        let answer = self.display.answer();
        if let Some(packet) = answer.filter(|_| self.sent != Sent::Answer) {
            self.sent = Sent::Answer;
            return packet;
        }
        let request = self.passage.filter(|passage| self.sent != Sent::Passage && !passage.is_late(now));
        if let Some(passage) = request {
            self.sent = Sent::Passage;
            return passage.request();
        }
        if let Some(packet) = self.display.values(now, Sign::Known, parameters) {
            self.sent = Sent::Values;
            return packet;
        }
        if let Some(packet) = answer {
            return packet;
        }
        self.sent = Sent::State;
        self.state(now, self.display, machine, parameters)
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

    /// Get the program of the display board that answers, `None` without one.
    fn program(&self, now: Millis) -> Option<Program> {
        self.heard.filter(|&(_, at)| now.since(at) < SILENCE).map(|(program, _)| program)
    }

    /// Check whether the machine takes a program now.
    fn ready(&self, now: Millis, machine: &Machine<'_>) -> Result<(), Outcome> {
        let is_starting = self.launched.is_some_and(|since| now.since(since) < STARTING);
        let is_ready = machine.view.function == Function::Ready
            && machine.report.fault.is_none()
            && self.silence(now) < SILENCE
            && !is_starting;
        if is_ready {
            Ok(())
        } else if machine.has_open_fault() && self.silence(now) < SILENCE {
            Err(Outcome::Fault)
        } else {
            Err(Outcome::Unready)
        }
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
        self.supervisor.receive(now);
        if packet.kind() == PASS {
            return Response { reply: self.pass(now, packet), ..Response::default() };
        }
        if packet.kind() == VALUES | ANSWER {
            self.module.acknowledge(packet.tag());
            return Response::default();
        }
        let asked = (packet.kind(), packet.tag(), packet.content());
        self.answer(now, Origin::Module(storage), asked, machine, parameters)
    }

    /// Start a program, or get why it cannot start.
    fn run(&self, now: Millis, function: Function, machine: &Machine<'_>) -> Result<Command, Outcome> {
        let present = machine.view.function;
        if function == Function::SwitchOff {
            if matches!(present, Function::Standby | Function::Start | Function::SwitchOff) {
                return Err(Outcome::Unready);
            }
        } else if function == Function::SwitchOn {
            if present != Function::Standby || self.silence(now) >= SILENCE {
                return Err(Outcome::Unready);
            }
        } else {
            self.ready(now, machine)?;
            let accessory = machine.observation.inputs.accessory;
            let is_turned = matches!(accessory, Accessory::ColdMilkCleaning | Accessory::HotMilkCleaning);
            if function == Function::Cleaning && !is_turned {
                return Err(Outcome::Accessory);
            }
        }
        Ok(Command::Run(function))
    }

    /// Do a `request` that the client may do, and get the outcome.
    fn serve(
        &mut self,
        now: Millis,
        origin: Origin,
        request: Request,
        machine: &Machine<'_>,
        parameters: &mut Parameters,
        response: &mut Response,
    ) -> Outcome {
        let command = match request {
            Request::Act(act) => Self::act(act, machine),
            Request::Brew(brew) => self.brew(now, brew, machine, parameters),
            Request::Run(function) => self.run(now, function, machine),
            Request::Beans(stock) => {
                self.stock = stock;
                if origin == Origin::Display {
                    self.refills = self.refills.wrapping_add(1);
                }
                return Outcome::Done;
            },
            Request::Keep(brew) => {
                let order = match brew {
                    Brew::Own(order) => order,
                    Brew::Usual(key) => Order { key, recipe: key.drink.given(key.size) },
                };
                return if parameters.keep_recipe(order).is_ok() { Outcome::Done } else { Outcome::Full };
            },
            Request::Restart => {
                let is_kept = matches!(origin, Origin::Module(storage) if is_kept(storage, parameters));
                if !is_kept || machine.view.function != Function::Standby {
                    return Outcome::Refused;
                }
                response.after = After::Restart;
                return Outcome::Done;
            },
            Request::Set(setting) => {
                parameters.change(setting);
                response.is_changed = true;
                return Outcome::Done;
            },
            // They have answers of their own.
            Request::Hello | Request::Recipe(_) => return Outcome::Done,
        };
        match command {
            Ok(wanted) => {
                if matches!(wanted, Command::Brew(_) | Command::Run(_)) {
                    self.launched = Some(now);
                }
                response.command = Some(wanted);
                Outcome::Done
            },
            Err(outcome) => {
                // The first try acknowledges a fault of the ready machine.
                response.command = (outcome == Outcome::Fault).then_some(Command::Confirm);
                outcome
            },
        }
    }

    /// Get the milliseconds since the last valid block of a firmware of the
    /// display board that knows these messages, or since the start.
    #[inline]
    #[must_use = "the time is only read"]
    pub fn silence(&self, now: Millis) -> u32 { now.since(self.last.unwrap_or_default()) }

    /// Get the message with the state for a `client`.
    fn state(&self, now: Millis, client: Client, machine: &Machine<'_>, parameters: &Parameters) -> Packet {
        let context = machine::Context {
            display:        match self.program(now) {
                None => Display::Absent,
                Some(Program::Firmware) => Display::Firmware,
                Some(Program::Loader) => Display::Loader,
            },
            is_module_lost: self.supervisor.is_failing(),
            losses:         self.losses,
            refills:        self.refills,
            stock:          self.stock,
        };
        let mut packet = Packet::new(STATE, client.is_greeted().into());
        packet.add(&machine.state(context, parameters).bytes());
        packet
    }

    /// Handle the time and the settings of the radio module. A module that is
    /// missing or turned off has to say Hello again.
    #[inline(never)]
    pub fn supervise(&mut self, now: Millis, parameters: &Parameters) {
        let was_there = matches!(self.supervisor, Supervisor::On(_));
        self.supervisor.step(now, parameters);
        if was_there && !matches!(self.supervisor, Supervisor::On(_)) {
            self.module.forget();
            self.stock = Stock::Enough;
        }
    }

    /// Get the message with the state for the radio module.
    #[inline(never)]
    #[must_use = "the message is only made"]
    pub fn tell(&self, now: Millis, machine: &Machine<'_>, parameters: &Parameters) -> Packet {
        self.state(now, self.module, machine, parameters)
    }

    /// Follow the machine, the changed values and the time.
    fn watch(&mut self, now: Millis, machine: &Machine<'_>, parameters: &mut Parameters) {
        machine.keep_fault(parameters);
        let news = parameters.take_news();
        self.display.tell(news);
        self.module.tell(news);
        if self.program(now) != Some(Program::Firmware) {
            self.display.forget();
        }
        self.supervise(now, parameters);
    }
}

/// Whether no change is lost with a restart. An EEPROM that takes none keeps
/// nothing anyway.
const fn is_kept(storage: Storage, parameters: &Parameters) -> bool {
    match storage {
        Storage::Failed | Storage::ReadOnly => true,
        Storage::Pending => false,
        Storage::Stored => !parameters.has_changes(),
    }
}

/// Get what the message with the `state` tells at once.
#[inline]
#[must_use = "the bytes are only read"]
pub fn told(state: &Packet) -> Option<Told> { state.content().first_chunk().map(|&bytes| (state.tag(), bytes)) }
