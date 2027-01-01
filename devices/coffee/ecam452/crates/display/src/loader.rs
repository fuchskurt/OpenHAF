//! Loader: it exchanges blocks with the power board, takes updates, and copies
//! the firmware that starts into the RAM.
//!
//! Each pass does one step of a few ms at most, so the exchanges go on while
//! the flash erases.

use crate::{
    checksum::Resume,
    exchange::{Block, Message, Pace, Program, Sender, Tempo, User},
    flash::{Area, BLOCK, CHUNK, CHUNK_U32, ERASED, Fault, Flash, SECTOR, write},
    place::{self, Label, Look, SEAL, Scan, State, is_startable},
    time::{Clock, Moment, Span},
    update::{ANSWER, Answer, Outcome, Part, REQUEST, Request, Standing},
};

/// Time after a reset in which a request holds the loader.
const WINDOW: Span = Span::millis(300);

/// The same after the supply came on, from the first block of the power board
/// on. The radio module starts with it, too.
const LONG_WINDOW: Span = Span::millis(1_000);

/// Longest wait for this block. The power board needs about 4 s.
const SUPPLY: Span = Span::millis(10_000);

/// Time without a request after which a firmware starts.
const PATIENCE: Span = Span::millis(10_000);

/// Time in which the answer to a start is sent and can be asked again.
const FAREWELL: Span = Span::millis(50);

/// Time after which a flash without an answer is tried again.
const RETRY: Span = Span::millis(1_000);

/// Time of a step of the lights.
const BLINK: Span = Span::millis(250);

/// Lights of the keys.
const LIGHTS: usize = 4;

/// Times that a part is erased or read before it counts as damaged.
const ATTEMPTS: u8 = 3;

/// Light of a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light {
    /// Off.
    Dark,
    /// On.
    Lit,
}

/// Lights of the keys, in the order of their lines.
pub type Lights = [Light; LIGHTS];

/// Link and lights.
pub trait Board: Clock {
    /// Send a block and get the one of the power board, `None` if the link
    /// hangs.
    fn exchange(&mut self, block: &Block) -> Option<Block>;

    /// Show the state of the loader.
    fn show(&mut self, lights: Lights);
}

/// RAM that the firmware runs in.
pub trait Memory {
    /// Get its first bytes, nothing for more than it has.
    fn content(&self, length: u32) -> &[u8];

    /// Write `bytes` at a distance from its start.
    fn write(&mut self, offset: u32, bytes: &[u8]);
}

/// Why the loader starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause {
    /// Reset with the supply on.
    Reset,
    /// The supply came on.
    Supply,
}

/// What to do after a pass.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    /// Another pass.
    Again,
    /// Start the firmware in the RAM.
    Firmware,
}

/// What the loader is there for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Aim {
    /// Start a firmware.
    Leave,
    /// Wait for requests.
    Stay,
}

/// Check of a firmware that is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Checking {
    /// Times that it was damaged.
    reads: u8,
    /// Check.
    scan:  Scan,
}

/// Copy of a firmware into the RAM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Copying {
    /// Firmware.
    label:  Label,
    /// Bytes that are there.
    offset: u32,
    /// Times that the copy was damaged.
    reads:  u8,
}

/// Erase of the place, the seal first.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Erasing {
    /// Bytes that are erased, those of the seal included.
    done:  u32,
    /// Bytes of the next part that were read as empty after its erase.
    probe: u32,
    /// Times that it was erased.
    tries: u8,
}

/// Step of an update.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// The firmware is read back.
    Check(Checking),
    /// The seal is written.
    Done,
    /// The place is erased.
    Erase(Erasing),
    /// The flash did not take a change.
    Failed,
    /// The firmware is not the one that was announced.
    Refused,
    /// Parts are written, the last one up to this distance.
    Write(u32),
}

/// Update.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Session {
    /// Firmware.
    label: Label,
    /// Step.
    phase: Phase,
}

impl Session {
    /// Whether the place is erased now.
    const fn is_erasing(&self) -> bool { matches!(self.phase, Phase::Erase(_)) }

    /// Get the bytes of the erase.
    fn total(&self) -> u32 {
        self.label.length().checked_next_multiple_of(SECTOR).unwrap_or(u32::MAX).saturating_add(SECTOR)
    }
}

/// What a pass works on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Work {
    /// The flash did not answer, and is tried again at this time.
    Broken(Moment),
    /// A firmware is copied.
    Copy(Copying),
    /// Nothing.
    Idle,
    /// The place is read.
    Look(Look),
    /// The flash is not set up yet.
    Open,
    /// An update.
    Update(Session),
}

/// Parts of the board that the loader uses.
#[derive(Debug)]
pub struct Hardware<B, C, F, M> {
    /// Link, clock and lights.
    pub board:    B,
    /// Calculator of the check values.
    pub checksum: C,
    /// External flash.
    pub flash:    F,
    /// RAM for the firmware.
    pub memory:   M,
}

/// Loader.
#[derive(Debug)]
pub struct Loader<B, C, F, M> {
    /// What it is there for.
    aim:      Aim,
    /// Message for the next exchange.
    answer:   Message,
    /// Hardware.
    hardware: Hardware<B, C, F, M>,
    /// Whether the place is read again before the next start.
    is_stale: bool,
    /// Cause, until the time for a request has ended.
    opening:  Option<Cause>,
    /// Times of the exchanges.
    pace:     Pace,
    /// State of the place, once it is known.
    state:    Option<State>,
    /// End of the wait for a request.
    until:    Option<Moment>,
    /// Latest end of a running change of the flash.
    waits:    Option<Moment>,
    /// Work.
    work:     Work,
}

impl<B, C, F, M> Loader<B, C, F, M>
where
    B: Board,
    C: Resume,
    F: Flash,
    M: Memory,
{
    /// Go on with an update.
    fn advance(&mut self, now: Moment, mut session: Session) -> Result<(), Fault> {
        let Hardware { ref mut board, ref mut checksum, ref mut flash, memory: _ } = self.hardware;
        session.phase = match session.phase {
            Phase::Check(Checking { reads, mut scan }) => match scan.step(flash, checksum)? {
                None => Phase::Check(Checking { reads, scan }),
                Some(true) if place::seal(flash, board, checksum, session.label)? => {
                    self.state = Some(State::Fresh(session.label));
                    Phase::Done
                },
                Some(true) => Phase::Failed,
                Some(false) if reads < ATTEMPTS => {
                    Phase::Check(Checking { reads: reads.saturating_add(1), scan: Scan::new(session.label) })
                },
                Some(false) => Phase::Refused,
            },
            Phase::Erase(erasing) => self.erase(now, &session, erasing)?,
            Phase::Done | Phase::Failed | Phase::Refused | Phase::Write(_) => return Ok(()),
        };
        self.work = Work::Update(session);
        Ok(())
    }

    /// Answer a request.
    fn answer(&mut self, now: Moment, message: &Message) -> Option<Message> {
        let (command, request) = Request::read(message.content())?;
        let outcome = request.map_or(Outcome::Refused, |own| self.serve(now, own));
        let state = self.state.unwrap_or_default();
        let progress = match self.work {
            Work::Update(session) => match session.phase {
                Phase::Erase(Erasing { done, probe, tries: _ }) => {
                    let parts = done.saturating_add(probe).saturating_mul(1_000);
                    parts.checked_div(session.total()).unwrap_or_default()
                },
                Phase::Check(_) | Phase::Done | Phase::Failed | Phase::Refused | Phase::Write(_) => 0,
            },
            Work::Broken(_) | Work::Copy(_) | Work::Idle | Work::Look(_) | Work::Open => 0,
        };
        let answer = Answer {
            command,
            outcome,
            program: Program::Loader,
            progress: progress.saturating_cast(),
            standing: Standing::from(state),
            version: state.can_start().map_or([0; 3], Label::version),
        };
        Message::new(ANSWER, message.tag(), &answer.to_bytes())
    }

    /// Begin an update.
    fn begin(&mut self, label: Label) -> Outcome {
        if let Work::Update(session) = self.work
            && session.label == label
        {
            return match session.phase {
                Phase::Erase(_) => Outcome::Busy,
                Phase::Failed => self.give_up(),
                Phase::Check(_) | Phase::Done | Phase::Refused | Phase::Write(_) => Outcome::Done,
            };
        }
        if self.state.is_none() {
            return Outcome::Busy;
        }
        // The old firmware is not whole from now on.
        self.state = Some(State::Empty);
        self.work = Work::Update(Session { label, phase: Phase::Erase(Erasing::default()) });
        Outcome::Busy
    }

    /// Choose the next work.
    fn choose(&mut self, now: Moment) {
        let Some(state) = self.state else {
            self.work = Work::Look(Look::new());
            return;
        };
        if self.aim == Aim::Stay {
            return;
        }
        if let Some(label) = state.can_start() {
            self.work = Work::Copy(Copying { label, offset: 0, reads: 0 });
        } else {
            self.aim = Aim::Stay;
            self.is_stale = true;
            self.opening = None;
            self.until = Some(now.after(PATIENCE));
        }
    }

    /// Go on with the copy of a firmware.
    fn copy(&mut self, mut copying: Copying) -> Result<Next, Fault> {
        let Hardware { ref mut board, ref mut checksum, ref mut flash, ref mut memory } = self.hardware;
        let Copying { label, offset, reads } = copying;
        let mut buffer = [0; CHUNK];
        let length = label.length().saturating_sub(offset).min(CHUNK_U32);
        if length > 0 {
            let part = buffer.get_mut(..length.saturating_cast::<usize>()).unwrap_or_default();
            flash.read(offset, part)?;
            memory.write(offset, part);
            copying.offset = offset.saturating_add(length);
            self.work = Work::Copy(copying);
            return Ok(Next::Again);
        }
        let firmware = memory.content(label.length());
        let is_whole = checksum.crc32(firmware) == label.checksum() && is_startable(firmware, label.length());
        if !is_whole && reads < ATTEMPTS {
            self.work = Work::Copy(Copying { offset: 0, reads: reads.saturating_add(1), ..copying });
            return Ok(Next::Again);
        }
        let is_ready = is_whole
            && match self.state.unwrap_or_default() {
                State::Confirmed(_) => true,
                State::Fresh(_) => place::take_start(flash, board)?,
                State::Empty | State::Spent(_) => false,
            };
        if is_ready {
            return Ok(Next::Firmware);
        }
        self.state = Some(State::Empty);
        self.work = Work::Idle;
        Ok(Next::Again)
    }

    /// Go on with the erase of the place.
    fn erase(&mut self, now: Moment, session: &Session, erasing: Erasing) -> Result<Phase, Fault> {
        let Erasing { done, probe, tries } = erasing;
        if done >= session.total() {
            return Ok(Phase::Write(0));
        }
        let offset = done.checked_sub(SECTOR);
        let is_block = offset
            .is_some_and(|start| start.is_multiple_of(BLOCK) && start.saturating_add(BLOCK) <= session.label.length());
        let area = if is_block { Area::Block } else { Area::Sector };
        let address = offset.unwrap_or(SEAL);
        // Parts whose erase lost its supply can read as empty, so all are
        // erased.
        if tries > 0 {
            let mut buffer = [0; CHUNK];
            self.hardware.flash.read(address.saturating_add(probe), &mut buffer)?;
            if buffer.iter().all(|&byte| byte == ERASED) {
                let end = probe.saturating_add(CHUNK_U32);
                return Ok(Phase::Erase(if end < area.size() {
                    Erasing { probe: end, ..erasing }
                } else {
                    Erasing { done: done.saturating_add(area.size()), ..Erasing::default() }
                }));
            }
        }
        if tries >= ATTEMPTS {
            return Ok(Phase::Failed);
        }
        self.hardware.flash.erase(area, address)?;
        self.waits = Some(now.after(area.limit()));
        Ok(Phase::Erase(Erasing { done, probe: 0, tries: tries.saturating_add(1) }))
    }

    /// Go on with a start after the wait for a request.
    const fn expire(&mut self) {
        self.aim = Aim::Leave;
        self.until = None;
        if let Work::Update(_) = self.work {
            self.work = Work::Idle;
        }
        if self.is_stale {
            self.is_stale = false;
            self.state = None;
        }
    }

    /// Note that the flash does not answer.
    const fn fail(&mut self, now: Moment) {
        self.state = None;
        self.waits = None;
        self.work = Work::Broken(now.after(RETRY));
    }

    /// Finish an update.
    fn finish(&mut self, label: Label) -> Outcome {
        let Work::Update(ref mut session) = self.work else { return Outcome::Refused };
        if session.label != label {
            return Outcome::Refused;
        }
        match session.phase {
            Phase::Check(_) | Phase::Erase(_) => Outcome::Busy,
            Phase::Done => Outcome::Done,
            Phase::Failed => self.give_up(),
            Phase::Refused => {
                session.phase = Phase::Write(label.length());
                Outcome::Refused
            },
            Phase::Write(_) => {
                session.phase = Phase::Check(Checking { reads: 0, scan: Scan::new(label) });
                Outcome::Busy
            },
        }
    }

    /// End an update that the flash did not take, so that it can begin anew.
    const fn give_up(&mut self) -> Outcome {
        self.work = Work::Idle;
        Outcome::Failed
    }

    /// Leave the loader soon.
    const fn leave(&mut self, now: Moment) -> Outcome {
        let Some(state) = self.state else { return Outcome::Busy };
        let is_erasing = if let Work::Update(session) = self.work { session.is_erasing() } else { false };
        if is_erasing || state.can_start().is_none() {
            return Outcome::Refused;
        }
        self.aim = Aim::Stay;
        self.opening = None;
        self.until = Some(now.after(FAREWELL));
        self.work = Work::Idle;
        Outcome::Done
    }

    /// Get the lights.
    fn lights(&self, now: Moment) -> Lights {
        let count = match self.work {
            Work::Broken(_) => {
                if now.step(BLINK, 2) == 0 {
                    LIGHTS
                } else {
                    0
                }
            },
            Work::Update(Session { label, phase }) => match phase {
                Phase::Erase(_) | Phase::Failed => 1,
                Phase::Write(end) => {
                    let thirds = end.saturating_mul(3).checked_div(label.length()).unwrap_or_default();
                    thirds.saturating_cast::<usize>().min(2).saturating_add(1)
                },
                Phase::Check(_) | Phase::Refused => 3,
                Phase::Done => LIGHTS,
            },
            Work::Copy(_) | Work::Idle | Work::Look(_) | Work::Open => {
                let mut lights = [Light::Dark; LIGHTS];
                if self.aim == Aim::Stay && self.opening.is_none() {
                    let place = now.step(BLINK, LIGHTS.saturating_cast()).saturating_cast::<usize>();
                    lights.iter_mut().skip(place).take(1).for_each(|light| *light = Light::Lit);
                }
                return lights;
            },
        };
        let mut lights = [Light::Dark; LIGHTS];
        lights.iter_mut().take(count).for_each(|light| *light = Light::Lit);
        lights
    }

    /// Create a loader that starts with this `cause`.
    #[inline]
    pub fn new(mut hardware: Hardware<B, C, F, M>, cause: Cause) -> Self {
        let now = hardware.board.now();
        let window = match cause {
            Cause::Reset => WINDOW,
            Cause::Supply => SUPPLY,
        };
        Self {
            aim: Aim::Stay,
            answer: Message::NONE,
            hardware,
            is_stale: false,
            opening: Some(cause),
            pace: Pace::new(now),
            state: None,
            until: Some(now.after(window)),
            waits: None,
            work: Work::Open,
        }
    }

    /// Do the next step.
    #[inline]
    pub fn pass(&mut self) -> Next {
        let now = self.hardware.board.now();
        if self.until.is_some_and(|until| until.is_reached(now)) {
            self.expire();
        }
        let lights = self.lights(now);
        self.hardware.board.show(lights);
        if self.pace.is_due(now) {
            self.talk(now);
            return Next::Again;
        }
        self.step(now).unwrap_or_else(|Fault| {
            self.fail(now);
            Next::Again
        })
    }

    /// Give the hardware back.
    #[inline]
    pub fn release(self) -> Hardware<B, C, F, M> { self.hardware }

    /// Do what a request asks for.
    fn serve(&mut self, now: Moment, request: Request<'_>) -> Outcome {
        if request != Request::Restart && request != Request::Start {
            self.aim = Aim::Stay;
            self.opening = None;
            self.until = Some(now.after(PATIENCE));
            if let Work::Copy(_) = self.work {
                self.work = Work::Idle;
            }
        }
        if let (Work::Broken(_), false) = (self.work, request == Request::Restart) {
            return Outcome::Failed;
        }
        match request {
            Request::Begin(label) => self.begin(label),
            Request::Finish(label) => self.finish(label),
            Request::Hold if self.state.is_none() => Outcome::Busy,
            Request::Hold | Request::Restart => Outcome::Done,
            Request::Start => self.leave(now),
            Request::Write(part) => self.write(now, part),
        }
    }

    /// Go on with the work.
    fn step(&mut self, now: Moment) -> Result<Next, Fault> {
        if let Some(end) = self.waits {
            if self.hardware.flash.is_busy()? {
                return if end.is_reached(now) { Err(Fault) } else { Ok(Next::Again) };
            }
            self.waits = None;
        }
        let Hardware { board: _, ref mut checksum, ref mut flash, memory: _ } = self.hardware;
        match self.work {
            Work::Broken(at) if !at.is_reached(now) => {},
            Work::Broken(_) | Work::Open => {
                flash.open()?;
                self.work = Work::Idle;
            },
            Work::Copy(copying) => return self.copy(copying),
            Work::Idle => self.choose(now),
            Work::Look(ref mut look) => {
                if let Some(state) = look.step(flash, checksum)? {
                    self.state = Some(state);
                    self.work = Work::Idle;
                }
            },
            Work::Update(session) => self.advance(now, session)?,
        }
        Ok(Next::Again)
    }

    /// Exchange a block, and answer its request.
    fn talk(&mut self, begin: Moment) {
        let Hardware { ref mut board, ref mut checksum, flash: _, memory: _ } = self.hardware;
        let sender = Sender { program: Program::Loader, user: User::Away };
        let block = self.answer.to_block(sender, checksum);
        self.answer = Message::NONE;
        let answer = board.exchange(&block);
        let end = board.now();
        let Some((_, message)) = answer.and_then(|own| Message::read(&own, checksum)) else {
            self.pace.miss(end);
            return;
        };
        if self.opening == Some(Cause::Supply) {
            self.opening = Some(Cause::Reset);
            self.until = self.until.map(|until| until.earlier(end.after(LONG_WINDOW)));
        }
        if message.kind() == REQUEST {
            self.answer = self.answer(end, &message).unwrap_or(Message::NONE);
        }
        let tempo = if let Work::Update(_) = self.work { Tempo::Quick } else { Tempo::Calm };
        self.pace.plan(begin, end, tempo);
    }

    /// Write a part of the firmware.
    fn write(&mut self, now: Moment, Part { data, offset }: Part<'_>) -> Outcome {
        let Work::Update(ref mut session) = self.work else { return Outcome::Refused };
        let end = offset.saturating_add(data.len().saturating_cast());
        match session.phase {
            Phase::Erase(_) => return Outcome::Busy,
            Phase::Failed => return self.give_up(),
            _ if end > session.label.length() => return Outcome::Refused,
            Phase::Done => {},
            Phase::Check(_) | Phase::Refused | Phase::Write(_) => session.phase = Phase::Write(end),
        }
        let Hardware { ref mut board, checksum: _, ref mut flash, memory: _ } = self.hardware;
        match write(flash, board, offset, data) {
            Ok(true) => Outcome::Done,
            // A firmware with its seal stays.
            Ok(false) if session.phase == Phase::Done => Outcome::Refused,
            Ok(false) => self.give_up(),
            Err(Fault) => {
                self.fail(now);
                Outcome::Failed
            },
        }
    }
}

#[cfg(test)] mod tests;
