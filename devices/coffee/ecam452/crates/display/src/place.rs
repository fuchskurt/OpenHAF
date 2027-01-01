//! Place for the firmware in the external flash, with its seal.

use crate::{
    checksum::{Resume, START},
    flash::{CHUNK, CHUNK_U32, ERASED, Fault, Flash, write},
    time::Clock,
};
use core::{ops::RangeInclusive, slice};
use ecam_model::checksum::Checksum;

/// Longest firmware.
pub const ROOM: u32 = 0xC_0000;

/// Shortest firmware.
pub const SHORTEST: u32 = 0x400;

/// Address of the seal. The place begins at 0.
pub const SEAL: u32 = 0xF_F000;

/// Address of the RAM that a firmware runs in.
pub const MEMORY: u32 = 0x2400_0000;

/// First bytes of a seal.
const MARK: [u8; 4] = *b"OHD1";

/// Second word of a seal, which nothing reads.
const RESERVED: u32 = 1;

/// Bytes of a seal.
const LENGTH: usize = 24;

/// Distance of the bytes for the starts from the seal.
const STARTS: u32 = 0x100;

/// Distance of the byte for the confirmation from the seal.
const CONFIRMATION: u32 = 0x200;

/// Starts of a firmware that is not confirmed.
const TRIES: usize = 3;

/// Times that the place is read before it counts as damaged.
const READS: u8 = 3;

/// Addresses that a stack can start at: the DTCM and the AXI SRAM, whose clocks
/// run after a reset, with their ends.
const STACKS: [RangeInclusive<u32>; 2] = [0x2000_0008..=0x2002_0000, 0x2400_0008..=0x2410_0000];

/// What tells one firmware from another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Label {
    /// Length, which is valid.
    length:  u32,
    /// CRC-32/MPEG-2.
    sum:     u32,
    /// Version.
    version: [u8; 3],
}

impl Label {
    /// Get the check value.
    #[inline]
    #[must_use = "the value is only read"]
    pub const fn checksum(self) -> u32 { self.sum }

    /// Get the length.
    #[inline]
    #[must_use = "the length is only read"]
    pub const fn length(self) -> u32 { self.length }

    /// Create a label, `None` for a length that no firmware has.
    #[inline]
    #[must_use = "the label is only made"]
    pub const fn new(length: u32, sum: u32, version: [u8; 3]) -> Option<Self> {
        if length < SHORTEST || length > ROOM || !length.is_multiple_of(4) {
            return None;
        }
        Some(Self { length, sum, version })
    }

    /// Get the version.
    #[inline]
    #[must_use = "the version is only read"]
    pub const fn version(self) -> [u8; 3] { self.version }
}

/// State of the place.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    /// Firmware that has worked.
    Confirmed(Label),
    /// No firmware, or a damaged one.
    #[default]
    Empty,
    /// Firmware that has not worked yet, and has a start left.
    Fresh(Label),
    /// Firmware that has not worked, and has no start left.
    Spent(Label),
}

impl State {
    /// Get the label of a firmware that can start.
    #[inline]
    #[must_use = "the label is only read"]
    pub const fn can_start(self) -> Option<Label> {
        match self {
            Self::Confirmed(label) | Self::Fresh(label) => Some(label),
            Self::Empty | Self::Spent(_) => None,
        }
    }

    /// Get the label of a whole firmware.
    #[inline]
    #[must_use = "the label is only read"]
    pub const fn label(self) -> Option<Label> {
        match self {
            Self::Confirmed(label) | Self::Fresh(label) | Self::Spent(label) => Some(label),
            Self::Empty => None,
        }
    }
}

/// Check of the firmware in the place, in steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scan {
    /// Whether its first words can start it.
    can_start: bool,
    /// Expected firmware.
    label:     Label,
    /// Bytes that are read.
    offset:    u32,
    /// Check value of these bytes.
    sum:       u32,
}

impl Scan {
    /// Begin to check for a firmware with this label.
    #[inline]
    #[must_use = "the check is only begun"]
    pub const fn new(label: Label) -> Self { Self { can_start: false, label, offset: 0, sum: START } }

    /// Read the next part, and get whether the firmware is whole after the
    /// last one.
    ///
    /// # Errors
    ///
    /// [`Fault`] if the flash does not answer.
    #[inline]
    pub fn step<F, C>(&mut self, flash: &mut F, checksum: &mut C) -> Result<Option<bool>, Fault>
    where
        F: Flash,
        C: Resume,
    {
        let mut buffer = [0; CHUNK];
        let length = self.label.length.saturating_sub(self.offset).min(CHUNK_U32);
        let Some(part) = buffer.get_mut(..length.saturating_cast::<usize>()) else { return Ok(Some(false)) };
        flash.read(self.offset, part)?;
        if self.offset == 0 {
            self.can_start = is_startable(part, self.label.length);
        }
        self.sum = checksum.resume(self.sum, part);
        self.offset = self.offset.saturating_add(length);
        let is_whole = self.can_start && self.sum == self.label.sum;
        Ok((self.offset >= self.label.length).then_some(is_whole))
    }
}

/// Look at the place, in steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Look {
    /// Times that it was read before.
    reads: u8,
    /// State of the place if its firmware is whole, and the check of it.
    scan:  Option<(State, Scan)>,
}

impl Look {
    /// Begin with the seal.
    #[inline]
    #[must_use = "the look is only begun"]
    pub const fn new() -> Self { Self { reads: 0, scan: None } }

    /// Read the next part, and get the state after the last one.
    ///
    /// # Errors
    ///
    /// [`Fault`] if the flash does not answer.
    #[inline]
    pub fn step<F, C>(&mut self, flash: &mut F, checksum: &mut C) -> Result<Option<State>, Fault>
    where
        F: Flash,
        C: Resume,
    {
        if let Some((state, ref mut scan)) = self.scan {
            let Some(is_whole) = scan.step(flash, checksum)? else { return Ok(None) };
            self.scan = None;
            if is_whole {
                return Ok(Some(state));
            }
        } else {
            let state = state(flash, checksum)?;
            if let Some(label) = state.label() {
                self.scan = Some((state, Scan::new(label)));
                return Ok(None);
            }
        }
        // A single wrong bit on the way must not give a firmware up.
        self.reads = self.reads.saturating_add(1);
        Ok((self.reads >= READS).then_some(State::Empty))
    }
}

impl Default for Look {
    #[inline]
    fn default() -> Self { Self::new() }
}

/// Confirm the firmware, and get whether it is confirmed now.
///
/// # Errors
///
/// [`Fault`] if the flash does not answer.
#[inline]
pub fn confirm<F, C>(flash: &mut F, clock: &mut C) -> Result<bool, Fault>
where
    F: Flash,
    C: Clock,
{
    write(flash, clock, SEAL.saturating_add(CONFIRMATION), &[0])
}

/// Whether a firmware of this `length` begins with a stack that the chip has
/// after a reset, and with an entry in itself.
#[inline]
#[must_use = "the firmware is only checked"]
pub fn is_startable(firmware: &[u8], length: u32) -> bool {
    let Some(&[stack, entry]) = firmware.as_chunks::<4>().0.first_chunk() else { return false };
    let [top, reset] = [stack, entry].map(u32::from_le_bytes);
    let code = MEMORY.saturating_add(8)..MEMORY.saturating_add(length);
    STACKS.iter().any(|stacks| stacks.contains(&top))
        && top.is_multiple_of(8)
        && code.contains(&reset)
        && !reset.is_multiple_of(2)
}

/// Read a seal, `None` without a valid one.
fn decode(bytes: &[u8; LENGTH], checksum: &mut dyn Checksum) -> Option<Label> {
    let (told, sum) = bytes.split_last_chunk::<4>()?;
    if checksum.crc32(told) != u32::from_le_bytes(*sum) {
        return None;
    }
    let &[mark, _reserved, length, firmware, [major, minor, patch, 0]] = told.as_chunks::<4>().0 else { return None };
    if mark != MARK {
        return None;
    }
    Label::new(u32::from_le_bytes(length), u32::from_le_bytes(firmware), [major, minor, patch])
}

/// Get the bytes of the seal for a firmware.
fn encode(label: Label, checksum: &mut dyn Checksum) -> [u8; LENGTH] {
    let Label { length, sum, version: [major, minor, patch] } = label;
    let parts = [MARK, RESERVED.to_le_bytes(), length.to_le_bytes(), sum.to_le_bytes(), [major, minor, patch, 0]];
    let mut bytes = [0; LENGTH];
    for (into, from) in bytes.iter_mut().zip(parts.as_flattened()) {
        *into = *from;
    }
    if let Some((told, last)) = bytes.split_last_chunk_mut::<4>() {
        *last = checksum.crc32(told).to_le_bytes();
    }
    bytes
}

/// Whether `memory` still has the bytes of the firmware in the place.
#[inline]
pub fn runs(state: State, memory: &[u8], checksum: &mut dyn Checksum) -> bool {
    state.label().is_some_and(|label| {
        memory.get(..label.length.saturating_cast::<usize>()).is_some_and(|bytes| checksum.crc32(bytes) == label.sum)
    })
}

/// Write the seal of a whole firmware into its erased sector, and get whether
/// it is there.
///
/// # Errors
///
/// [`Fault`] if the flash does not answer.
#[inline]
pub fn seal<F, C>(flash: &mut F, clock: &mut C, checksum: &mut dyn Checksum, label: Label) -> Result<bool, Fault>
where
    F: Flash,
    C: Clock,
{
    let marks = marks(flash)?;
    Ok(marks.iter().all(|&mark| mark == ERASED) && write(flash, clock, SEAL, &encode(label, checksum))?)
}

/// Take a start of a firmware that is not confirmed, and get whether it is
/// used up now.
///
/// # Errors
///
/// [`Fault`] if the flash does not answer.
#[inline]
pub fn take_start<F, C>(flash: &mut F, clock: &mut C) -> Result<bool, Fault>
where
    F: Flash,
    C: Clock,
{
    let [starts @ .., _confirmation] = marks(flash)?;
    let address = SEAL.saturating_add(STARTS);
    match (address..).zip(starts).find(|&(_, mark)| mark == ERASED) {
        Some((next, _)) => write(flash, clock, next, &[0]),
        None => Ok(false),
    }
}

/// Read the bytes for the starts and the one for the confirmation.
fn marks<F>(flash: &mut F) -> Result<[u8; TRIES.strict_add(1)], Fault>
where
    F: Flash,
{
    let mut marks = [0; TRIES.strict_add(1)];
    let [ref mut starts @ .., ref mut confirmation] = marks;
    flash.read(SEAL.saturating_add(STARTS), starts)?;
    flash.read(SEAL.saturating_add(CONFIRMATION), slice::from_mut(confirmation))?;
    Ok(marks)
}

/// Get the state that the place has if its firmware is whole.
fn state<F>(flash: &mut F, checksum: &mut dyn Checksum) -> Result<State, Fault>
where
    F: Flash,
{
    let mut bytes = [0; LENGTH];
    flash.read(SEAL, &mut bytes)?;
    let Some(label) = decode(&bytes, checksum) else { return Ok(State::Empty) };
    // A byte whose program lost its supply counts like a whole one.
    let [starts @ .., confirmation] = marks(flash)?;
    Ok(if confirmation != ERASED {
        State::Confirmed(label)
    } else if starts.contains(&ERASED) {
        State::Fresh(label)
    } else {
        State::Spent(label)
    })
}

#[cfg(test)] mod tests;
