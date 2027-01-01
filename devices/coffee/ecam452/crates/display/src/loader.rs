//! Loader: it starts the firmware in the flash, and takes a new one from the
//! power board.
//!
//! The seal behind the firmware is erased first and written last, so a firmware
//! that is not whole has none.

use crate::{
    checksum::{Resume, START},
    exchange::{Block, Message, Pace, Program, Sender, Tempo, User},
    seal::{ERASED, Label, SEAL, SECTOR, SECTORS, WORD, Word, is_startable},
    update::{ANSWER, Answer, Outcome, Part, REQUEST, Request},
};
use ecam_model::time::Millis;

/// Time in ms after the first block of the power board in which a request holds
/// the loader.
const WINDOW: u32 = 500;

/// Longest wait in ms for this block.
const SILENCE: u32 = 5_000;

/// Time in ms without a request after which a whole firmware starts.
const PATIENCE: u32 = 10_000;

/// Time in ms in which the answer to a start is sent and can be asked again.
const FAREWELL: u32 = 50;

/// Light of a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    /// Off.
    Dark,
    /// On.
    Lit,
}

/// Link to the power board, clock and light.
pub trait Port {
    /// Send a block and get the one of the power board, `None` if the link
    /// hangs. It also feeds the watchdog.
    fn exchange(&mut self, block: &Block) -> Option<Block>;

    /// Get the time since the start.
    fn now(&mut self) -> Millis;

    /// Show whether the loader waits for an update.
    fn show(&mut self, light: Light);
}

/// Room for the firmware in the flash.
pub trait Room {
    /// Erase a sector of the room. The caller checks the content.
    fn erase(&mut self, sector: u32);

    /// Write an erased word at its distance from the start of the room. The
    /// caller checks the content.
    fn program(&mut self, place: u32, word: Word);

    /// Read a word, `None` for one that lost its supply while it was written.
    fn read(&mut self, place: u32) -> Option<Word>;
}

/// What to do after a pass.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    /// Another pass.
    Again,
    /// Start the firmware.
    Firmware,
}

/// What keeps the loader from a start.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stay {
    /// A request.
    Held,
    /// The power board has answered.
    Linked,
    /// Nothing yet.
    Silent,
}

/// Step of an update.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// These first sectors are not erased yet.
    Erase(u32),
    /// The flash did not take a change.
    Failed,
    /// The room is erased and takes the firmware.
    Write,
}

/// Loader with its hardware.
#[derive(Debug)]
pub struct Loader<P, R, C> {
    /// Message for the next exchange.
    answer:   Message,
    /// Calculator of the check values.
    checksum: C,
    /// Times of the exchanges.
    pace:     Pace,
    /// Link, clock and light.
    port:     P,
    /// Room for the firmware.
    room:     R,
    /// What keeps the loader.
    stay:     Stay,
    /// Time at which a whole firmware starts.
    until:    Millis,
    /// Firmware that is installed, and the step.
    update:   Option<(Label, Phase)>,
    /// Whole firmware.
    whole:    Option<Label>,
}

impl<P, R, C> Loader<P, R, C>
where
    P: Port,
    R: Room,
    C: Resume,
{
    /// Answer the request in a message.
    fn answer(&mut self, message: &Message, command: u8, request: Option<Request<'_>>) -> Option<Message> {
        let outcome = match request {
            Some(Request::Begin(label)) => self.begin(label),
            Some(Request::Finish(label)) => self.finish(label),
            None => Outcome::Refused,
            Some(Request::Start) if self.whole.is_none() => Outcome::Refused,
            Some(Request::Hold | Request::Restart | Request::Start) => Outcome::Done,
            Some(Request::Write(part)) => self.write(part),
        };
        let progress = match self.update {
            Some((_, Phase::Erase(left))) => {
                // nonzero: the room has sectors.
                SECTORS.saturating_sub(left).saturating_mul(1_000).checked_div(SECTORS).unwrap_or_default()
            },
            Some((_, Phase::Failed | Phase::Write)) | None => 0,
        };
        let answer = Answer {
            command,
            outcome,
            program: Program::Loader,
            progress: progress.saturating_cast(),
            version: self.whole.map(Label::version),
        };
        Message::new(ANSWER, message.tag(), &answer.to_bytes())
    }

    /// Begin an update.
    fn begin(&mut self, label: Label) -> Outcome {
        match self.update {
            Some((own, phase)) if own == label => match phase {
                Phase::Erase(_) => Outcome::Busy,
                Phase::Failed => self.give_up(),
                Phase::Write => Outcome::Done,
            },
            Some(_) | None => {
                self.whole = None;
                self.update = Some((label, Phase::Erase(SECTORS)));
                Outcome::Busy
            },
        }
    }

    /// Erase the next sector of an update, the one of the seal first.
    fn erase(&mut self) {
        let Some((label, Phase::Erase(left))) = self.update else { return };
        let sector = left.saturating_sub(1);
        self.room.erase(sector);
        let start = sector.saturating_mul(SECTOR);
        let is_erased =
            (start..start.saturating_add(SECTOR)).step_by(WORD).all(|place| self.room.read(place) == Some(ERASED));
        let phase = match sector {
            _ if !is_erased => Phase::Failed,
            0 => Phase::Write,
            _ => Phase::Erase(sector),
        };
        self.update = Some((label, phase));
    }

    /// Get the whole firmware of the room.
    fn find(&mut self) -> Option<Label> {
        let label = Label::from_seal(self.room.read(SEAL)?)?;
        self.is_firmware(label).then_some(label)
    }

    /// Finish an update.
    fn finish(&mut self, label: Label) -> Outcome {
        match self.update {
            Some((own, phase)) if own == label => match phase {
                Phase::Erase(_) => Outcome::Busy,
                Phase::Failed => self.give_up(),
                Phase::Write if self.whole.is_some() => Outcome::Done,
                Phase::Write if !self.is_firmware(label) => Outcome::Refused,
                Phase::Write => {
                    self.room.program(SEAL, label.to_seal());
                    self.whole = self.find();
                    if self.whole.is_some() { Outcome::Done } else { self.give_up() }
                },
            },
            Some(_) | None => Outcome::Refused,
        }
    }

    /// End an update that the flash did not take. The next one erases again.
    const fn give_up(&mut self) -> Outcome {
        self.update = None;
        Outcome::Failed
    }

    /// Whether the room has the firmware with this label, and it can start.
    fn is_firmware(&mut self, label: Label) -> bool {
        let mut sum = START;
        for place in (0..label.length()).step_by(WORD) {
            let Some(word) = self.room.read(place) else { return false };
            if place == 0 && !is_startable(&word, label.length()) {
                return false;
            }
            sum = self.checksum.resume(sum, &word);
        }
        sum == label.checksum()
    }

    /// Look at the firmware, and begin to wait for a request.
    #[inline]
    pub fn new(mut port: P, room: R, checksum: C) -> Self {
        let now = port.now();
        let mut loader = Self {
            answer: Message::NONE,
            checksum,
            pace: Pace::new(now),
            port,
            room,
            stay: Stay::Silent,
            until: now.after(SILENCE),
            update: None,
            whole: None,
        };
        loader.whole = loader.find();
        loader
    }

    /// Wait, or exchange a block and do what it asks for.
    #[inline]
    pub fn pass(&mut self) -> Next {
        let now = self.port.now();
        if now >= self.until {
            self.whole = self.find();
            if self.whole.is_some() {
                return Next::Firmware;
            }
            self.until = now.after(PATIENCE);
        }
        if self.pace.is_due(now) {
            let is_waiting = self.stay == Stay::Held || self.whole.is_none();
            self.port.show(if is_waiting { Light::Lit } else { Light::Dark });
            self.talk(now);
            self.erase();
        }
        Next::Again
    }

    /// Give the link back.
    #[inline]
    pub fn release(self) -> P { self.port }

    /// Exchange a block, and answer its request.
    fn talk(&mut self, begin: Millis) {
        let sender = Sender { program: Program::Loader, user: User::Away };
        let sent = self.answer.to_block(sender, &mut self.checksum);
        self.answer = Message::NONE;
        let block = self.port.exchange(&sent);
        let end = self.port.now();
        let Some((_, message)) = block.and_then(|own| Message::read(&own, &mut self.checksum)) else {
            self.pace.miss(end);
            return;
        };
        self.pace.plan(begin, end, if self.update.is_some() { Tempo::Quick } else { Tempo::Calm });
        if self.stay == Stay::Silent {
            self.stay = Stay::Linked;
            self.until = end.after(WINDOW);
        }
        if message.kind() != REQUEST {
            return;
        }
        let Some((command, request)) = Request::read(message.content()) else { return };
        match request {
            Some(Request::Begin(_) | Request::Finish(_) | Request::Hold | Request::Write(_)) => {
                self.stay = Stay::Held;
                self.until = end.after(PATIENCE);
            },
            Some(Request::Start) if self.whole.is_some() => self.until = end.after(FAREWELL),
            Some(Request::Restart | Request::Start) | None => {},
        }
        self.answer = self.answer(&message, command, request).unwrap_or(Message::NONE);
    }

    /// Write a part of the firmware.
    fn write(&mut self, Part { data, offset }: Part<'_>) -> Outcome {
        let Some((label, phase)) = self.update else { return Outcome::Refused };
        match phase {
            Phase::Erase(_) => return Outcome::Busy,
            Phase::Failed => return self.give_up(),
            Phase::Write => {},
        }
        if offset.saturating_add(data.len().saturating_cast()) > label.length() {
            return Outcome::Refused;
        }
        for (place, &word) in (offset..label.length()).step_by(WORD).zip(data.as_chunks::<WORD>().0) {
            let stored = self.room.read(place);
            if stored == Some(word) {
                continue;
            }
            // Nothing changes under a seal, and no word is written twice.
            if self.whole.is_some() || stored != Some(ERASED) {
                return self.give_up();
            }
            self.room.program(place, word);
            if self.room.read(place) != Some(word) {
                return self.give_up();
            }
        }
        Outcome::Done
    }
}

#[cfg(test)] mod tests;
