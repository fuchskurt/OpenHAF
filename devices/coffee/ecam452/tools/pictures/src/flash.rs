//! Content of the flash: the index, and the places of the parts.

use crate::part::Source;
use alloc::collections::{BTreeMap, btree_map};
use core::{cmp::Reverse, error::Error};
use ecam_model::checksum::{Checksum as _, Software};
use ecam_pictures::{
    index::{self, Entry, Index, ROOM, SECTORS},
    sector::{COUNT, LENGTH, LENGTH_U32},
};

/// Flash up to its last used sector.
#[derive(Clone, Debug)]
pub struct Flash {
    /// Content.
    bytes: Vec<u8>,
    /// Number of the parts.
    count: usize,
}

impl Flash {
    /// Get the content.
    pub fn bytes(&self) -> &[u8] { &self.bytes }

    /// Get the number of the parts.
    pub const fn count(&self) -> usize { self.count }

    /// Put the `parts` into a flash. A part that is in the `last` flash and has
    /// not got longer stays at its place.
    pub fn new(mut parts: Vec<Source>, version: [u8; 3], last: Option<&[u8]>) -> Result<Self, Box<dyn Error>> {
        let room = last.and_then(<[u8]>::first_chunk);
        let old = room.and_then(|own| Index::read(own, &mut Software));
        let mut used = vec![false; COUNT.into()];
        used.iter_mut().take(SECTORS.into()).for_each(|sector| *sector = true);
        let mut places = BTreeMap::new();
        // Kept parts first, then the largest ones.
        parts.sort_by_key(|own| (Reverse(own.bytes.len()), own.part));
        for own in &parts {
            let needed = own.bytes.len();
            if let Some(entry) = old.as_ref().and_then(|index| index.find(own.part))
                && needed <= usize::try_from(entry.length)?.div_ceil(LENGTH).saturating_mul(LENGTH)
            {
                // nonzero: a constant.
                let first = usize::try_from(entry.place.wrapping_div(LENGTH_U32))?;
                take(&mut used, first, needed).ok_or("two parts have one place")?;
                places.insert(own.part, first);
            }
        }
        for own in &parts {
            if let btree_map::Entry::Vacant(place_of) = places.entry(own.part) {
                let first = (0..used.len())
                    .find(|&place| take(&mut used, place, own.bytes.len()).is_some())
                    .ok_or("the flash is full")?;
                place_of.insert(first);
            }
        }
        let end = used.iter().rposition(|&is_used| is_used).ok_or("no sector")?.saturating_add(1);
        let mut bytes = vec![0xFF; end.saturating_mul(LENGTH)];
        let mut entries = Vec::new();
        parts.sort_by_key(|own| own.part);
        for own in &parts {
            let place = places.get(&own.part).ok_or("no place")?.saturating_mul(LENGTH);
            let into = bytes.get_mut(place..place.saturating_add(own.bytes.len())).ok_or("outside of the flash")?;
            into.copy_from_slice(&own.bytes);
            let ([width, height], [x, y]) = (own.size, own.place);
            entries.push(Entry {
                colours: own.colours,
                count: own.count,
                format: own.format,
                height,
                length: own.bytes.len().try_into()?,
                part: own.part,
                place: place.try_into()?,
                sum: Software.crc32(&own.bytes),
                width,
                x,
                y,
            });
        }
        let head: &mut [u8; ROOM] = bytes.first_chunk_mut().ok_or("no index")?;
        if index::write(head, version, &entries, &mut Software) {
            Ok(Self { bytes, count: entries.len() })
        } else {
            Err("the index is not valid".into())
        }
    }
}

/// Take the sectors for `length` bytes from `first` on, `None` if one is used.
fn take(used: &mut [bool], first: usize, length: usize) -> Option<()> {
    let own = used.get_mut(first..first.checked_add(length.div_ceil(LENGTH))?)?;
    own.iter().all(|is_used| !is_used).then(|| own.fill(true))
}
