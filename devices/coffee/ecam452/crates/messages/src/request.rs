//! Requests of the display board and the radio module, and their answers.

use crate::{
    drink::Drink,
    recipe::{Key, Order},
    setting::{LONGEST, Setting},
    state::Function,
};

/// Version of these messages.
pub const VERSION: u8 = 1;
/// Bit of the kind of an answer.
pub const ANSWER: u8 = 0x80;
/// Kind of a Hello.
pub const HELLO: u8 = 0x01;
/// Kind of a request that only passes the power board.
pub const PASS: u8 = 0x07;
/// Kind of the message with the state.
pub const STATE: u8 = 0x40;
/// Kind of the message with changed values, which the client acknowledges.
pub const VALUES: u8 = 0x42;

/// Most bytes of a request: a number and the values of a setting.
const ROOM: usize = LONGEST.strict_mul(4).strict_add(2);

/// What the user tells a running program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Go on, or end the current part.
    Confirm,
    /// More of the same.
    More,
    /// End the program.
    Stop,
}

/// Drink to make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Brew {
    /// With this recipe.
    Own(Order),
    /// With the recipe that the power board has.
    Usual(Key),
}

impl Brew {
    /// Get the drink.
    #[inline]
    #[must_use = "the drink is only read"]
    pub const fn drink(&self) -> Drink {
        match *self {
            Self::Own(order) => order.key.drink,
            Self::Usual(key) => key.drink,
        }
    }

    /// Read a `content` of two or four bytes.
    fn read(content: &[u8]) -> Result<Self, Unread> {
        match *content {
            [first, size] => Key::from_bytes([first, size]).map(Self::Usual).ok_or(Unread::Invalid),
            [first, second, coffee, extra] => {
                Order::from_bytes([first, second, coffee, extra]).map(Self::Own).ok_or(Unread::Invalid)
            },
            _ => Err(Unread::Unknown),
        }
    }
}

/// What the radio module has counted.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stock {
    /// Enough beans are left.
    #[default]
    Enough,
    /// Few beans are left.
    Low,
}

/// Why a request could not be read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unread {
    /// A value is invalid. The answer is [`Outcome::Invalid`].
    Invalid,
    /// There is no request of this kind and length. It gets no answer.
    Unknown,
}

/// Outcome of a request, its code in the answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Outcome {
    /// It is done.
    Done      = 0,
    /// The client may not do it.
    Refused   = 1,
    /// Another request waits for the display board.
    Busy      = 2,
    /// The display board did not answer.
    Silent    = 3,
    /// A value is invalid.
    Invalid   = 4,
    /// There is no room for another recipe.
    Full      = 5,
    /// The machine is not ready for it.
    Unready   = 6,
    /// The drink or the program needs another accessory.
    Accessory = 7,
    /// The tank may not have enough water.
    Water     = 8,
    /// The grounds container has no room.
    Grounds   = 9,
    /// A fault was open. The request has acknowledged it, and the next one can
    /// start.
    Fault     = 10,
}

impl Outcome {
    /// All outcomes in the order of their codes.
    const ALL: [Self; 11] = [
        Self::Done,
        Self::Refused,
        Self::Busy,
        Self::Silent,
        Self::Invalid,
        Self::Full,
        Self::Unready,
        Self::Accessory,
        Self::Water,
        Self::Grounds,
        Self::Fault,
    ];

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    #[inline]
    #[must_use = "the code is only read"]
    pub const fn code(self) -> u8 { self as u8 }

    /// Get the outcome with a `code`, `None` if there is no such one.
    #[inline]
    #[must_use = "the outcome is only read"]
    pub fn from_code(code: u8) -> Option<Self> { Self::ALL.get(usize::from(code)).copied() }
}

/// Answer to a [`Request::Hello`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Greeting {
    /// Version of the firmware.
    pub firmware: [u8; 3],
    /// Cause of the last reset.
    pub reset:    u8,
    /// Version of the messages.
    pub version:  u8,
}

impl Greeting {
    /// Get the content.
    #[inline]
    #[must_use = "the bytes are only made"]
    pub const fn bytes(self) -> [u8; 5] {
        let [major, minor, patch] = self.firmware;
        [self.version, major, minor, patch, self.reset]
    }

    /// Read the `content` of any version, `None` if it is too short.
    #[inline]
    #[must_use = "the greeting is only read"]
    pub const fn from_bytes(content: &[u8]) -> Option<Self> {
        let [version, major, minor, patch, reset, ..] = *content else { return None };
        Some(Self { firmware: [major, minor, patch], reset, version })
    }
}

/// Content of a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Content {
    /// Memory, 0 behind the end.
    bytes:  [u8; ROOM],
    /// Number of used bytes.
    length: usize,
}

impl Content {
    /// Get the bytes.
    #[inline]
    #[must_use = "the bytes are only read"]
    pub fn as_slice(&self) -> &[u8] { self.bytes.get(..self.length).unwrap_or_default() }

    /// Create with `bytes`.
    fn new(bytes: impl Iterator<Item = u8>) -> Self {
        let mut content = Self { bytes: [0; ROOM], length: 0 };
        for (into, byte) in content.bytes.iter_mut().zip(bytes) {
            *into = byte;
            content.length = content.length.saturating_add(1);
        }
        content
    }
}

/// Request of a client.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    /// Tell the running program something.
    Act(Act),
    /// Tell how many beans are left.
    Beans(Stock),
    /// Make a drink.
    Brew(Brew),
    /// Forget what was sent, and send all values.
    Hello,
    /// Keep a recipe, or go back to that of the firmware.
    Keep(Brew),
    /// Get a recipe.
    Recipe(Key),
    /// Restart the chip, after which the loader takes another firmware.
    Restart,
    /// Start a program.
    Run(Function),
    /// Change a setting.
    Set(Setting),
}

impl Request {
    /// Get the kind and the content.
    #[inline]
    #[must_use = "the message is only made"]
    pub fn message(&self) -> (u8, Content) {
        let brewed = |brew: Brew| match brew {
            Brew::Own(order) => Content::new(order.bytes().into_iter()),
            Brew::Usual(key) => Content::new(key.bytes().into_iter()),
        };
        let one = |byte: u8| Content::new([byte].into_iter());
        match *self {
            Self::Act(Act::Confirm) => (0x04, one(1)),
            Self::Act(Act::More) => (0x04, one(2)),
            Self::Act(Act::Stop) => (0x04, one(3)),
            Self::Beans(Stock::Enough) => (0x06, one(0)),
            Self::Beans(Stock::Low) => (0x06, one(1)),
            Self::Brew(brew) => (0x08, brewed(brew)),
            Self::Hello => (HELLO, Content::new([].into_iter())),
            Self::Keep(brew) => (0x0A, brewed(brew)),
            Self::Recipe(key) => (0x09, Content::new(key.bytes().into_iter())),
            Self::Restart => (0x02, Content::new([0xB0, 0x07].into_iter())),
            Self::Run(function) => (0x03, one(function.code())),
            Self::Set(setting) => {
                let (first, values, length) = setting.values();
                let words = values.into_iter().take(length).flat_map(u32::to_le_bytes);
                (0x05, Content::new(first.to_le_bytes().into_iter().chain(words)))
            },
        }
    }

    /// Read a request from its `kind` and `content`.
    ///
    /// # Errors
    ///
    /// Returns an error if it is unknown or has an invalid value.
    #[inline]
    pub fn read(kind: u8, content: &[u8]) -> Result<Self, Unread> {
        match (kind, content) {
            (HELLO, &[]) => Ok(Self::Hello),
            // The content keeps any other packet from causing a restart.
            (0x02, &[0xB0, 0x07]) => Ok(Self::Restart),
            (0x03, &[code]) => {
                Function::from_code(code).filter(|own| own.is_program()).map(Self::Run).ok_or(Unread::Invalid)
            },
            (0x04, &[1]) => Ok(Self::Act(Act::Confirm)),
            (0x04, &[2]) => Ok(Self::Act(Act::More)),
            (0x04, &[3]) => Ok(Self::Act(Act::Stop)),
            (0x05, _) => set(content).map(Self::Set),
            (0x06, &[0]) => Ok(Self::Beans(Stock::Enough)),
            (0x06, &[1]) => Ok(Self::Beans(Stock::Low)),
            (0x04 | 0x06, &[_]) => Err(Unread::Invalid),
            (0x08, _) => Brew::read(content).map(Self::Brew),
            (0x09, &[first, size]) => Key::from_bytes([first, size]).map(Self::Recipe).ok_or(Unread::Invalid),
            (0x0A, _) => Brew::read(content).map(Self::Keep),
            _ => Err(Unread::Unknown),
        }
    }
}

/// Read a setting from the number of its first value and its values.
fn set(content: &[u8]) -> Result<Setting, Unread> {
    let (&first, rest) = content.split_first_chunk().ok_or(Unread::Unknown)?;
    let (words, tail) = rest.as_chunks::<4>();
    if !tail.is_empty() {
        return Err(Unread::Unknown);
    }
    let mut values = [0; LONGEST];
    let places = values.get_mut(..words.len()).filter(|places| !places.is_empty()).ok_or(Unread::Unknown)?;
    places.iter_mut().zip(words).for_each(|(into, &word)| *into = u32::from_le_bytes(word));
    Setting::from_values(u16::from_le_bytes(first), places).ok_or(Unread::Invalid)
}

#[cfg(test)]
mod tests {
    use super::{Act, Brew, Greeting, Outcome, Request, Stock, Unread, VERSION};
    use crate::{
        drink::Drink,
        recipe::{Key, Order, Profile, Size},
        setting::{Level, Setting, User},
        state::Function,
    };

    #[test]
    fn each_request_goes_both_ways() {
        let drink = Drink::known(17);
        let key = Key { drink, profile: Profile::known(1), size: Size::Large };
        let order = Order { key, recipe: drink.given(Size::Large) };
        for (request, kind, content) in [
            (Request::Act(Act::Confirm), 4, &[1][..]),
            (Request::Act(Act::More), 4, &[2]),
            (Request::Act(Act::Stop), 4, &[3]),
            (Request::Beans(Stock::Enough), 6, &[0]),
            (Request::Beans(Stock::Low), 6, &[1]),
            (Request::Brew(Brew::Own(order)), 8, &[0x51, 2, 0, 40]),
            (Request::Brew(Brew::Usual(key)), 8, &[0x51, 2]),
            (Request::Hello, 1, &[]),
            (Request::Keep(Brew::Own(order)), 10, &[0x51, 2, 0, 40]),
            (Request::Keep(Brew::Usual(key)), 10, &[0x51, 2]),
            (Request::Recipe(key), 9, &[0x51, 2]),
            (Request::Restart, 2, &[0xB0, 7]),
            (Request::Run(Function::Rinse), 3, &[0x6D]),
            (Request::Set(Setting::Hardness(Level::known(2))), 5, &[5, 0, 2, 0, 0, 0]),
            (Request::Set(Setting::User(Profile::default(), User::default())), 5, &[
                0x58, 0x23, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ]),
        ] {
            let (own, bytes) = request.message();
            assert_eq!((own, bytes.as_slice()), (kind, content), "{request:?}");
            assert_eq!(Request::read(kind, content), Ok(request), "both ways");
        }
    }

    #[test]
    fn a_request_is_invalid_or_unknown() {
        for (kind, content, expected) in [
            (0, &[][..], Unread::Unknown),
            (1, &[0], Unread::Unknown),
            (2, &[0xB0, 8], Unread::Unknown),
            (3, &[0x67], Unread::Invalid),
            (3, &[0x68], Unread::Invalid),
            (3, &[], Unread::Unknown),
            (4, &[4], Unread::Invalid),
            (5, &[5, 0], Unread::Unknown),
            (5, &[5, 0, 1, 0, 0], Unread::Unknown),
            (5, &[5, 0, 4, 0, 0, 0], Unread::Invalid),
            (5, &[0; 30], Unread::Unknown),
            (6, &[2], Unread::Invalid),
            (7, &[1], Unread::Unknown),
            (8, &[0, 0], Unread::Invalid),
            (8, &[1, 0, 0], Unread::Unknown),
            (9, &[1, 0x0D, 40, 0], Unread::Unknown),
            (10, &[1, 0x0D, 10, 0], Unread::Invalid),
            (0x42, &[], Unread::Unknown),
        ] {
            assert_eq!(Request::read(kind, content), Err(expected), "{kind}: {content:X?}");
        }
    }

    #[test]
    fn answers_go_both_ways() {
        for (code, outcome) in (0..).zip(Outcome::ALL) {
            assert_eq!((outcome.code(), Outcome::from_code(code)), (code, Some(outcome)), "{outcome:?}");
        }
        assert_eq!(Outcome::from_code(11), None, "no outcome");
        let greeting = Greeting { firmware: [1, 2, 3], reset: 0x10, version: VERSION };
        assert_eq!(Greeting::from_bytes(&greeting.bytes()), Some(greeting), "both ways");
        assert_eq!(Greeting::from_bytes(&[2, 0, 1, 0, 4, 9]).map(|own| own.version), Some(2), "another version");
        assert_eq!(Greeting::from_bytes(&[3, 0, 1, 0]), None, "too short");
    }
}
