//! File that the radio module reads in pieces: a table with a check value and
//! the place of each sector, then the packed sectors.

use crate::flash::Flash;
use core::{error::Error, iter};
use ecam_model::checksum::{Checksum as _, Software};
use ecam_pictures::{
    lz4,
    sector::{Content, LENGTH},
};
use lz4_flex::block::compress;

/// Begin of the file.
const MAGIC: [u8; 4] = *b"ECPU";
/// Bytes before the table.
const HEAD: usize = 16;
/// Bytes of a line of the table.
const LINE: usize = 8;

/// Packed sector.
#[derive(Clone, Debug)]
struct Packed {
    /// Packed bytes.
    bytes: Vec<u8>,
    /// Check value of its content.
    sum:   u32,
}

/// Sectors of a flash, packed.
#[derive(Clone, Debug)]
pub struct File {
    /// Content of the flash.
    flash:  Vec<u8>,
    /// Its sectors.
    packed: Vec<Packed>,
}

impl File {
    /// Get the number of sectors that differ from the `last` file.
    pub fn changes(&self, last: Option<&Self>) -> usize {
        let old = last.map_or(&[][..], |own| &own.packed);
        let sums = old.iter().map(|own| Some(own.sum)).chain(iter::repeat(None));
        self.packed.iter().zip(sums).filter(|&(own, before)| Some(own.sum) != before).count()
    }

    /// Get the content of the flash.
    pub fn flash(&self) -> &[u8] { &self.flash }

    /// Pack a `flash`. A sector that gets longer by it stays as it is.
    pub fn new(flash: &Flash) -> Result<Self, Box<dyn Error>> {
        let (sectors, rest) = flash.bytes().as_chunks::<LENGTH>();
        if !rest.is_empty() {
            return Err("a sector is not whole".into());
        }
        let pack = |sector: &Content| {
            let small = compress(sector);
            Packed { bytes: if small.len() < LENGTH { small } else { sector.to_vec() }, sum: Software.crc32(sector) }
        };
        Ok(Self { flash: flash.bytes().to_vec(), packed: sectors.iter().map(pack).collect() })
    }

    /// Read a file, whose sectors have to fit to their check values.
    pub fn read(bytes: &[u8]) -> Result<Self, Box<dyn Error>> {
        let (head, rest) = bytes.split_first_chunk::<HEAD>().ok_or("the file has no begin")?;
        let (words, _) = head.as_chunks::<4>();
        let &[magic, _, [n0, n1, 0, 0], sum] = words.as_array().ok_or("the file has no begin")? else {
            return Err("the begin of the file is wrong".into());
        };
        let count = usize::from(u16::from_le_bytes([n0, n1]));
        let length = count.saturating_add(1).saturating_mul(LINE);
        let table = rest.get(..length).ok_or("the table is not whole")?;
        if magic != MAGIC || Software.crc32(table) != u32::from_le_bytes(sum) {
            return Err("the table is damaged".into());
        }
        let (words_of, _) = table.as_chunks::<4>();
        let numbers: Vec<u32> = words_of.iter().map(|&word| u32::from_le_bytes(word)).collect();
        let (lines, _) = numbers.as_chunks::<2>();
        let mut own = Self { flash: Vec::new(), packed: Vec::new() };
        for (&[check, begin], &[_, end]) in lines.iter().zip(lines.iter().skip(1)) {
            let packed = bytes.get(begin.try_into()?..end.try_into()?).ok_or("a sector is not whole")?;
            let mut sector = [0; LENGTH];
            if packed.len() == LENGTH {
                sector.copy_from_slice(packed);
            } else {
                lz4::unpack(packed, &mut sector).ok_or("a sector does not unpack")?;
            }
            if Software.crc32(&sector) != check {
                return Err("a sector is damaged".into());
            }
            own.flash.extend(sector);
            own.packed.push(Packed { bytes: packed.to_vec(), sum: check });
        }
        Ok(own)
    }

    /// Get the number of sectors.
    pub const fn sectors(&self) -> usize { self.packed.len() }

    /// Get the bytes of the file.
    pub fn to_bytes(&self, [major, minor, patch]: [u8; 3]) -> Result<Vec<u8>, Box<dyn Error>> {
        let length = self.packed.len().saturating_add(1).saturating_mul(LINE);
        let mut place = HEAD.saturating_add(length);
        let mut table = Vec::new();
        for sector in &self.packed {
            table.extend(sector.sum.to_le_bytes());
            table.extend(u32::try_from(place)?.to_le_bytes());
            place = place.saturating_add(sector.bytes.len());
        }
        table.extend([0; 4]);
        table.extend(u32::try_from(place)?.to_le_bytes());
        let mut bytes = MAGIC.to_vec();
        bytes.extend([major, minor, patch, 0]);
        bytes.extend(u16::try_from(self.packed.len())?.to_le_bytes());
        bytes.extend([0; 2]);
        bytes.extend(Software.crc32(&table).to_le_bytes());
        bytes.extend(table);
        for sector in &self.packed {
            bytes.extend(&sector.bytes);
        }
        Ok(bytes)
    }
}
