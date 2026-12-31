//! Check and installation of the firmware, see `docs/update.md`.
//!
//! The seal at the end of the room for the firmware has its length and its
//! checksum. It is erased before the first page changes and written after the
//! last one, so a firmware that is not whole has none.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]
#![expect(clippy::exhaustive_structs, reason = "the board and the tool build them")]

#[cfg(test)] extern crate alloc;

pub mod checksum;

use checksum::{Checksum, crc32};

/// Baud rate of the loader and of the firmware at the port of the radio module.
/// A loader in a machine keeps it for good.
pub const BAUD: u32 = 500_000;

/// Address of the flash.
pub const MEMORY: usize = 0x0800_0000;

/// Size of a page of the flash.
pub const PAGE: usize = 0x800;

/// Pages for the firmware, up to the end of the flash.
pub const PAGES: usize = 62;

/// Offset of the firmware in the flash, behind the loader.
pub const FIRMWARE: usize = 0x1000;

/// Length of the room for the firmware, with its seal.
pub const ROOM: usize = PAGE.strict_mul(PAGES);

/// Offset of the seal in the room for the firmware.
pub const SEAL: usize = ROOM.strict_sub(8);

/// [`MEMORY`] as a word.
pub const MEMORY_U32: u32 = word(MEMORY);

/// [`PAGE`] as a word.
pub const PAGE_U32: u32 = word(PAGE);

/// [`FIRMWARE`] as a word.
pub const FIRMWARE_U32: u32 = word(FIRMWARE);

/// [`SEAL`] as a word.
pub const SEAL_U32: u32 = word(SEAL);

// The loader and the firmware are linked for these places, see both `memory.x`.
const _: () = {
    assert!(MEMORY.strict_add(FIRMWARE) == 0x0800_1000, "start of the firmware");
    assert!(SEAL == 0x1_EFF8, "length of the firmware");
    assert!(FIRMWARE.strict_add(ROOM) == 0x2_0000, "length of the flash");
    assert!(FIRMWARE.is_multiple_of(PAGE), "the loader has whole pages");
    assert!(SEAL.is_multiple_of(8), "the seal is a double word");
    assert!(PAGES <= 0x100, "a byte has the number of a page");
};

/// Version of the firmware that is built with this crate.
pub const VERSION: [&str; 3] =
    [env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR"), env!("CARGO_PKG_VERSION_PATCH")];

/// Version of the messages.
const PROTOCOL: u8 = 1;

/// Second half of the head of each request.
const MAGIC: [u8; 2] = [0x5A, 0xA5];

/// Length of the head of a request.
const HEAD: usize = 4;

/// Longest request: a page with its head and its checksum.
const LONGEST: usize = PAGE.strict_add(HEAD).strict_add(4);

/// Last page of the room, which has the seal.
const LAST: usize = PAGES.strict_sub(1);

/// Erased double word.
const ERASED: [u8; 8] = [0xFF; 8];

/// Shortest firmware: the stack pointer and the 15 vectors of the core.
const SHORTEST: usize = 64;

/// Time in ms after a reset in which the radio module can hold the loader.
const WINDOW: u32 = 500;

/// The same after a loss of the supply, with which the module starts anew, too.
const LONG_WINDOW: u32 = 4_000;

/// Time in ms without a request after which a whole firmware starts.
const PATIENCE: u32 = 5_000;

/// Time in ms without a byte after which a request is broken off.
const GAP: u32 = 30;

/// Serial port and clock.
pub trait Port {
    /// Get the milliseconds since the start. They may run slow.
    fn now(&mut self) -> u32;

    /// Wait for a byte until this time, `None` if there is none.
    fn receive(&mut self, until: u32) -> Option<u8>;

    /// Send `bytes`.
    fn send(&mut self, bytes: &[u8]);
}

/// Room for the firmware in the flash.
pub trait Room {
    /// Get its content.
    fn content(&self) -> &[u8];

    /// Erase a page. The caller checks the content.
    fn erase(&mut self, page: usize);

    /// Whether no read had a double error since the last call. A double word
    /// that lost its supply while it was written can have one, also with right
    /// bits.
    fn is_sound(&mut self) -> bool;

    /// Whether the content begins with a stack that the chip can start, and an
    /// entry in its first `length` bytes.
    fn is_startable(&self, length: usize) -> bool;

    /// Program an erased double word. The caller checks the content.
    fn program(&mut self, offset: usize, bytes: [u8; 8]);
}

/// Why the loader starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "the start has no other cause")]
pub enum Cause {
    /// Reset with the supply on.
    Reset,
    /// The supply came on.
    Supply,
}

/// What the radio module asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Request {
    /// Stay in the loader.
    Hold,
    /// Write the page with this number.
    Page(usize),
    /// Check the firmware and start it.
    Seal,
}

impl Request {
    /// Get the request with this head, and the length of its content.
    const fn read([kind, number, ..]: [u8; HEAD]) -> Option<(Self, usize)> {
        match kind {
            b'H' => Some((Self::Hold, 0)),
            b'P' if number.saturating_cast::<usize>() < PAGES => Some((Self::Page(number.saturating_cast()), PAGE)),
            b'S' => Some((Self::Seal, 8)),
            _ => None,
        }
    }
}

/// Loader with its hardware.
#[derive(Debug)]
pub struct Loader<P, R, C> {
    /// Calculator of the checksums.
    pub checksum: C,
    /// Serial port and clock.
    pub port:     P,
    /// Room for the firmware.
    pub room:     R,
}

impl<P, R, C> Loader<P, R, C>
where
    P: Port,
    R: Room,
    C: Checksum,
{
    /// Send an answer with its checksum.
    fn answer(&mut self, head: [u8; 4]) {
        let sum = crc32(&mut self.checksum, &head);
        self.port.send(&head);
        self.port.send(&sum.to_le_bytes());
    }

    /// Check a firmware with this `seal`, and write it into an erased place.
    fn close(&mut self, seal: [u8; 8]) -> bool {
        if !self.is_firmware(seal) {
            return false;
        }
        let stored = self.seal();
        if stored != ERASED {
            // Another seal stays, and with it its firmware.
            return stored == seal;
        }
        self.room.program(SEAL, seal);
        let is_done = self.seal() == seal;
        if !is_done {
            // A page that has lost its supply during an erase can refuse it,
            // and the next attempt begins with an erased one.
            self.room.erase(LAST);
        }
        is_done
    }

    /// Whether the firmware has this length and checksum, and can start.
    fn is_firmware(&mut self, seal: [u8; 8]) -> bool {
        let [length, sum] = numbers(seal);
        let Ok(end) = usize::try_from(length) else { return false };
        let _before = self.room.is_sound();
        // The unit for the checksum takes whole words.
        (SHORTEST..=SEAL).contains(&end)
            && end.is_multiple_of(4)
            && self.room.content().get(..end).is_some_and(|bytes| crc32(&mut self.checksum, bytes) == sum)
            && self.room.is_startable(end)
            && self.room.is_sound()
    }

    /// Whether these places have the `wanted` content without an error.
    fn is_same(&mut self, start: usize, wanted: &[u8]) -> bool {
        let _before = self.room.is_sound();
        let end = start.saturating_add(wanted.len());
        self.room.content().get(start..end) == Some(wanted) && self.room.is_sound()
    }

    /// Whether there is a whole firmware.
    fn is_whole(&mut self) -> bool {
        let seal = self.seal();
        self.is_firmware(seal)
    }

    /// Take a request with its content until this time.
    fn receive(&mut self, buffer: &mut [u8; LONGEST], until: u32) -> Option<Request> {
        let mut length = HEAD;
        let mut found = None;
        let mut place = 0;
        while place < length.saturating_add(if found.is_some() { 4 } else { 0 }) {
            let end = if place == 0 { until } else { self.port.now().wrapping_add(GAP) };
            let byte = self.port.receive(end)?;
            *buffer.get_mut(place)? = byte;
            place = place.saturating_add(1);
            if place == HEAD {
                let head = *buffer.first_chunk::<HEAD>()?;
                found = Request::read(head).filter(|_| head.ends_with(&MAGIC));
                let Some((_, size)) = found else {
                    // It is not meant for the loader. The next one follows a
                    // gap.
                    self.skip(until);
                    return None;
                };
                length = HEAD.saturating_add(size);
            }
        }
        let (body, sum) = buffer.get(..place)?.split_last_chunk::<4>()?;
        (crc32(&mut self.checksum, body).to_le_bytes() == *sum).then_some(found?.0)
    }

    /// Serve the radio module after a start with this `cause`, until a whole
    /// firmware may start.
    #[inline]
    pub fn run(&mut self, cause: Cause) {
        let mut buffer = [0; LONGEST];
        let mut is_whole = self.is_whole();
        let mut is_blank = false;
        let mut is_held = false;
        let window = match cause {
            Cause::Reset => WINDOW,
            Cause::Supply => LONG_WINDOW,
        };
        let mut until = self.port.now().wrapping_add(window);
        loop {
            if is_late(self.port.now(), until) {
                if is_whole {
                    return;
                }
                until = self.port.now().wrapping_add(PATIENCE);
            }
            let Some(request) = self.receive(&mut buffer, until) else { continue };
            let content = buffer.get(HEAD..).unwrap_or_default();
            let is_written = match request {
                Request::Hold => true,
                Request::Page(page) => self.write(page, content, &mut is_blank),
                Request::Seal => content.first_chunk().is_some_and(|seal| self.close(*seal)),
            };
            if request != Request::Hold {
                is_whole = self.is_whole();
            }
            // A seal counts only with a firmware that is whole after it.
            let is_done = is_written && (is_whole || request != Request::Seal);
            let [kind, number, ..] = buffer;
            self.answer([kind | 0x80, number, u8::from(is_done) | u8::from(is_whole).wrapping_shl(1), PROTOCOL]);
            if request == Request::Seal && is_done {
                return;
            }
            // Only the first `Hold` in a row makes a whole firmware wait.
            if request != Request::Hold || !is_held {
                until = self.port.now().wrapping_add(PATIENCE);
            }
            is_held = request == Request::Hold;
        }
    }

    /// Get the seal, zeros for one with an error.
    fn seal(&mut self) -> [u8; 8] {
        let _before = self.room.is_sound();
        let seal = self.room.content().get(SEAL..).and_then(|bytes| bytes.first_chunk()).copied().unwrap_or([0; 8]);
        if self.room.is_sound() { seal } else { [0; 8] }
    }

    /// Leave out bytes until a gap or this time.
    fn skip(&mut self, until: u32) {
        while !is_late(self.port.now(), until) {
            let gap = self.port.now().wrapping_add(GAP);
            if self.port.receive(gap).is_none() {
                return;
            }
        }
    }

    /// Write a `page`, and get whether it has this `content` then. The last one
    /// ends before the seal, and `is_blank` tells whether it is erased since
    /// the start.
    fn write(&mut self, page: usize, content: &[u8], is_blank: &mut bool) -> bool {
        let start = page.saturating_mul(PAGE);
        let end = start.saturating_add(PAGE).min(SEAL);
        let wanted = content.get(..end.saturating_sub(start)).unwrap_or_default();
        if page >= PAGES || wanted.is_empty() {
            return false;
        }
        if self.seal() != ERASED {
            self.room.erase(LAST);
            // No page changes under the bits of a seal.
            if !self.room.content().ends_with(&ERASED) {
                return false;
            }
            *is_blank = true;
        }
        if !self.is_same(start, wanted) {
            if page != LAST || !*is_blank {
                self.room.erase(page);
            }
            *is_blank = *is_blank && page != LAST;
            for (offset, &bytes) in (start..end).step_by(8).zip(wanted.as_chunks::<8>().0) {
                if bytes != ERASED {
                    self.room.program(offset, bytes);
                }
            }
        }
        self.seal() == ERASED && self.is_same(start, wanted)
    }
}

/// Whether `now` is at this time or behind it, with wrap-around.
const fn is_late(now: u32, until: u32) -> bool { !until.wrapping_sub(now).cast_signed().is_positive() }

/// Get an offset or an address as a word.
const fn word(place: usize) -> u32 {
    let word: u32 = place.saturating_cast();
    assert!(word.saturating_cast::<usize>() == place, "a word has the places of the flash");
    word
}

/// Get the length and the checksum of a seal.
fn numbers(seal: [u8; 8]) -> [u32; 2] {
    let mut numbers = [0; 2];
    for (number, bytes) in numbers.iter_mut().zip(seal.as_chunks::<4>().0) {
        *number = u32::from_le_bytes(*bytes);
    }
    numbers
}

#[cfg(test)] mod tests;
