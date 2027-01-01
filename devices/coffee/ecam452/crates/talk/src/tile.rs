//! Tiles with states of Home Assistant, which the standby shows.

use crate::text::Text;

/// Number of tiles. A radio module with fewer places leaves the last ones
/// empty.
pub const COUNT: u8 = 18;

/// Bit of a tile that is on.
const ON: u8 = 1;
/// Bit of a tile whose state is not the newest one.
const OLD: u8 = 2;

/// Place of a tile, row by row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place(u8);

impl Place {
    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u8 { self.0 }

    /// Create from a `number`, `None` if there is no such tile.
    #[inline]
    #[must_use = "the place is only made"]
    pub fn new(number: u8) -> Option<Self> { (number < COUNT).then_some(Self(number)) }
}

/// What a touch of a tile does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch {
    /// It switches after a question.
    Ask,
    /// Nothing.
    Show,
    /// It switches.
    Switch,
}

/// Symbol of a tile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Symbol {
    /// Lamp.
    Light       = 0,
    /// Socket.
    Socket      = 1,
    /// Window.
    Window      = 2,
    /// Door.
    Door        = 3,
    /// Temperature.
    Temperature = 4,
    /// Humidity.
    Humidity    = 5,
    /// Washing machine.
    Washer      = 6,
    /// Scene or script.
    Scene       = 7,
    /// Blind.
    Cover       = 8,
    /// Fan.
    Fan         = 9,
    /// Energy.
    Energy      = 10,
    /// Person.
    Person      = 11,
    /// Motion.
    Motion      = 12,
    /// All others.
    Other       = 13,
    /// Sun.
    Sun         = 14,
    /// Sun and clouds.
    Partly      = 15,
    /// Clouds.
    Cloud       = 16,
    /// Rain.
    Rain        = 17,
    /// Snow or hail.
    Snow        = 18,
    /// Fog or wind.
    Fog         = 19,
    /// Thunderstorm.
    Storm       = 20,
}

impl Symbol {
    /// All of them in the order of their numbers.
    const ALL: [Self; 21] = [
        Self::Light,
        Self::Socket,
        Self::Window,
        Self::Door,
        Self::Temperature,
        Self::Humidity,
        Self::Washer,
        Self::Scene,
        Self::Cover,
        Self::Fan,
        Self::Energy,
        Self::Person,
        Self::Motion,
        Self::Other,
        Self::Sun,
        Self::Partly,
        Self::Cloud,
        Self::Rain,
        Self::Snow,
        Self::Fog,
        Self::Storm,
    ];

    /// Get the name of its picture.
    #[inline]
    #[must_use = "the name is only read"]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cloud => "weather-cloud",
            Self::Cover => "cover",
            Self::Door => "door",
            Self::Energy => "energy",
            Self::Fan => "fan",
            Self::Fog => "weather-fog",
            Self::Humidity => "humidity",
            Self::Light => "light",
            Self::Motion => "motion",
            Self::Other => "other",
            Self::Partly => "weather-partly",
            Self::Person => "person",
            Self::Rain => "weather-rain",
            Self::Scene => "scene",
            Self::Snow => "weather-snow",
            Self::Socket => "socket",
            Self::Storm => "weather-storm",
            Self::Sun => "brightness",
            Self::Temperature => "temperature",
            Self::Washer => "washer",
            Self::Window => "window",
        }
    }
}

/// Tile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tile {
    /// Whether the state may have changed since.
    pub is_old: bool,
    /// Whether it is on.
    pub is_on:  bool,
    /// Name.
    pub name:   Text<24>,
    /// Symbol.
    pub symbol: Symbol,
    /// What a touch does.
    pub touch:  Touch,
    /// Unit, empty for none.
    pub unit:   Text<8>,
    /// State in words or as a number.
    pub value:  Text<16>,
}

impl Tile {
    /// Read a tile, `None` if it is invalid.
    pub(crate) fn read(content: &[u8]) -> Option<Self> {
        let (&[way, flags, number], texts) = content.split_first_chunk()?;
        let (name, after_name) = Text::read(texts)?;
        let (value, after_value) = Text::read(after_name)?;
        let (unit, rest) = Text::read(after_value)?;
        if !rest.is_empty() || flags & !(ON | OLD) != 0 {
            return None;
        }
        let touch = match way {
            0 => Touch::Show,
            1 => Touch::Switch,
            2 => Touch::Ask,
            _ => return None,
        };
        // A module that is newer can know more symbols.
        let symbol = Symbol::ALL.get(usize::from(number)).copied().unwrap_or(Symbol::Other);
        Some(Self { is_old: flags & OLD != 0, is_on: flags & ON != 0, name, symbol, touch, unit, value })
    }
}

#[cfg(test)]
mod tests {
    use super::{Place, Symbol, Tile, Touch};
    use ecam_pictures::part::{Family, Part};

    #[test]
    fn a_tile_has_three_texts() {
        let content = [1, 1, 0, 5, 0x4B, 0xC3, 0xBC, 0x63, 0x68, 2, 0x31, 0x32, 1, 0x57];
        let tile = Tile::read(&content);
        let texts = tile.as_ref().map(|own| (own.name.as_str(), own.value.as_str(), own.unit.as_str()));
        assert_eq!(texts, Some(("K\u{fc}ch", "12", "W")), "name, value and unit");
        let state = tile.map(|own| (own.touch, own.is_on, own.is_old, own.symbol));
        assert_eq!(state, Some((Touch::Switch, true, false, Symbol::Light)), "the rest");
        for length in 0..content.len() {
            assert_eq!(Tile::read(content.get(..length).unwrap_or_default()), None, "{length} bytes");
        }
        for wrong in [&[3, 0, 0, 0, 0, 0][..], &[0, 4, 0, 0, 0, 0], &[0, 0, 0, 0, 0, 0, 0]] {
            assert_eq!(Tile::read(wrong), None, "{wrong:X?}");
        }
        let newer = Tile::read(&[0, 2, 99, 0, 0, 0]);
        assert_eq!(newer.map(|own| (own.symbol, own.is_old)), Some((Symbol::Other, true)), "an unknown symbol");
        assert_eq!(Place::new(17).map(Place::get), Some(17), "the last place");
        assert_eq!(Place::new(18), None, "three pages with six places");
    }

    #[test]
    #[expect(clippy::as_conversions, reason = "the discriminant is the number of the symbol")]
    fn each_symbol_has_its_picture() {
        for (number, symbol) in (0_u16..).zip(Symbol::ALL) {
            assert_eq!(u16::from(symbol as u8), number, "{symbol:?} has its number");
            let part = Part::named(Family::Sign, symbol.name());
            assert!(part.is_some(), "{symbol:?} has a picture");
        }
    }
}
