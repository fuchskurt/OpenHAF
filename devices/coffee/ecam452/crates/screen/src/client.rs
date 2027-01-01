//! Talk with the power board: it says Hello, asks for what the user wants, and
//! keeps what the power board sends by itself.

use crate::store::Store;
#[cfg(feature = "surface")]
use core::num::NonZeroU8;
use ecam_display::{exchange::Message, firmware::Resident, trial::Program, update::REQUEST};
use ecam_messages::{
    recipe::{Key, Order},
    request::{ANSWER, Act, Greeting, HELLO, Outcome, Request, STATE, VALUES, VERSION},
    state::{Function, State},
    values,
};
use ecam_model::time::Millis;
#[cfg(feature = "surface")]
use ecam_talk::{
    answer::Press,
    request::Clock,
    tile::{COUNT, Place, Tile},
};
use ecam_talk::{
    answer::{self, Glance, plain},
    news::{Item, News, Stage},
    request::{self as talk, Look},
};

/// Tiles.
#[cfg(feature = "surface")]
const TILES: usize = COUNT.saturating_cast();

/// Most presses that wait.
#[cfg(feature = "surface")]
const PUSHES: usize = 6;

/// Version and update that are not known.
const EMPTY: Item = Item { offered: None, running: None, stage: Stage::None };

/// No news.
pub(crate) const NO_NEWS: News = News { display: EMPTY, module: EMPTY, pictures: EMPTY, power: EMPTY };

/// Time in ms without an answer after which a request is given up.
const PATIENCE: u32 = 1_000;

/// Time in ms after which a Hello is repeated. The power board does each one.
const AGAIN: u32 = 100;

/// Time in ms after the answer to a Hello in which an older block can tell that
/// the power board knows no Hello.
const SETTLED: u32 = 100;

/// Time in ms without a Look after which Home Assistant counts as gone.
#[cfg(feature = "surface")]
const AWAY: u32 = 10_000;

/// Longest time in ms for which the time goes on without a Look.
#[cfg(feature = "surface")]
const ALONE: u32 = 600_000;

/// Time in ms for which a board can be silent after its update was announced.
const SILENCE: u32 = 120_000;

/// Time in ms after which a press that nobody has taken is forgotten.
#[cfg(feature = "surface")]
const PRESS: u32 = 5_000;

/// Requests that wait.
const ROOM: usize = 4;

/// How a request of the user has ended without success.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Failure {
    /// Home Assistant has not taken a press.
    #[cfg(feature = "surface")]
    Press,
    /// The power board has refused it.
    Refused(Outcome, Request),
    /// The power board did not answer.
    Silent,
}

/// Touch panel, without which nobody can stop or answer anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Panel {
    /// It does not answer.
    Broken,
    /// It works.
    Found,
    /// It has not answered yet.
    Sought,
}

/// Version of the power board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Peer {
    /// It has other messages.
    Foreign(Greeting),
    /// It has the same messages.
    Known(Greeting),
    /// It has not answered yet.
    Unknown,
}

/// Request on its way.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Waiting {
    /// Request.
    request: Request,
    /// First block with it.
    since:   Option<Millis>,
    /// Tag.
    tag:     u8,
}

/// What the board knows of itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Vitals {
    /// Longest time of a picture in 0.1 ms, `None` before one was measured.
    pub frame:      Option<u16>,
    /// Temperature of the chip in °C, `None` if it is not measured.
    pub heat:       Option<u8>,
    /// Whether 272 MHz need the plug to be pulled once.
    pub needs_plug: bool,
    /// Version of the pictures, `None` without whole ones.
    pub pictures:   Option<[u8; 3]>,
    /// Program that runs.
    pub program:    Program,
    /// Pictures for a second that the page has.
    pub rate:       u8,
}

/// When the display restarts with new pictures.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Renewal {
    /// In the next standby.
    Later,
    /// Not at all.
    None,
    /// Now.
    Now,
}

/// What Home Assistant has told with its last Look.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Home {
    /// Time of the Look.
    at:   Millis,
    /// Look.
    look: Look,
}

/// Press of a tile with its time.
#[cfg(feature = "surface")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Push {
    /// Press.
    press: Press,
    /// Time.
    since: Millis,
}

/// Client of the power board.
#[derive(Debug)]
pub struct Client {
    /// Tag of the changed values to acknowledge.
    acknowledged: Option<u8>,
    /// Answer to a message of an update.
    answer:       Option<Message>,
    /// Request for the external flash, until the board has taken it.
    errand:       Option<Message>,
    /// How the last request has ended, until somebody has seen it.
    failure:      Option<Failure>,
    /// Last Hello.
    greeted:      Option<Millis>,
    /// Tag of the Hello, which tells its answer from an older one.
    hello:        u8,
    /// Last Look of the radio module.
    home:         Option<Home>,
    /// Whether the page of the standby is shown while the machine is on.
    #[cfg(feature = "surface")]
    is_home:      bool,
    /// Recipe that the power board has to send.
    needed:       Option<Key>,
    /// Versions and updates with the time at which they came.
    news:         (News, Millis),
    /// Touch panel.
    panel:        Panel,
    /// Version of the power board.
    peer:         Peer,
    /// Number of the last press.
    #[cfg(feature = "surface")]
    pushed:       NonZeroU8,
    /// Presses of tiles that the radio module has not taken, the first one
    /// first, and at most one for each tile.
    #[cfg(feature = "surface")]
    pushes:       [Option<Push>; PUSHES],
    /// Recipe that the power board has.
    recipe:       Option<Order>,
    /// When the display restarts with new pictures.
    renewal:      Renewal,
    /// What the firmware owes to its loader.
    resident:     Resident,
    /// Answer to the last Hello.
    settled:      Millis,
    /// State of the machine.
    state:        Option<State>,
    /// Values.
    store:        Store,
    /// Tag of the last request.
    tag:          u8,
    /// Tiles.
    #[cfg(feature = "surface")]
    tiles:        [Option<Tile>; TILES],
    /// Version of the program.
    version:      [u8; 3],
    /// What the board knows of itself.
    vitals:       Vitals,
    /// Requests that wait, the first one first.
    waiting:      [Option<Waiting>; ROOM],
}

impl Client {
    /// Ask for something. Without room it is given up.
    pub(crate) fn ask(&mut self, request: Request) {
        if matches!(request, Request::Act(Act::Stop)) {
            self.waiting = [None; ROOM];
        }
        let tag = self.next_tag();
        match self.waiting.iter_mut().find(|place| place.is_none()) {
            Some(place) => *place = Some(Waiting { request, since: None, tag }),
            None => self.failure = Some(Failure::Silent),
        }
    }

    /// Take the first request off.
    const fn drop_first(&mut self) {
        let [_, second, third, fourth] = self.waiting;
        self.waiting = [second, third, fourth, None];
    }

    /// Answer a Look after which the press `taken` is done.
    #[cfg(feature = "surface")]
    fn glance(&mut self, now: Millis, taken: u8) -> Glance {
        if self.pushes[0].is_some_and(|own| own.press.number.get() == taken) {
            let [_, second, third, fourth, fifth, sixth] = self.pushes;
            self.pushes = [second, third, fourth, fifth, sixth, None];
        }
        let press = self.pushes[0].map(|own| own.press);
        Glance { has_tiles: self.has_tiles(now), press, ..self.plain_glance() }
    }

    /// Say Hello again, and forget what the power board has sent.
    fn greet(&mut self) {
        self.acknowledged = None;
        self.greeted = None;
        self.hello = self.next_tag();
        self.needed = self.recipe.map(|order| order.key);
        self.peer = Peer::Unknown;
        self.recipe = None;
        self.state = None;
        self.store.clear();
        self.waiting = [None; ROOM];
    }

    /// Whether Home Assistant has told the time.
    #[cfg(feature = "surface")]
    pub(crate) fn has_clock(&self) -> bool { self.home.is_some_and(|own| own.look.clock.is_some()) }

    /// Whether the tank has a water filter.
    pub(crate) fn has_filter(&self) -> bool { self.store.switches().is_some_and(|own| own.has_filter) }

    /// Whether the tiles can be shown: the page of the standby is there, and
    /// Home Assistant is.
    #[cfg(feature = "surface")]
    pub(crate) fn has_tiles(&self, now: Millis) -> bool {
        let is_home = self.home.is_some_and(|own| own.look.is_linked && now < own.at.after(AWAY));
        is_home
            && (self.is_home || self.state.is_some_and(|state| state.function == Function::Standby))
            && self.tiles.iter().any(Option::is_some)
    }

    /// Whether the power board answers.
    #[inline]
    #[must_use = "the link is only checked"]
    pub fn is_linked(&self, now: Millis) -> bool { self.resident.is_linked(now) }

    /// Whether new pictures wait for a restart.
    pub(crate) fn is_ready_to_renew(&self) -> bool { self.renewal == Renewal::Later }

    /// Whether the display has to restart for new pictures: with the key at
    /// once, else in the standby. The last answer goes first, as the request
    /// for the restart would come again without it.
    #[inline]
    #[must_use = "the chip has to be reset"]
    pub fn is_renewing(&self) -> bool {
        let is_off = self.state.is_some_and(|state| state.function == Function::Standby);
        self.answer.is_none() && (self.renewal == Renewal::Now || self.renewal == Renewal::Later && is_off)
    }

    /// Whether the chip has to be reset now, after which the loader takes
    /// another firmware.
    #[inline]
    #[must_use = "the chip has to be reset"]
    pub fn is_restarting(&self, now: Millis) -> bool { self.resident.is_restarting(now) }

    /// Whether an update runs or was announced just now.
    pub(crate) fn is_updating(&self, now: Millis) -> bool {
        let (news, at) = self.news;
        let has_begun = |item: Item| matches!(item.stage, Stage::Announced | Stage::Running(_));
        now < at.after(SILENCE) && [news.display, news.module, news.pictures, news.power].into_iter().any(has_begun)
    }

    /// Get the recipe for `key` if the power board has sent it.
    #[cfg(feature = "surface")]
    pub(crate) fn known(&self, key: Key) -> Option<Order> { self.recipe.filter(|own| own.key == key) }

    /// Create the client of a firmware with this `version`.
    #[inline]
    #[must_use = "the client is only made"]
    pub const fn new(version: [u8; 3]) -> Self {
        Self {
            acknowledged: None,
            answer: None,
            errand: None,
            failure: None,
            greeted: None,
            hello: 1,
            home: None,
            #[cfg(feature = "surface")]
            is_home: false,
            news: (NO_NEWS, Millis::START),
            needed: None,
            panel: Panel::Sought,
            peer: Peer::Unknown,
            #[cfg(feature = "surface")]
            pushed: NonZeroU8::MIN,
            #[cfg(feature = "surface")]
            pushes: [None; PUSHES],
            recipe: None,
            renewal: Renewal::None,
            resident: Resident::new(version),
            settled: Millis::START,
            state: None,
            store: Store::new(),
            tag: 1,
            #[cfg(feature = "surface")]
            tiles: [const { None }; TILES],
            version,
            vitals: Vitals {
                frame:      None,
                heat:       None,
                needs_plug: false,
                pictures:   None,
                program:    Program::Plain,
                rate:       0,
            },
            waiting: [None; ROOM],
        }
    }

    /// Get versions and updates.
    pub(crate) const fn news(&self) -> &News { &self.news.0 }

    /// Get the message for the next block.
    #[inline]
    pub fn next(&mut self, now: Millis) -> Message {
        if let Some(answer) = self.answer.take() {
            return answer;
        }
        if let Some(tag) = self.acknowledged.take() {
            return message(VALUES | ANSWER, tag, &[]);
        }
        match self.peer {
            Peer::Foreign(_) => Message::NONE,
            Peer::Known(_) => self.next_request(now),
            Peer::Unknown if self.panel != Panel::Found => Message::NONE,
            Peer::Unknown if self.greeted.is_some_and(|at| now < at.after(AGAIN)) => Message::NONE,
            Peer::Unknown => {
                self.greeted = Some(now);
                send(&Request::Hello, self.hello)
            },
        }
    }

    /// Get the block with the first request.
    fn next_request(&mut self, now: Millis) -> Message {
        if let [Some(first), ..] = self.waiting
            && first.since.is_some_and(|since| now >= since.after(PATIENCE))
        {
            if !matches!(first.request, Request::Recipe(_)) {
                self.failure = Some(Failure::Silent);
            }
            self.drop_first();
        }
        if self.waiting.iter().all(Option::is_none)
            && let Some(key) = self.needed.take()
        {
            self.ask(Request::Recipe(key));
        }
        let [Some(ref mut first), ..] = self.waiting else { return Message::NONE };
        first.since.get_or_insert(now);
        send(&first.request, first.tag)
    }

    /// Get the tag of the next request.
    fn next_tag(&mut self) -> u8 {
        self.tag = self.tag.checked_add(1).unwrap_or(1);
        self.tag
    }

    /// Get the touch panel.
    pub(crate) const fn panel(&self) -> Panel { self.panel }

    /// Get the version of the power board.
    pub(crate) const fn peer(&self) -> Peer { self.peer }

    /// Answer a Look without tiles.
    const fn plain_glance(&self) -> Glance {
        let Vitals { frame: _, heat: _, needs_plug, pictures, program, rate: _ } = self.vitals;
        Glance { has_tiles: false, needs_plug, pictures, press: None, program }
    }

    /// Press a tile. Without room the press has failed.
    #[cfg(feature = "surface")]
    pub(crate) fn push(&mut self, now: Millis, place: Place) {
        if self.pushes.iter().flatten().any(|own| own.press.place == place) {
            return;
        }
        let Some(free) = self.pushes.iter_mut().find(|own| own.is_none()) else {
            self.failure = Some(Failure::Press);
            return;
        };
        self.pushed = self.pushed.checked_add(1).unwrap_or(NonZeroU8::MIN);
        *free = Some(Push { press: Press { number: self.pushed, place }, since: now });
    }

    /// Take the `message` of a valid block. Returns whether the pages can have
    /// changed.
    #[inline]
    pub fn receive(&mut self, now: Millis, message: &Message) -> bool {
        // A power board that was silent can have another firmware.
        if self.peer != Peer::Unknown && !self.resident.is_linked(now) {
            self.greet();
        }
        self.answer = self.resident.receive(now, message);
        if message.kind() == REQUEST
            && self.answer.is_none()
            && let Some((command, request)) = talk::Request::read(message.content())
        {
            return self.take_talk(now, message, command, request);
        }
        match (message.kind(), self.peer) {
            (STATE, Peer::Known(_)) => self.take_state(now, message),
            (VALUES, Peer::Known(_)) => self.take_values(message),
            (kind, Peer::Unknown) if kind == HELLO | ANSWER && message.tag() == self.hello => {
                let Some(greeting) = Greeting::from_bytes(message.content()) else { return false };
                self.peer = if greeting.version == VERSION { Peer::Known(greeting) } else { Peer::Foreign(greeting) };
                self.settled = now.after(SETTLED);
                true
            },
            (_, Peer::Known(_)) => self.take_answer(message),
            _ => false,
        }
    }

    /// Get the recipe for `key`, and ask for it if the power board has not sent
    /// it yet.
    pub(crate) fn recipe(&mut self, key: Key) -> Option<Order> {
        if let Some(order) = self.recipe.filter(|own| own.key == key) {
            return Some(order);
        }
        self.recipe = None;
        self.needed = Some(key);
        None
    }

    /// Restart the display with new pictures now.
    pub(crate) const fn renew(&mut self) { self.renewal = Renewal::Now; }

    /// Send the answer of the board to a request that it has taken.
    #[inline]
    pub const fn reply(&mut self, answer: Message) { self.answer = Some(answer); }

    /// Tell whether the page of the standby is shown while the machine is on.
    #[cfg(feature = "surface")]
    pub(crate) const fn show_home(&mut self, is_home: bool) { self.is_home = is_home; }

    /// Get the state of the machine, `None` before it has come.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn state(&self) -> Option<&State> { self.state.as_ref() }

    /// Get the values.
    pub(crate) const fn store(&self) -> &Store { &self.store }

    /// Take the answer to the first request.
    fn take_answer(&mut self, message: &Message) -> bool {
        let [Some(first), ..] = self.waiting else { return false };
        let (kind, _) = first.request.message();
        if message.kind() != kind | ANSWER || message.tag() != first.tag || first.since.is_none() {
            return false;
        }
        let Some((&code, content)) = message.content().split_first() else { return false };
        self.drop_first();
        let outcome = Outcome::from_code(code).unwrap_or(Outcome::Invalid);
        if let Request::Recipe(key) = first.request {
            self.recipe = content.as_array().and_then(|&bytes| Order::from_bytes(bytes));
            self.needed = self.needed.filter(|&other| other != key);
        } else if outcome != Outcome::Done {
            self.failure = Some(Failure::Refused(outcome, first.request));
        } else {
            // What has changed comes by itself.
        }
        true
    }

    /// Get a request for the external flash, once. The board answers it with
    /// [`Self::reply`].
    #[inline]
    pub const fn take_errand(&mut self) -> Option<Message> { self.errand.take() }

    /// Get how the last request has failed, once.
    #[cfg(not(feature = "surface"))]
    pub(crate) const fn take_failure(&mut self, _now: Millis) -> Option<Failure> { self.failure.take() }

    /// Get how the last request or press has failed, once.
    #[cfg(feature = "surface")]
    pub(crate) fn take_failure(&mut self, now: Millis) -> Option<Failure> {
        if self.pushes.iter().flatten().any(|own| now >= own.since.after(PRESS)) {
            // Nobody takes the later ones either.
            self.pushes = [None; PUSHES];
            return Some(Failure::Press);
        }
        self.failure.take()
    }

    /// Take whether the touch panel works. Before that there is no Hello, and
    /// the power board starts nothing.
    #[inline]
    pub const fn take_panel(&mut self, is_found: bool) {
        self.panel = if is_found { Panel::Found } else { Panel::Broken };
    }

    /// Take the state, and say Hello if the power board knows none.
    fn take_state(&mut self, now: Millis, message: &Message) -> bool {
        if message.tag() == 0 && now >= self.settled {
            self.greet();
            return true;
        }
        let state = State::from_bytes(message.content());
        if state.is_none() || state == self.state {
            return false;
        }
        self.state = state;
        true
    }

    /// Take a request of the radio module for the `command`.
    fn take_talk(&mut self, now: Millis, message: &Message, command: u8, asked: Option<talk::Request<'_>>) -> bool {
        let tag = message.tag();
        let Some(request) = asked else {
            self.answer = Some(plain(tag, command, answer::Outcome::Refused));
            return false;
        };
        match request {
            talk::Request::Look(look) => {
                self.home = Some(Home { at: now, look });
                #[cfg(feature = "surface")]
                let glance = self.glance(now, look.taken);
                #[cfg(not(feature = "surface"))]
                let glance = self.plain_glance();
                self.answer = Some(answer::glance(tag, glance));
                return true;
            },
            talk::Request::News(news) => self.news = (news, now),
            talk::Request::Renew => self.renewal = Renewal::Later,
            talk::Request::Store { length: _, sector: _, sum: _ }
            | talk::Request::Sums(..)
            | talk::Request::Write { data: _, offset: _, sector: _ } => {
                self.errand = Some(*message);
                return false;
            },
            #[cfg(feature = "surface")]
            talk::Request::Tile(place, tile) => {
                if let Some(own) = self.tiles.get_mut(usize::from(place.get())) {
                    *own = tile;
                }
            },
            #[cfg(not(feature = "surface"))]
            talk::Request::Tile(..) => {},
        }
        self.answer = Some(plain(tag, command, answer::Outcome::Done));
        true
    }

    /// Take changed values.
    fn take_values(&mut self, message: &Message) -> bool {
        self.acknowledged = Some(message.tag());
        for (number, value) in values::read(message.content()) {
            if self.store.take(number, value)
                && let Some(order) = self.recipe.take()
            {
                self.needed = Some(order.key);
            }
        }
        true
    }

    /// Tell what the board knows of itself.
    #[inline]
    pub const fn tell(&mut self, vitals: Vitals) { self.vitals = vitals; }

    /// Get a tile.
    #[cfg(feature = "surface")]
    pub(crate) fn tile(&self, place: Place) -> Option<&Tile> { self.tiles.get(usize::from(place.get()))?.as_ref() }

    /// Get date and time, which go on between two Looks. At midnight they wait
    /// for the next one.
    #[cfg(feature = "surface")]
    pub(crate) fn time(&self, now: Millis) -> Option<Clock> {
        let own = self.home?;
        let clock = own.look.clock?;
        let passed = Some(now.since(own.at)).filter(|&time| time < ALONE)?;
        // nonzero: a constant.
        let minutes = clock.minutes.saturating_add(passed.wrapping_div(60_000).saturating_cast()).min(1_439);
        Some(Clock { minutes, ..clock })
    }

    /// Get the version of the program.
    pub(crate) const fn version(&self) -> [u8; 3] { self.version }

    /// Get what the board knows of itself.
    pub(crate) const fn vitals(&self) -> &Vitals { &self.vitals }
}

/// Create a message, which always has room for its content.
fn message(kind: u8, tag: u8, content: &[u8]) -> Message { Message::new(kind, tag, content).unwrap_or(Message::NONE) }

/// Get the message of a `request`.
fn send(request: &Request, tag: u8) -> Message {
    let (kind, content) = request.message();
    message(kind, tag, content.as_slice())
}

#[cfg(test)] mod tests;
