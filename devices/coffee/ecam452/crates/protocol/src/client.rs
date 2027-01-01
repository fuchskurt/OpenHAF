//! What the power board owes a client: the answer to its last request, and
//! changed values until it has acknowledged them.

use crate::packet::{Bytes, Packet};
use ecam_messages::{
    request::{ANSWER, HELLO, VALUES},
    values::Values,
};
use ecam_model::time::Millis;
use ecam_settings::{groups::Groups, parameters::Parameters};

/// Time in milliseconds after which a message with values is repeated.
const PATIENCE: u32 = 200;
/// Longest answer, except that of the display board to the radio module: an
/// outcome with a recipe, or versions.
const LONGEST: usize = 5;

/// Content of an answer.
pub type Answer = Bytes<LONGEST>;

/// Whether a message without a value shall ask the client for a sign of life.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    /// It has sent something not long ago.
    Known,
    /// It has to send something.
    Wanted,
}

/// Last request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Asked {
    /// Content of its answer.
    answer:     Answer,
    /// Whether the client waits for the answer.
    is_waiting: bool,
    /// Kind.
    kind:       u8,
    /// Tag. The request is not done again while it stays.
    tag:        u8,
}

impl Asked {
    /// Get the answer.
    fn packet(&self) -> Packet {
        let mut packet = Packet::new(self.kind | ANSWER, self.tag);
        packet.add(self.answer.as_slice());
        packet
    }
}

/// Message with values that the client has not acknowledged.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Flight {
    /// Time of the next repetition.
    due:    Millis,
    /// Groups in the message.
    groups: Groups,
}

/// Display board or radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Client {
    /// Last request.
    asked:   Option<Asked>,
    /// Message that waits for its acknowledgement.
    flight:  Option<Flight>,
    /// Whether it has acknowledged values since its Hello, which only a client
    /// with the same messages does.
    follows: bool,
    /// Groups that it has to get, `None` before its Hello.
    owed:    Option<Groups>,
    /// Tag of the last message with values.
    tag:     u8,
}

impl Client {
    /// Handle the acknowledgement of the message with this `tag`.
    pub fn acknowledge(&mut self, tag: u8) {
        if self.flight.take_if(|_| self.tag == tag).is_some() {
            self.follows = true;
        }
    }

    /// Get the answer that the client waits for.
    pub fn answer(&self) -> Option<Packet> { self.asked.filter(|asked| asked.is_waiting).map(|asked| asked.packet()) }

    /// Whether the client knows these messages.
    pub const fn follows(&self) -> bool { self.follows }

    /// Forget the Hello of a client that is silent.
    pub const fn forget(&mut self) {
        self.flight = None;
        self.follows = false;
        self.owed = None;
    }

    /// Take a Hello, after which every tag is a new one and all values follow.
    pub const fn greet(&mut self) {
        self.asked = None;
        self.flight = None;
        self.follows = false;
        self.owed = Some(Groups::ALL);
    }

    /// Whether the client has said Hello.
    pub const fn is_greeted(&self) -> bool { self.owed.is_some() }

    /// Get the answer again if the request with this `kind` and `tag` was the
    /// last one. A Hello is done each time.
    pub fn repeat(&mut self, kind: u8, tag: u8) -> Option<Packet> {
        let asked = self.asked.as_mut().filter(|asked| (asked.kind, asked.tag) == (kind, tag) && kind != HELLO)?;
        asked.is_waiting = true;
        Some(asked.packet())
    }

    /// Keep the `answer` to a request, and get it.
    pub fn reply(&mut self, kind: u8, tag: u8, answer: Answer) -> Packet {
        self.asked.insert(Asked { answer, is_waiting: true, kind, tag }).packet()
    }

    /// Keep the last answer back, which the client has.
    pub const fn settle(&mut self) {
        if let Some(asked) = self.asked.as_mut() {
            asked.is_waiting = false;
        }
    }

    /// Add groups with `news`.
    pub fn tell(&mut self, news: Groups) { self.owed = self.owed.map(|owed| owed.with(news)); }

    /// Get the message with values that is due: the next one, or the last one
    /// with its present values. One at a time waits for its acknowledgement.
    pub fn values(&mut self, now: Millis, sign: Sign, parameters: &Parameters) -> Option<Packet> {
        let owed = self.owed?;
        let wanted = match self.flight {
            Some(flight) if now < flight.due => return None,
            Some(flight) => flight.groups,
            None if owed.is_empty() && sign == Sign::Known => return None,
            None => {
                self.tag = if self.tag == u8::MAX { 1 } else { self.tag.saturating_add(1) };
                owed
            },
        };
        let mut values = Values::new();
        let mut groups = Groups::NONE;
        for group in wanted.all() {
            if parameters.group(group).is_some_and(|(first, content)| values.add(first, content)) {
                groups.insert(group);
            }
        }
        if self.flight.is_none() {
            self.owed = Some(owed.without(groups));
        }
        self.flight = Some(Flight { due: now.after(PATIENCE), groups });
        let mut packet = Packet::new(VALUES, self.tag);
        packet.add(values.as_slice());
        Some(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::{Answer, Client, HELLO, PATIENCE, Sign};
    use alloc::{collections::BTreeMap, vec::Vec};
    use ecam_messages::{
        setting::{CHOICES, HARDNESS},
        values::read,
    };
    use ecam_model::time::Millis;
    use ecam_settings::{id::Id, parameters::Parameters};

    /// Get all values at `now` from a client that acknowledges each message,
    /// and the number of the messages.
    fn drain(client: &mut Client, now: Millis, parameters: &Parameters) -> (BTreeMap<u16, u32>, usize) {
        let (mut values, mut count) = (BTreeMap::new(), 0_usize);
        while let Some(packet) = client.values(now, Sign::Known, parameters) {
            values.extend(read(packet.content()));
            client.acknowledge(packet.tag());
            count = count.strict_add(1);
        }
        (values, count)
    }

    #[test]
    fn a_hello_gets_all_values_once() {
        let (mut client, parameters) = (Client::default(), Parameters::default());
        assert_eq!(client.values(Millis::START, Sign::Wanted, &parameters), None, "nothing before it");
        client.greet();
        let first = client.values(Millis::START, Sign::Known, &parameters).map(|packet| packet.content().to_vec());
        let number = first.and_then(|bytes| read(&bytes).next());
        assert_eq!(number, Some((CHOICES, 0)), "the choices of the user first");
        client.greet();
        let (values, count) = drain(&mut client, Millis::START, &parameters);
        assert_eq!((values.len(), values.get(&HARDNESS)), (413, Some(&3)), "every value");
        assert!((11..=12).contains(&count), "{count} messages");
        assert_eq!(drain(&mut client, Millis::new(10_000), &parameters).1, 0, "once");
    }

    #[test]
    fn a_message_is_repeated_with_the_present_values() {
        let (mut client, mut parameters) = (Client::default(), Parameters::default());
        client.greet();
        drain(&mut client, Millis::START, &parameters);
        let mut change = |one: &mut Client, value| {
            assert_eq!(parameters.set(Id::HARDNESS, value), Ok(()), "a change");
            one.tell(parameters.take_news());
            parameters.clone()
        };
        let now = Millis::new(5_000);
        let known = change(&mut client, 1);
        let hardness = |one: &mut Client, at: Millis, values: &Parameters| {
            let packet = one.values(at, Sign::Known, values)?;
            let found = read(packet.content()).find(|&(number, _)| number == HARDNESS);
            Some((packet.tag(), found.map(|(_, value)| value)))
        };
        let first = hardness(&mut client, now, &known);
        assert!(matches!(first, Some((_, Some(1)))), "the change: {first:?}");
        assert_eq!(hardness(&mut client, now.after(PATIENCE.strict_sub(1)), &known), None, "one at a time");
        let latest = change(&mut client, 2);
        let again = hardness(&mut client, now.after(PATIENCE), &latest);
        assert_eq!(again, first.map(|(tag, _)| (tag, Some(2))), "the same message with the present value");
        let tag = first.map_or(0, |(tag, _)| tag);
        client.acknowledge(tag.wrapping_add(1));
        assert!(hardness(&mut client, now.after(600), &latest).is_some(), "another tag acknowledges nothing");
        client.acknowledge(tag);
        let next = hardness(&mut client, now.after(600), &latest);
        assert_eq!(next, Some((tag.strict_add(1), Some(2))), "the change after the first message comes for sure");
    }

    #[test]
    fn tags_leave_zero_out() {
        let (mut client, parameters) = (Client::default(), Parameters::default());
        client.greet();
        let mut tags = Vec::new();
        for now in 0..300 {
            let packet = client.values(Millis::new(now), Sign::Wanted, &parameters);
            tags.extend(packet.map(|sent| sent.tag()));
            client.acknowledge(tags.last().copied().unwrap_or_default());
        }
        assert_eq!((tags.len(), tags.first(), tags.get(254), tags.get(255)), (300, Some(&1), Some(&255), Some(&1)));
    }

    #[test]
    fn a_silent_client_gets_nothing() {
        let (mut client, parameters) = (Client::default(), Parameters::default());
        client.greet();
        assert!(client.values(Millis::START, Sign::Known, &parameters).is_some(), "a message");
        client.forget();
        assert_eq!(client.values(Millis::new(1_000), Sign::Known, &parameters), None, "forgotten");
        assert!(!client.is_greeted(), "it has to say Hello again");
    }

    #[test]
    fn an_answer_waits_until_the_client_has_it() {
        let mut client = Client::default();
        let mut content = Answer::new();
        assert_eq!(content.append(&[0]), Some(()), "an outcome");
        let answer = client.reply(3, 7, content);
        assert_eq!((answer.kind(), answer.tag(), answer.content()), (0x83, 7, &[0][..]), "the answer");
        assert_eq!(client.answer(), Some(answer), "it waits");
        client.settle();
        assert_eq!(client.answer(), None, "the client has it");
        assert_eq!(client.repeat(3, 7), Some(answer), "the same request");
        assert_eq!((client.repeat(3, 8), client.repeat(4, 7)), (None, None), "other ones");
        client.greet();
        assert_eq!(client.repeat(3, 7), None, "every tag is new after a Hello");
        let _greeting = client.reply(HELLO, 9, Answer::new());
        assert_eq!(client.repeat(HELLO, 9), None, "each Hello is done");
    }
}
