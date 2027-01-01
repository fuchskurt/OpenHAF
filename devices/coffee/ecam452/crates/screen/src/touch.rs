//! Messages of the touch controller, a maXTouch.

use crate::action::Key;

/// Bytes of the head of the controller, which ends with the number of objects.
pub const HEAD: usize = 7;
/// Bytes of an entry for an object.
pub const ENTRY: usize = 6;
/// Most objects of a controller.
pub const OBJECTS: u8 = 80;
/// Bytes of a message that tell about a finger or a key.
pub const MESSAGE: usize = 6;

/// Object with the messages.
const MESSAGES: u8 = 5;
/// Object with the keys.
const KEYS: u8 = 15;
/// Object with the fingers.
const FINGERS: u8 = 100;
/// Reports of the fingers before that of the first finger.
const BEFORE: u8 = 2;
/// Bit of a state while it is touched.
const IS_TOUCHED: u8 = 0x80;

/// Touch of the display or of a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// The first finger is at this place.
    Finger([u16; 2]),
    /// It has left the display.
    Gone,
    /// This key is touched, or none.
    Key(Option<Key>),
    /// Nothing more was heard of the finger.
    Lost,
}

/// Places of the objects, which the controller tells in its table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Objects {
    /// Report of the first finger.
    finger:   Option<u8>,
    /// Report of the keys.
    keys:     Option<u8>,
    /// Address of the messages.
    messages: Option<u16>,
    /// Report of the next object.
    next:     u8,
}

impl Objects {
    /// Take the next entry of the table.
    #[inline]
    pub const fn add(&mut self, entry: [u8; ENTRY]) {
        let [kind, low, high, _size, instances, reports] = entry;
        match kind {
            FINGERS => self.finger = Some(self.next.wrapping_add(BEFORE)),
            KEYS => self.keys = Some(self.next),
            MESSAGES => self.messages = Some(u16::from_le_bytes([low, high])),
            _ => {},
        }
        self.next = self.next.wrapping_add(reports.wrapping_mul(instances.wrapping_add(1)));
    }

    /// Get the address of the messages.
    #[inline]
    #[must_use = "the address is only read"]
    pub const fn messages(&self) -> Option<u16> { self.messages }

    /// Create without an entry.
    #[inline]
    #[must_use = "the places are only made"]
    pub const fn new() -> Self { Self { finger: None, keys: None, messages: None, next: 1 } }

    /// Read a message, `None` for one of another object.
    #[inline]
    #[must_use = "the touch is only read"]
    pub fn read(&self, message: [u8; MESSAGE]) -> Option<Event> {
        let [report, state, x0, x1, y0, y1] = message;
        let is_touched = state & IS_TOUCHED != 0;
        if Some(report) == self.finger {
            let place = [u16::from_le_bytes([x0, x1]), u16::from_le_bytes([y0, y1])];
            return Some(if is_touched { Event::Finger(place) } else { Event::Gone });
        }
        (Some(report) == self.keys).then(|| Event::Key(if is_touched { key(x0) } else { None }))
    }
}

impl Default for Objects {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Get the first key in the bits of a message.
const fn key(bits: u8) -> Option<Key> {
    match bits {
        _ if bits & 0x04 != 0 => Some(Key::ToGo),
        _ if bits & 0x01 != 0 => Some(Key::Cold),
        _ if bits & 0x02 != 0 => Some(Key::Hot),
        _ if bits & 0x80 != 0 => Some(Key::Favourites),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, Objects};
    use crate::action::Key;

    /// Get the places of a small table.
    fn objects() -> Objects {
        let mut objects = Objects::new();
        for entry in [[5, 0x34, 0x12, 9, 0, 0], [6, 0, 2, 5, 0, 1], [15, 0, 3, 9, 1, 1], [100, 0, 4, 20, 0, 12]] {
            objects.add(entry);
        }
        objects
    }

    #[test]
    fn it_finds_the_objects() {
        assert_eq!(objects().messages(), Some(0x1234), "the messages");
        assert_eq!(Objects::new().messages(), None, "no table");
    }

    #[test]
    fn it_reads_fingers_and_keys() {
        for (message, event) in [
            ([6, 0xC4, 0x2C, 1, 0x40, 0], Some(Event::Finger([300, 64]))),
            ([6, 0x45, 0x2C, 1, 0x40, 0], Some(Event::Gone)),
            ([7, 0xC4, 0x2C, 1, 0x40, 0], None),
            ([2, 0x80, 0x04, 0, 0, 0], Some(Event::Key(Some(Key::ToGo)))),
            ([2, 0x80, 0x01, 0, 0, 0], Some(Event::Key(Some(Key::Cold)))),
            ([2, 0x80, 0x02, 0, 0, 0], Some(Event::Key(Some(Key::Hot)))),
            ([2, 0x80, 0x80, 0, 0, 0], Some(Event::Key(Some(Key::Favourites)))),
            ([2, 0x80, 0x10, 0, 0, 0], Some(Event::Key(None))),
            ([2, 0, 0x02, 0, 0, 0], Some(Event::Key(None))),
            ([0xFF; 6], None),
        ] {
            assert_eq!(objects().read(message), event, "{message:X?}");
        }
    }
}
