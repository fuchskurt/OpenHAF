//! Program of the surface from its ELF file.

use crate::part::Source;
use core::error::Error;
use ecam_pictures::{index::Format, part::Part};
use object::{
    Endianness,
    elf::{FileHeader32, PT_LOAD},
    read::elf::{FileHeader as _, ProgramHeader as _},
};

/// Address in the RAM at which it starts.
const BEGIN: u32 = 0x240C_0000;
/// Most bytes.
const MOST: usize = 0x4_0000;

/// Read the bytes that the display copies into its RAM.
pub fn read(elf: &[u8]) -> Result<Source, Box<dyn Error>> {
    let header = FileHeader32::<Endianness>::parse(elf)?;
    let endian = header.endian()?;
    let mut image = Vec::new();
    for segment in header.program_headers(endian, elf)? {
        if segment.p_type(endian) != PT_LOAD || segment.p_filesz(endian) == 0 {
            continue;
        }
        let bytes = segment.data(endian, elf).map_err(|()| "a segment is not whole")?;
        let place = segment.p_paddr(endian).checked_sub(BEGIN).ok_or("a segment is before the program")?;
        let from = usize::try_from(place)?;
        let end = from.checked_add(bytes.len()).filter(|&last| last <= MOST).ok_or("the program is too large")?;
        if image.len() < end {
            image.resize(end, 0xFF);
        }
        image.get_mut(from..end).ok_or("a segment has no place")?.copy_from_slice(bytes);
    }
    if image.is_empty() {
        return Err("the program is empty".into());
    }
    Ok(Source::plain(Part::PROGRAM, Format::Program, image))
}
