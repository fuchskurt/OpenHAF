//! Talk with the power board: it says Hello, asks for what the user wants, and
//! keeps what the power board sends by itself.

use crate::store::Store;
use ecam_display::{exchange::Message, firmware::Resident};
use ecam_messages::{
    recipe::{Key, Order},
    request::{ANSWER, Act, Greeting, HELLO, Outcome, Request, STATE, VALUES, VERSION},
    state::State,
    values,
};
use ecam_model::time::Millis;

/// Time in ms without an answer after which a request is given up.
const PATIENCE: u32 = 1_000;

/// Time in ms after which a Hello is repeated. The power board does each one.
const AGAIN: u32 = 100;

/// Time in ms after the answer to a Hello in which an older block can tell that
/// the power board knows no Hello.
const SETTLED: u32 = 100;

/// Requests that wait.
const ROOM: usize = 4;

/// How a request of the user has ended without success.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Failure {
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

/// Client of the power board.
#[derive(Debug)]
pub struct Client {
    /// Tag of the changed values to acknowledge.
    acknowledged: Option<u8>,
    /// Answer to a message of an update.
    answer:       Option<Message>,
    /// How the last request has ended, until somebody has seen it.
    failure:      Option<Failure>,
    /// Last Hello.
    greeted:      Option<Millis>,
    /// Tag of the Hello, which tells its answer from an older one.
    hello:        u8,
    /// Recipe that the power board has to send.
    needed:       Option<Key>,
    /// Touch panel.
    panel:        Panel,
    /// Version of the power board.
    peer:         Peer,
    /// Recipe that the power board has.
    recipe:       Option<Order>,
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

    /// Tell that the touch panel works. Before that there is no Hello, and the
    /// power board starts nothing.
    #[inline]
    pub const fn find_panel(&mut self) { self.panel = Panel::Found; }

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

    /// Whether the power board answers.
    #[inline]
    #[must_use = "the link is only checked"]
    pub fn is_linked(&self, now: Millis) -> bool { self.resident.is_linked(now) }

    /// Whether the chip has to be reset now, after which the loader takes
    /// another firmware.
    #[inline]
    #[must_use = "the chip has to be reset"]
    pub fn is_restarting(&self, now: Millis) -> bool { self.resident.is_restarting(now) }

    /// Tell that the touch panel does not answer.
    #[inline]
    pub const fn miss_panel(&mut self) { self.panel = Panel::Broken; }

    /// Create the client of a firmware with this `version`.
    #[inline]
    #[must_use = "the client is only made"]
    pub const fn new(version: [u8; 3]) -> Self {
        Self {
            acknowledged: None,
            answer:       None,
            failure:      None,
            greeted:      None,
            hello:        1,
            needed:       None,
            panel:        Panel::Sought,
            peer:         Peer::Unknown,
            recipe:       None,
            resident:     Resident::new(version),
            settled:      Millis::START,
            state:        None,
            store:        Store::new(),
            tag:          1,
            waiting:      [None; ROOM],
        }
    }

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

    /// Take the `message` of a valid block. Returns whether the pages can have
    /// changed.
    #[inline]
    pub fn receive(&mut self, now: Millis, message: &Message) -> bool {
        // A power board that was silent can have another firmware.
        if self.peer != Peer::Unknown && !self.resident.is_linked(now) {
            self.greet();
        }
        self.answer = self.resident.receive(now, message);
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

    /// Get how the last request has failed, once.
    pub(crate) const fn take_failure(&mut self) -> Option<Failure> { self.failure.take() }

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
}

/// Create a message, which always has room for its content.
fn message(kind: u8, tag: u8, content: &[u8]) -> Message { Message::new(kind, tag, content).unwrap_or(Message::NONE) }

/// Get the message of a `request`.
fn send(request: &Request, tag: u8) -> Message {
    let (kind, content) = request.message();
    message(kind, tag, content.as_slice())
}

#[cfg(test)] mod tests;
