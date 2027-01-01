//! File with the pictures that `tools/pictures` has made.

use ecam_model::checksum::Checksum;
use ecam_pictures::{
    lz4,
    sector::{COUNT, LENGTH},
};

/// Begin of the file.
const MAGIC: [u8; 4] = *b"ECPU";
/// Bytes before the table.
const HEAD: usize = 16;

/// Get the content of the flash, `None` for a damaged file. Each part has a
/// check value of its own, so only the table is checked.
pub fn unpack(file: &[u8], checksum: &mut dyn Checksum) -> Option<Vec<u8>> {
    let (head, rest) = file.split_first_chunk::<HEAD>()?;
    let &[magic, _, [low, high, 0, 0], sum] = head.as_chunks::<4>().0.as_array()? else { return None };
    let count = u16::from_le_bytes([low, high]);
    let lines = usize::from(count).checked_add(1)?;
    let (table, _) = rest.as_chunks::<8>().0.split_at_checked(lines)?;
    if magic != MAGIC || count > COUNT || checksum.crc32(table.as_flattened()) != u32::from_le_bytes(sum) {
        return None;
    }
    let mut flash = vec![0; usize::from(count).checked_mul(LENGTH)?];
    let places = table.iter().map(|&[_, _, _, _, place @ ..]| u32::from_le_bytes(place).saturating_cast::<usize>());
    for (sector, (begin, end)) in flash.as_chunks_mut::<LENGTH>().0.iter_mut().zip(places.clone().zip(places.skip(1))) {
        let packed = file.get(begin..end)?;
        if packed.len() == LENGTH {
            sector.copy_from_slice(packed);
        } else {
            lz4::unpack(packed, sector)?;
        }
    }
    Some(flash)
}

#[cfg(test)]
mod tests {
    use super::{HEAD, LENGTH, MAGIC, unpack};
    use ecam_model::checksum::{Checksum as _, Software};

    #[test]
    fn a_file_has_plain_and_packed_sectors() {
        let first: Vec<u8> = (0..LENGTH).map(|place| place.wrapping_rem(251).saturating_cast()).collect();
        // A run of 4096 bytes: the first one and a copy of the others.
        let second = [&[0x1F, 5, 1, 0][..], &[u8::MAX; 15], &[251, 0]].concat();
        let begin = HEAD.strict_add(24);
        let places = [begin, begin.strict_add(LENGTH), begin.strict_add(LENGTH).strict_add(second.len())];
        let table: Vec<u8> =
            places.iter().flat_map(|&place| [[0; 4], place.saturating_cast::<u32>().to_le_bytes()].concat()).collect();
        let sum = Software.crc32(&table).to_le_bytes();
        let file = [&MAGIC[..], &[0, 1, 0, 0], &[2, 0, 0, 0], &sum, &table, &first, &second].concat();
        let flash = unpack(&file, &mut Software).unwrap_or_default();
        assert_eq!(flash.get(..LENGTH), Some(&*first), "as it is");
        assert_eq!(flash.get(LENGTH..), Some(&[5; LENGTH][..]), "packed");
        for place in [0, HEAD, file.len().strict_sub(1)] {
            let mut damaged = file.clone();
            damaged.iter_mut().skip(place).take(1).for_each(|byte| *byte ^= 0x10);
            assert_eq!(unpack(&damaged, &mut Software), None, "byte {place}");
        }
    }
}
