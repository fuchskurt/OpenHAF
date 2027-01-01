//! Requests of the radio module.

use crate::{
    news::News,
    tile::{Place, Tile},
};
use ecam_pictures::sector::Sector;

/// First byte of all messages. It tells them from those of an update, which
/// begin with `F5`.
pub const MARK: u8 = 0xF6;

/// Most sectors whose check values fit into an answer.
pub const SUMS: u8 = 42;

/// Date and time of the user.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Clock {
    /// Day of the month, from 1 on.
    pub day:     u8,
    /// Minutes since midnight.
    pub minutes: u16,
    /// Month, from 1 on.
    pub month:   u8,
    /// Day of the week, 0 for Monday.
    pub weekday: u8,
}

impl Clock {
    /// Read the bytes, `None` for no time and for a wrong one.
    fn from_bytes([low, high, weekday, day, month]: [u8; 5]) -> Option<Self> {
        let minutes = u16::from_le_bytes([low, high]);
        let is_valid = minutes < 1_440 && weekday < 7 && (1..=31).contains(&day) && (1..=12).contains(&month);
        is_valid.then_some(Self { day, minutes, month, weekday })
    }
}

/// Look of the radio module, which asks for presses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Look {
    /// Date and time, `None` if Home Assistant has not told them.
    pub clock:     Option<Clock>,
    /// Whether Home Assistant is connected.
    pub is_linked: bool,
    /// Number of the last press that the radio module has done, 0 for none.
    pub taken:     u8,
}

/// Request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request<'content> {
    /// Ask what the display shows, and for a press.
    Look(Look),
    /// Tell versions and updates.
    News(News),
    /// Restart once the machine is in standby, to use the new pictures.
    Renew,
    /// Write a sector whose packed bytes have come.
    Store {
        /// Number of packed bytes.
        length: u16,
        /// Sector.
        sector: Sector,
        /// CRC-32/MPEG-2 of its content.
        sum:    u32,
    },
    /// Get the check values of this many sectors.
    Sums(Sector, u8),
    /// Tell what a tile shows, `None` for an empty place.
    Tile(Place, Option<Tile>),
    /// Keep a part of the packed bytes of a sector.
    Write {
        /// Bytes.
        data:   &'content [u8],
        /// Distance from the first one.
        offset: u16,
        /// Sector.
        sector: Sector,
    },
}

impl<'content> Request<'content> {
    /// Read the `content` of a 07: the command, and the request if it is valid.
    /// `None` for a content that is not for the firmware.
    #[inline]
    #[must_use = "the request is only read"]
    pub fn read(content: &'content [u8]) -> Option<(u8, Option<Self>)> {
        let (&[MARK, command], rest) = content.split_first_chunk()? else { return None };
        let request = match command {
            1 => look(rest),
            2 => tile(rest),
            3 => News::read(rest).map(Self::News),
            4 => sums(rest),
            5 => write(rest),
            6 => store(rest),
            7 => rest.is_empty().then_some(Self::Renew),
            _ => None,
        };
        Some((command, request))
    }
}

/// Read a Look.
fn look(content: &[u8]) -> Option<Request<'_>> {
    let &[taken, linked @ 0..=1, m0, m1, weekday, day, month] = content else { return None };
    let clock = Clock::from_bytes([m0, m1, weekday, day, month]);
    Some(Request::Look(Look { clock, is_linked: linked == 1, taken }))
}

/// Read a sector.
fn sector(low: u8, high: u8) -> Option<Sector> { Sector::new(u16::from_le_bytes([low, high])) }

/// Read a Store.
fn store(content: &[u8]) -> Option<Request<'_>> {
    let &[low, high, l0, l1, s0, s1, s2, s3] = content else { return None };
    Some(Request::Store {
        length: u16::from_le_bytes([l0, l1]),
        sector: sector(low, high)?,
        sum:    u32::from_le_bytes([s0, s1, s2, s3]),
    })
}

/// Read a Sums. All sectors are in the flash.
fn sums(content: &[u8]) -> Option<Request<'_>> {
    let &[low, high, count @ 1..=SUMS] = content else { return None };
    let first = sector(low, high)?;
    let _last = Sector::new(first.get().checked_add(count.into())?.checked_sub(1)?)?;
    Some(Request::Sums(first, count))
}

/// Read a Tile.
fn tile(content: &[u8]) -> Option<Request<'_>> {
    let (&place, rest) = content.split_first()?;
    let own = if rest.is_empty() { None } else { Some(Tile::read(rest)?) };
    Some(Request::Tile(Place::new(place)?, own))
}

/// Read a Write.
fn write(content: &[u8]) -> Option<Request<'_>> {
    let (&[low, high, o0, o1], data) = content.split_first_chunk()?;
    let own = sector(low, high).filter(|_| !data.is_empty())?;
    Some(Request::Write { data, offset: u16::from_le_bytes([o0, o1]), sector: own })
}

#[cfg(test)]
mod tests {
    use super::{Clock, Look, Request};
    use crate::tile::Place;
    use ecam_display::update;
    use ecam_pictures::sector::Sector;

    #[test]
    fn each_request_has_its_bytes() {
        let last = Sector::new(0x0FFF).unwrap_or(Sector::FIRST);
        let clock = Some(Clock { day: 31, minutes: 462, month: 12, weekday: 4 });
        let place = Place::new(5);
        for (content, command, request) in [
            (
                &[0xF6, 1, 9, 1, 0xCE, 1, 4, 31, 12][..],
                1,
                Some(Request::Look(Look { clock, is_linked: true, taken: 9 })),
            ),
            (
                &[0xF6, 1, 0, 0, 0xFF, 0xFF, 0, 0, 0],
                1,
                Some(Request::Look(Look { clock: None, is_linked: false, taken: 0 })),
            ),
            (&[0xF6, 2, 5], 2, place.map(|own| Request::Tile(own, None))),
            (&[0xF6, 4, 0xFF, 0x0F, 1], 4, Some(Request::Sums(last, 1))),
            (&[0xF6, 5, 0xFF, 0x0F, 2, 1, 7, 8], 5, Some(Request::Write { data: &[7, 8], offset: 258, sector: last })),
            (
                &[0xF6, 6, 0xFF, 0x0F, 2, 1, 4, 3, 2, 1],
                6,
                Some(Request::Store { length: 258, sector: last, sum: 0x0102_0304 }),
            ),
            (&[0xF6, 7], 7, Some(Request::Renew)),
            (&[0xF6, 1], 1, None),
            (&[0xF6, 2, 17], 2, Place::new(17).map(|own| Request::Tile(own, None))),
            (&[0xF6, 2, 18], 2, None),
            (&[0xF6, 3], 3, None),
            (&[0xF6, 4, 0, 0, 0], 4, None),
            (&[0xF6, 4, 0, 0, 43], 4, None),
            (&[0xF6, 4, 0xFF, 0x0F, 2], 4, None),
            (&[0xF6, 5, 0, 0x10, 0, 0, 1], 5, None),
            (&[0xF6, 5, 0, 0, 0, 0], 5, None),
            (&[0xF6, 7, 0], 7, None),
            (&[0xF6, 8], 8, None),
        ] {
            assert_eq!(Request::read(content), Some((command, request)), "{content:X?}");
        }
    }

    #[test]
    fn the_loader_and_the_firmware_tell_their_messages_apart() {
        for command in 0..=u8::MAX {
            assert!(update::Request::read(&[0xF6, command, 0xB0, 7]).is_none(), "{command}: not for the loader");
            assert!(Request::read(&[0xF5, command, 0xB0, 7]).is_none(), "{command}: not for the surface");
        }
        assert_eq!((Request::read(&[]), Request::read(&[0xF6])), (None, None), "no command");
    }
}
