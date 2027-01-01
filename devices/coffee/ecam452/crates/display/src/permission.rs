//! Permission for remote control, which somebody at the machine gives with a
//! key of the display.

use crate::exchange::Message;
use ecam_model::time::Millis;

/// Time in ms for which the key has to be held.
const HOLD: u32 = 5_000;

/// Kind of the first request, after which the tags begin anew.
const HELLO: u8 = 1;

/// Kind of the request that writes a parameter.
const WRITE: u8 = 5;

/// Bit of the kind of an answer.
const ANSWER: u8 = 0x80;

/// External number 45 with the value 3: the radio module is on, and may control
/// the machine.
const GRANT: [u8; 6] = [45, 0, 3, 0, 0, 0];

/// Whether the key is touched.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    /// It is not.
    Free,
    /// It is.
    Held,
}

/// State of the permission. A key that is released ends it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Permission {
    /// The power board has taken it.
    Given,
    /// The power board has to answer to the first request.
    Greeting,
    /// Nobody asks for it.
    #[default]
    Idle,
    /// The power board has refused it.
    Refused,
    /// The key has to be held until then.
    Waiting(Millis),
    /// The power board has to take it.
    Writing,
}

impl Permission {
    /// Follow the key.
    #[inline]
    pub fn follow(&mut self, now: Millis, press: Press) {
        *self = match (*self, press) {
            (_, Press::Free) => Self::Idle,
            (Self::Idle, Press::Held) => Self::Waiting(now.after(HOLD)),
            (Self::Waiting(until), Press::Held) if now >= until => Self::Greeting,
            (own, Press::Held) => own,
        };
    }

    /// Take the message of a valid block.
    #[inline]
    pub fn receive(&mut self, message: &Message) {
        let Some(request) = self.request() else { return };
        if message.kind() != request.kind() | ANSWER || message.tag() != request.tag() {
            return;
        }
        *self = match (*self, message.content()) {
            (Self::Greeting, _) => Self::Writing,
            (_, &[.., 0]) => Self::Given,
            _ => Self::Refused,
        };
    }

    /// Get the request for the next exchange.
    #[inline]
    #[must_use = "the request has to be sent"]
    pub fn request(&self) -> Option<Message> {
        match *self {
            Self::Given | Self::Idle | Self::Refused | Self::Waiting(_) => None,
            Self::Greeting => Message::new(HELLO, 1, &[]),
            Self::Writing => Message::new(WRITE, 2, &GRANT),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GRANT, Permission, Press};
    use crate::exchange::Message;
    use ecam_model::time::Millis;

    /// Get a permission whose key was held for 5 s.
    fn held() -> Permission {
        let mut permission = Permission::default();
        for now in [100, 5_099] {
            permission.follow(Millis::new(now), Press::Held);
            assert_eq!(permission.request(), None, "not long enough after {now} ms");
        }
        permission.follow(Millis::new(5_100), Press::Held);
        permission
    }

    /// Take an answer.
    fn answer(permission: &mut Permission, kind: u8, tag: u8, content: &[u8]) {
        let message = Message::new(kind, tag, content).unwrap_or(Message::NONE);
        permission.receive(&message);
    }

    #[test]
    fn a_key_that_is_held_gives_it() {
        for (outcome, expected) in [(0, Permission::Given), (1, Permission::Refused)] {
            let mut permission = held();
            assert_eq!(permission.request(), Message::new(1, 1, &[]), "the tags begin anew");
            answer(&mut permission, 0x40, 0, &[0]);
            assert_eq!(permission, Permission::Greeting, "another message");
            answer(&mut permission, 0x81, 1, &[2, 0, 2, 0, 0]);
            assert_eq!(permission.request(), Message::new(5, 2, &GRANT), "then it is written");
            answer(&mut permission, 0x85, 1, &[45, 0, 0]);
            assert_eq!(permission, Permission::Writing, "an answer with another tag");
            answer(&mut permission, 0x85, 2, &[45, 0, outcome]);
            assert_eq!((permission, permission.request()), (expected, None), "outcome {outcome}");
            permission.follow(Millis::new(60_000), Press::Held);
            assert_eq!(permission, expected, "once for a touch");
        }
    }

    #[test]
    fn a_key_that_is_released_ends_it() {
        let mut waiting = Permission::default();
        waiting.follow(Millis::START, Press::Held);
        let mut greeted = held();
        answer(&mut greeted, 0x81, 1, &[]);
        for mut permission in [waiting, held(), greeted, Permission::Given, Permission::Refused] {
            permission.follow(Millis::new(60_000), Press::Free);
            assert_eq!(permission, Permission::Idle, "released");
            permission.follow(Millis::new(60_001), Press::Held);
            assert_eq!(permission, Permission::Waiting(Millis::new(65_001)), "5 s again");
        }
    }
}
