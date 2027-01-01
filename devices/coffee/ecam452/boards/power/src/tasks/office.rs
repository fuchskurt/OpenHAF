//! Handles all messages.

use crate::{
    board::{checksum::Checker, control_board::ControlBoard, loads::HAS_MECHANICS},
    tasks::now,
    wires::{Commands, Deliveries, Event, Heard, Reader, Snapshot, Writer},
};
use core::cell::RefCell;
use ecam_control::guard::{Sample, Switched};
use ecam_display::exchange::{Block, Message, Sender};
use ecam_model::{
    command::Command,
    demand::Auxiliary,
    record::Record,
    settings::{Settings, Storage},
    time::Millis,
};
use ecam_protocol::{
    link::{After, Link, Received, Response, Turn},
    machine::{Board, Machine},
    module::Supervisor,
    packet::{Damaged, Packet, Parser, Wire},
};
use ecam_settings::{
    parameters::Parameters,
    writer::{Access, Step, Writer as PageWriter},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};

/// Channels of the office.
pub struct Ports {
    /// Last conversion of the boiler sensor.
    pub boiler:     Reader<Option<Sample>>,
    /// Change of a parameter, for the EEPROM.
    pub changed:    &'static Event,
    /// Commands for the running program.
    pub commands:   &'static Commands,
    /// Change of the settings or of the supervision, for the radio module.
    pub configured: &'static Event,
    /// Last sign of the display board.
    pub heard:      Writer<Heard>,
    /// Messages for the radio module.
    pub radio:      &'static Deliveries,
    /// Changed settings.
    pub settings:   &'static Signal<CriticalSectionRawMutex, Settings>,
    /// State of the machine.
    pub snapshot:   Reader<Snapshot>,
    /// Auxiliary supply.
    pub supplied:   Reader<Auxiliary>,
    /// Loads that are on.
    pub switched:   Reader<Switched>,
}

/// Link and settings, which all messages share.
pub struct Office {
    /// CRC unit.
    checker:    Checker,
    /// Link to the other boards.
    link:       Link,
    /// Settings.
    parameters: &'static mut Parameters,
    /// Channels.
    ports:      Ports,
    /// Cause of the last reset.
    reset:      u32,
    /// Last outcome reported by the writer.
    storage:    Storage,
}

impl Office {
    /// Pass a command and changed settings on.
    fn act(&self, command: Option<Command>, is_changed: bool) {
        if let Some(wanted) = command {
            if self.ports.commands.is_full() {
                // The newest command counts.
                self.ports.commands.clear();
            }
            let _is_sent: bool = self.ports.commands.try_send(wanted).is_ok();
        }
        if is_changed {
            self.configure();
        }
        if self.parameters.has_changes() {
            self.ports.changed.signal(());
        }
    }

    /// Get the raw values of the board.
    fn board(&self) -> Board {
        Board {
            boiler:      self.ports.boiler.get().map_or(0, |sample| sample.reading.get()),
            is_supplied: self.ports.supplied.get() != Auxiliary::Off,
            reset:       self.reset,
            valves:      self.ports.switched.get().valves,
        }
    }

    /// Pass changed settings on.
    fn configure(&self) {
        self.ports.settings.signal(Settings { storage: self.storage, ..self.parameters.settings() });
        self.ports.configured.signal(());
    }

    /// Hand a message over to the radio module. One that does not take messages
    /// loses it.
    fn deliver(&self, delivery: Option<Packet>) {
        if let Some(message) = delivery {
            let _is_sent: bool = self.ports.radio.try_send(message).is_ok();
        }
    }

    /// Get the bytes of `packet` for the port.
    pub fn encode(&mut self, packet: &Packet) -> Option<Wire> { packet.to_wire(&mut self.checker) }

    /// Get the answer for a request that the display board did not answer in
    /// time.
    pub fn expire(&mut self) -> Option<Packet> { self.link.expire(now()) }

    /// Publish the last sign of the display board, and wake the task of the
    /// radio module if its supervision `before` changed.
    fn follow(&self, now: Millis, before: Supervisor) {
        let at = Millis::new(now.get().saturating_sub(self.link.silence(now).into()));
        let is_user_active = self.link.is_user_active(now);
        self.ports.heard.set(Heard { at, is_user_active });
        if *self.link.module() != before {
            self.ports.configured.signal(());
        }
    }

    /// Handle a `block` of the display board, `None` without one, and get the
    /// reply for the next exchange.
    fn handle(&mut self, block: Option<&Block>) -> Block {
        let now = now();
        let message = block.map(|bytes| Message::read(bytes, &mut self.checker));
        let received = message.as_ref().map_or(Received::Nothing, |read| {
            read.as_ref().map_or(Received::Damaged, |pair| Received::Block(&pair.0, &pair.1))
        });
        let snapshot = self.ports.snapshot.get();
        let machine = self.machine(&snapshot);
        let before = *self.link.module();
        let Turn { command, delivery, is_changed, reply } = self.link.handle(now, received, &machine, self.parameters);
        self.act(command, is_changed);
        self.deliver(delivery);
        self.follow(now, before);
        reply.to_message().to_block(Sender::default(), &mut self.checker)
    }

    /// Count a line error, or a damaged packet of the radio module.
    pub const fn lose(&mut self) { self.link.lose_packet(); }

    /// Get the state of the machine for the messages.
    #[inline(never)]
    fn machine<'state>(&self, snapshot: &'state Snapshot) -> Machine<'state> {
        Machine {
            board:       self.board(),
            demand:      &snapshot.demand,
            observation: &snapshot.observation,
            report:      &snapshot.report,
            view:        &snapshot.view,
        }
    }

    /// Create the office.
    pub fn new(parameters: &'static mut Parameters, checker: Checker, reset: u32, ports: Ports) -> Self {
        Self { checker, storage: parameters.settings().storage, link: Link::default(), parameters, ports, reset }
    }

    /// Get the message with changed values that is due for the radio module.
    pub fn news(&mut self) -> Option<Packet> {
        let snapshot = self.ports.snapshot.get();
        let machine = self.machine(&snapshot);
        self.link.news(now(), &machine, self.parameters)
    }

    /// Give `parser` a `byte`, and get the packet that it completes.
    pub fn parse(&mut self, parser: &mut Parser, byte: u8) -> Option<Packet> {
        parser.receive(byte, &mut self.checker).unwrap_or_else(|Damaged| {
            self.lose();
            None
        })
    }

    /// Apply a change by the program or the mechanics. One that the original
    /// does not accept is left out.
    pub fn record(&mut self, record: Record) {
        let before = self.parameters.choices();
        if self.parameters.apply(record).is_err() {
            return;
        }
        if self.parameters.choices() != before {
            self.configure();
        }
    }

    /// Handle a `packet` of the radio module, and get the answer and what
    /// follows it.
    pub fn request(&mut self, packet: &Packet) -> (Option<Packet>, After) {
        let now = now();
        let snapshot = self.ports.snapshot.get();
        let machine = self.machine(&snapshot);
        let before = *self.link.module();
        // A build without loads writes nothing.
        let storage = if HAS_MECHANICS { self.storage } else { Storage::ReadOnly };
        let Response { after, command, is_changed, reply } =
            self.link.request(now, (packet, storage), &machine, self.parameters);
        self.act(command, is_changed);
        self.follow(now, before);
        (reply, after)
    }

    /// Get the next step of `writer`, and tell the program when all changes are
    /// in the EEPROM.
    pub fn store(&mut self, writer: &mut PageWriter, access: Access) -> Step {
        let step = writer.step(now(), access, self.parameters, &mut self.checker);
        let storage = writer.status(self.parameters);
        if storage != self.storage {
            self.storage = storage;
            self.configure();
        }
        step
    }

    /// Handle the time and the settings of the radio module, and get its state.
    pub fn supervise(&mut self) -> Supervisor {
        self.link.supervise(now(), self.parameters);
        *self.link.module()
    }

    /// Get the message with the state for the radio module.
    pub fn tell(&self) -> Packet { self.link.tell(now(), &self.machine(&self.ports.snapshot.get()), self.parameters) }
}

/// Answer the display board.
#[embassy_executor::task]
pub async fn run(mut board: ControlBoard, office: &'static RefCell<Office>) -> ! {
    let mut reply = office.borrow_mut().handle(None);
    loop {
        let block = board.exchange(&reply).await;
        reply = office.borrow_mut().handle(block.as_ref());
    }
}
