//! Requests for the sectors of the pictures. They are answered at once, and the
//! task of the flash does the work.

use crate::{
    answer::{Outcome, plain, sums},
    request::{Request, SUMS},
};
use ecam_display::exchange::Message;
use ecam_model::checksum::Checksum;
use ecam_pictures::{
    inbox::Inbox,
    sector::{Content, Sector},
};

/// Packed sector that is to be written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Parcel {
    /// Number of packed bytes.
    pub length: u16,
    /// Sector.
    pub sector: Sector,
    /// CRC-32/MPEG-2 of its content.
    pub sum:    u32,
}

/// Work for the task of the flash.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    /// Write a sector.
    Store(Parcel),
    /// Get the check value of a sector.
    Sum(Sector),
}

/// Check values that were asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Sums {
    /// Number of them.
    count:  u8,
    /// First sector.
    first:  Sector,
    /// Number of the known ones.
    known:  u8,
    /// Values.
    values: [u32; 42],
}

const _: () = assert!(SUMS == 42, "the values of an answer have room");

/// State of a sector that was to be written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// It has ended.
    Ended(Parcel, Outcome),
    /// There was none.
    Idle,
    /// It is being written.
    Writing(Parcel),
}

/// Desk between the link and the flash.
#[derive(Debug)]
pub struct Desk {
    /// Packed bytes that have come.
    inbox:    Inbox,
    /// Whether the flash answers.
    is_there: bool,
    /// Last sector.
    stage:    Stage,
    /// Last check values.
    sums:     Option<Sums>,
}

impl Desk {
    /// Answer the `request` of a 07 with this `tag`. `None` for one that is not
    /// about the flash.
    #[inline]
    #[must_use = "the answer has to be sent"]
    pub fn answer(&mut self, tag: u8, request: &Request<'_>) -> Option<Message> {
        let (command, outcome) = match *request {
            Request::Look(_) | Request::News(_) | Request::Renew | Request::Tile(..) => return None,
            Request::Store { length, sector, sum } => (6, self.store(Parcel { length, sector, sum })),
            Request::Sums(first, count) => match self.values(first, count) {
                Ok(values) => return Some(sums(tag, values.into_iter().take(count.into()))),
                Err(outcome) => (4, outcome),
            },
            Request::Write { data: _, offset: _, sector: _ } if !self.is_there => (5, Outcome::Flash),
            Request::Write { data, offset, sector } if self.inbox.write(sector, offset.into(), data) => {
                (5, Outcome::Done)
            },
            Request::Write { data: _, offset: _, sector: _ } => (5, Outcome::Refused),
        };
        Some(plain(tag, command, outcome))
    }

    /// Tell how the sector of a [`Job::Store`] has ended.
    #[inline]
    pub const fn end(&mut self, outcome: Outcome) {
        if let Stage::Writing(parcel) = self.stage {
            self.stage = Stage::Ended(parcel, outcome);
        }
        // The content of the flash can be another one.
        self.sums = None;
    }

    /// Tell that the flash does not answer.
    #[inline]
    pub const fn lose(&mut self) { self.is_there = false; }

    /// Create without work.
    #[inline]
    #[must_use = "the desk is only made"]
    pub const fn new() -> Self { Self { inbox: Inbox::new(), is_there: true, stage: Stage::Idle, sums: None } }

    /// Get the next work, which is not taken off before its end.
    #[inline]
    #[must_use = "the work has to be done"]
    pub fn next(&self) -> Option<Job> {
        if let Stage::Writing(parcel) = self.stage {
            return Some(Job::Store(parcel));
        }
        let own = self.sums.filter(|own| own.known < own.count)?;
        Sector::new(own.first.get().saturating_add(own.known.into())).map(Job::Sum)
    }

    /// Take a request to write a sector.
    fn store(&mut self, parcel: Parcel) -> Outcome {
        if !self.is_there {
            return Outcome::Flash;
        }
        match self.stage {
            Stage::Ended(last, outcome) if last == parcel && outcome != Outcome::Refused => outcome,
            Stage::Writing(_) => Outcome::Busy,
            // Its bytes are still there, so the same request can come again.
            Stage::Ended(last, Outcome::Refused) if last == parcel => {
                self.stage = Stage::Idle;
                Outcome::Refused
            },
            Stage::Ended(..) | Stage::Idle => {
                self.stage = Stage::Writing(parcel);
                Outcome::Busy
            },
        }
    }

    /// Keep the check value of a [`Job::Sum`], `None` if the flash does not
    /// answer.
    #[inline]
    pub fn sum(&mut self, sector: Sector, value: Option<u32>) {
        let Some(sum) = value else { return self.lose() };
        if let Some(ref mut own) = self.sums
            && own.first.get().checked_add(own.known.into()) == Some(sector.get())
            && let Some(into) = own.values.get_mut(usize::from(own.known))
        {
            *into = sum;
            own.known = own.known.saturating_add(1);
        }
    }

    /// Unpack the sector of a [`Job::Store`]. Returns whether it is whole.
    #[inline]
    #[must_use = "only a whole sector may be written"]
    pub fn unpack(&self, parcel: Parcel, into: &mut Content, checksum: &mut dyn Checksum) -> bool {
        self.inbox.unpack(parcel.sector, parcel.length.into(), parcel.sum, into, checksum)
    }

    /// Get the check values of `count` sectors, or why they are not there.
    fn values(&mut self, first: Sector, count: u8) -> Result<[u32; 42], Outcome> {
        if !self.is_there {
            return Err(Outcome::Flash);
        }
        match self.sums.filter(|own| own.first == first && own.count == count) {
            Some(own) if own.known == count => Ok(own.values),
            Some(_) => Err(Outcome::Busy),
            None => {
                self.sums = Some(Sums { count, first, known: 0, values: [0; 42] });
                Err(Outcome::Busy)
            },
        }
    }
}

impl Default for Desk {
    #[inline]
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::{Desk, Job, Parcel};
    use crate::{
        answer::{Outcome, plain, sums},
        request::Request,
    };
    use ecam_model::checksum::{Checksum as _, Software};
    use ecam_pictures::sector::{LENGTH, Sector};

    /// Get a sector.
    fn sector(number: u16) -> Sector { Sector::new(number).unwrap_or(Sector::FIRST) }

    #[test]
    fn a_sector_is_written_once() {
        let mut desk = Desk::new();
        let own = sector(9);
        let content = [0xA5; LENGTH];
        for (offset, data) in (0_u16..).step_by(128).zip(content.as_chunks::<128>().0) {
            let answer = desk.answer(1, &Request::Write { data, offset, sector: own });
            assert_eq!(answer, Some(plain(1, 5, Outcome::Done)), "{offset}");
        }
        let sum = Software.crc32(&content);
        let parcel = Parcel { length: 4_096, sector: own, sum };
        let store = Request::Store { length: 4_096, sector: own, sum };
        assert_eq!(desk.next(), None, "nothing to do yet");
        assert_eq!(desk.answer(2, &store), Some(plain(2, 6, Outcome::Busy)), "it begins");
        assert_eq!(desk.next(), Some(Job::Store(parcel)), "the work");
        let mut into = [0; LENGTH];
        assert!(desk.unpack(parcel, &mut into, &mut Software), "whole");
        assert_eq!(into, content, "the content");
        let next = Request::Write { data: &[1, 2], offset: 0, sector: sector(10) };
        assert_eq!(desk.answer(3, &next), Some(plain(3, 5, Outcome::Done)), "the next one comes meanwhile");
        let other = Request::Store { length: 2, sector: sector(10), sum: 0 };
        assert_eq!(desk.answer(4, &other), Some(plain(4, 6, Outcome::Busy)), "but waits");
        assert_eq!(desk.next(), Some(Job::Store(parcel)), "one after the other");
        desk.end(Outcome::Done);
        for tag in [5, 6] {
            assert_eq!(desk.answer(tag, &store), Some(plain(tag, 6, Outcome::Done)), "also twice");
            assert_eq!(desk.next(), None, "nothing more to do");
        }
        assert_eq!(desk.answer(7, &other), Some(plain(7, 6, Outcome::Busy)), "now the next one");
    }

    #[test]
    fn a_damaged_sector_comes_again() {
        let mut desk = Desk::new();
        let store = Request::Store { length: 7, sector: sector(8), sum: 1 };
        assert_eq!(desk.answer(1, &store), Some(plain(1, 6, Outcome::Busy)), "it begins");
        let parcel = Parcel { length: 7, sector: sector(8), sum: 1 };
        assert!(!desk.unpack(parcel, &mut [0; LENGTH], &mut Software), "no bytes");
        desk.end(Outcome::Refused);
        assert_eq!(desk.answer(2, &store), Some(plain(2, 6, Outcome::Refused)), "told once");
        assert_eq!(desk.answer(3, &store), Some(plain(3, 6, Outcome::Busy)), "then it can come again");
    }

    #[test]
    fn check_values_come_one_by_one() {
        let mut desk = Desk::new();
        let request = Request::Sums(sector(4_094), 2);
        assert_eq!(desk.answer(1, &request), Some(plain(1, 4, Outcome::Busy)), "it begins");
        for (number, value) in [(4_094, 7), (4_095, 8)] {
            assert_eq!(desk.next(), Some(Job::Sum(sector(number))), "{number}");
            assert_eq!(desk.answer(2, &request), Some(plain(2, 4, Outcome::Busy)), "not all yet");
            desk.sum(sector(number), Some(value));
        }
        assert_eq!(desk.next(), None, "all are known");
        assert_eq!(desk.answer(3, &request), Some(sums(3, [7, 8].into_iter())), "the answer");
        desk.end(Outcome::Done);
        assert_eq!(desk.answer(4, &request), Some(plain(4, 4, Outcome::Busy)), "a change makes them unknown");
    }

    #[test]
    fn a_missing_flash_is_told() {
        let mut desk = Desk::new();
        desk.lose();
        let own = sector(8);
        for (command, request) in [
            (4, Request::Sums(own, 1)),
            (5, Request::Write { data: &[1], offset: 0, sector: own }),
            (6, Request::Store { length: 1, sector: own, sum: 0 }),
        ] {
            assert_eq!(desk.answer(1, &request), Some(plain(1, command, Outcome::Flash)), "{command}");
            assert_eq!(desk.next(), None, "nothing to do");
        }
        assert_eq!(desk.answer(1, &Request::Renew), None, "not about the flash");
    }
}
