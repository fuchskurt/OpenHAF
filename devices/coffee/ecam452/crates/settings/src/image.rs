//! Reading of the parameters from the EEPROM.

#[cfg(test)] mod tests;

#[cfg(any(test, feature = "simulation"))]
use crate::{page::Page, table::GROUPS};
use crate::{
    page::{Map, PAGE_LENGTH, SIZE, Stamp, address},
    parameters::{Condition, Parameters},
};
use ecam_model::checksum::{Checksum, Software};

/// Number of pages that are read together.
const TOGETHER: u8 = 8;

/// Number of bytes of the pages that are read together.
const STEP: u16 = SECTION_LENGTH.saturating_cast();

/// Maximum number of bytes of a [`Section`].
pub const SECTION_LENGTH: usize = 256;

/// Part of the EEPROM to read next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_structs, reason = "the firmware takes it apart")]
pub struct Section {
    /// Address of the first byte.
    pub address: u16,
    /// Number of bytes, at most [`SECTION_LENGTH`].
    pub length:  u16,
}

/// Collects the newest values from all pages.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reader {
    /// Whether a section could not be read.
    is_unread:  bool,
    /// Places of the pages.
    map:        Map,
    /// Place of the next page.
    next:       u8,
    /// Parameters so far.
    parameters: Parameters,
}

impl Reader {
    /// Get the parameters and their places. All are defaults if nothing of this
    /// machine was found. Nothing is moved, because the stack has no room for
    /// it.
    #[inline]
    pub fn finish(&mut self) -> (&mut Parameters, &mut Map) {
        if self.map != Map::default() {
            self.parameters.derive();
            self.parameters.derive_grounds();
            // A page that was not read can have newer values.
            let is_whole = self.section().is_none() && !self.map.is_partial() && !self.is_unread;
            self.parameters.set_condition(if is_whole { Condition::Complete } else { Condition::Partial });
        }
        (&mut self.parameters, &mut self.map)
    }

    /// Handle the bytes of the last [`section`](Self::section), none if they
    /// could not be read.
    #[inline]
    pub fn receive<C>(&mut self, bytes: &[u8], checksum: &mut C)
    where
        C: Checksum,
    {
        if self.section().is_none() {
            return;
        }
        self.is_unread |= bytes.len() != usize::from(STEP);
        for (place, page) in (self.next..).zip(bytes.as_chunks::<PAGE_LENGTH>().0) {
            self.take(place, page, checksum);
        }
        self.next = self.next.saturating_add(TOGETHER);
    }

    /// Get the part of the EEPROM to read next, `None` at the end.
    #[inline]
    #[must_use = "the section has to be read"]
    pub fn section(&self) -> Option<Section> {
        let address = address(self.next);
        (address < SIZE).then_some(Section { address, length: STEP })
    }

    /// Take the values of the page at `place` if they are the newest ones.
    fn take<C>(&mut self, place: u8, page: &[u8; PAGE_LENGTH], checksum: &mut C)
    where
        C: Checksum,
    {
        let Some((stamp, data)) = Stamp::read(page, checksum) else { return };
        if self.map.find(place, stamp) {
            self.parameters.load_group(stamp.group, data);
        }
    }
}

impl Default for Reader {
    #[inline]
    fn default() -> Self { Self { is_unread: false, map: Map::default(), next: 0, parameters: Parameters::default() } }
}

/// Get the parameters and their places from the whole EEPROM.
#[inline]
#[must_use = "the image is only read"]
pub fn decode(image: &[u8]) -> (Parameters, Map) {
    let mut reader = Reader::default();
    while let Some(Section { address, length }) = reader.section() {
        let start = usize::from(address);
        reader.receive(image.get(start..start.saturating_add(length.into())).unwrap_or_default(), &mut Software);
    }
    let (parameters, map) = reader.finish();
    (parameters.clone(), map.clone())
}

/// Get an EEPROM that has `parameters` twice, for a simulated machine.
#[cfg(any(test, feature = "simulation"))]
#[inline]
#[must_use = "the bytes are the simulated EEPROM"]
pub fn simulated(parameters: &Parameters) -> [u8; 4_096] {
    let mut image = [0xFF; 4_096];
    let groups = (0..GROUPS.saturating_cast::<u8>()).cycle();
    for (place, group) in (0..GROUPS.saturating_mul(2).saturating_cast()).zip(groups) {
        let page = Page::new(place, Stamp { group, sequence: 1 }, parameters, &mut Software);
        for (into, byte) in image.iter_mut().skip(page.address().into()).zip(page.bytes()) {
            *into = *byte;
        }
    }
    image
}
