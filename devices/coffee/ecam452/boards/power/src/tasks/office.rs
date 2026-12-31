//! Handles all telegrams.

use crate::{
    board::{checksum::Checker, control_board::ControlBoard, loads::HAS_MECHANICS},
    tasks::now,
    wires::{Auxiliary, Commands, Deliveries, Event, Heard, Reader, Snapshot, Writer, Written},
};
use core::{cell::RefCell, mem};
use ecam_control::guard::{Sample, Switched};
use ecam_model::{
    command::Command,
    record::Record,
    settings::{Change, Settings, Storage},
    time::Millis,
};
use ecam_protocol::{
    frame::Frame,
    link::{After, Link, Response, Turn},
    machine::{Board, Machine},
    module::Supervisor,
    packet::{Packet, Parser, Wire},
};
use ecam_settings::{
    id::Id,
    parameters::Parameters,
    writer::{Access, Step, Writer as PageWriter},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};

/// Switch of a new water filter, which the control board has to know.
const FILTERED: u32 = 0x80;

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
    /// Last sign of the control board.
    pub heard:      Writer<Heard>,
    /// Messages for the radio module.
    pub radio:      &'static Deliveries,
    /// Changed settings.
    pub settings:   &'static Signal<CriticalSectionRawMutex, Settings>,
    /// State of the machine.
    pub snapshot:   Reader<Snapshot>,
    /// Supply of the other boards.
    pub supplied:   Reader<Auxiliary>,
    /// Loads that are on.
    pub switched:   Reader<Switched>,
    /// Settings before and after a telegram has changed them.
    pub written:    &'static Written,
}

/// Link and settings, which all telegrams share.
pub struct Office {
    /// CRC unit.
    checker:      Checker,
    /// Whether the control board has to know when the restored settings are in
    /// the EEPROM.
    is_restoring: bool,
    /// Link to the control board.
    link:         Link,
    /// Settings.
    parameters:   &'static mut Parameters,
    /// Channels.
    ports:        Ports,
    /// Cause of the last reset.
    reset:        u32,
    /// Last outcome reported by the writer.
    storage:      Storage,
}

impl Office {
    /// Pass a command and a change of the `old` settings on.
    fn act(&self, command: Option<Command>, old: Option<Settings>) {
        if let Some(wanted) = command {
            if self.ports.commands.is_full() {
                // The newest command counts.
                self.ports.commands.clear();
            }
            let _is_sent: bool = self.ports.commands.try_send(wanted).is_ok();
        }
        if let Some(before) = old {
            self.configure();
            let change = Change { known: before, new: self.parameters.settings() };
            self.ports.written.signal(change.after(self.ports.written.try_take()));
        }
        if self.parameters.has_changes() {
            self.ports.changed.signal(());
        }
    }

    /// Get the raw values of the board.
    fn board(&self) -> Board {
        Board {
            boiler:      self.ports.boiler.get().map_or(0, |sample| sample.reading.get()),
            is_supplied: self.ports.supplied.get() == Auxiliary::On,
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

    /// Get the answer for a request that the control board did not answer in
    /// time.
    pub fn expire(&mut self) -> Option<Packet> { self.link.expire(now()) }

    /// Publish the last sign of the control board, and wake the task of the
    /// radio module if its supervision `before` changed.
    fn follow(&self, now: Millis, before: Supervisor) {
        let at = Millis::new(now.get().saturating_sub(self.link.silence(now).into()));
        let is_user_active = self.link.is_user_active(now);
        self.ports.heard.set(Heard { at, is_user_active });
        if *self.link.module() != before {
            self.ports.configured.signal(());
        }
    }

    /// Handle the end of an exchange with the control board, and get the next
    /// reply.
    fn handle(&mut self, request: Option<&Frame>) -> Frame {
        let now = now();
        let snapshot = self.ports.snapshot.get();
        let machine = self.machine(&snapshot);
        let before = *self.link.module();
        let known = self.parameters.settings();
        let Turn { command, delivery, is_changed, reply } =
            self.link.handle(now, request, &machine, self.parameters, &mut self.checker);
        self.act(command, is_changed.then_some(known));
        self.deliver(delivery);
        self.follow(now, before);
        reply
    }

    /// Get the state of the machine for the telegrams.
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
        Self {
            checker,
            is_restoring: false,
            storage: parameters.settings().storage,
            link: Link::default(),
            parameters,
            ports,
            reset,
        }
    }

    /// Give `parser` a `byte`, and get the packet that it completes.
    pub fn parse(&mut self, parser: &mut Parser, byte: u8) -> Option<Packet> { parser.receive(byte, &mut self.checker) }

    /// Apply a change by the program or the mechanics. One that the original
    /// does not accept is left out.
    pub fn record(&mut self, record: Record) {
        let before = self.parameters.choices();
        if self.parameters.apply(record).is_err() {
            return;
        }
        self.is_restoring |= matches!(record, Record::Restore);
        if matches!(record, Record::SetBits(parameter, FILTERED) if parameter.get() == Id::FLAGS.get()) {
            self.link.remind(now());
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
        let known = self.parameters.settings();
        // A build without loads writes nothing.
        let storage = if HAS_MECHANICS { self.storage } else { Storage::ReadOnly };
        let Response { after, command, is_changed, reply } =
            self.link.request(now, (packet, storage), &machine, self.parameters, &mut self.checker);
        self.act(command, is_changed.then_some(known));
        self.follow(now, before);
        (reply, after)
    }

    /// Get the next step of `writer`, and tell the program and the control
    /// board when all changes are in the EEPROM.
    pub fn store(&mut self, writer: &mut PageWriter, access: Access) -> Step {
        let step = writer.step(now(), access, self.parameters, &mut self.checker);
        let storage = writer.status(self.parameters);
        if storage != self.storage {
            self.storage = storage;
            self.configure();
        }
        if storage != Storage::Pending && mem::take(&mut self.is_restoring) && storage == Storage::Stored {
            self.link.remind(now());
        }
        step
    }

    /// Handle the time and the settings of the radio module, and get its state.
    pub fn supervise(&mut self) -> Supervisor {
        self.link.supervise(now(), self.parameters);
        *self.link.module()
    }

    /// Get the message with the state for the radio module.
    pub fn tell(&self) -> Packet { self.link.state(&self.machine(&self.ports.snapshot.get()), self.parameters) }
}

/// Answer the control board.
#[embassy_executor::task]
pub async fn run(mut board: ControlBoard, office: &'static RefCell<Office>) -> ! {
    let mut reply = office.borrow_mut().handle(None);
    loop {
        let Ok(request) = board.exchange(&reply).await else {
            reply = office.borrow_mut().handle(None);
            continue;
        };
        reply = office.borrow_mut().handle(request.as_ref());
    }
}
