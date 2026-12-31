//! Image of a program from its ELF file.

use crate::vectors;
use core::{error::Error, ops::Range};
use object::{
    Endianness,
    Object as _,
    ObjectSection as _,
    elf::{EM_ARM, ET_EXEC, PT_LOAD},
    read::elf::{ElfFile32, ProgramHeader as _},
};

/// Value of erased flash.
const ERASED: u8 = 0xFF;

/// Name of the section with the vectors.
const VECTORS: &str = ".vector_table";

/// Get the content of the part `room` of the flash, up to its last used byte.
pub fn image(elf: &[u8], room: &Range<u32>) -> Result<Vec<u8>, Box<dyn Error>> {
    let file = ElfFile32::<Endianness>::parse(elf)?;
    let endian = file.endian();
    let elf_info = file.elf_header();
    if endian != Endianness::Little
        || elf_info.e_machine.get(endian) != EM_ARM
        || elf_info.e_type.get(endian) != ET_EXEC
    {
        return Err("expected a little-endian ARM executable".into());
    }
    let mut image = Vec::new();
    let mut parts = Vec::new();
    for header in file.elf_program_headers() {
        let data = header.data(endian, elf).map_err(|()| "a segment is not in the file")?;
        if header.p_type.get(endian) != PT_LOAD || data.is_empty() {
            continue;
        }
        let address = header.p_paddr.get(endian);
        let part = address..address.saturating_add(u32::try_from(data.len())?);
        if is_shared(&parts, &part) {
            return Err(format!("the segment at {address:#010X} overlaps another one").into());
        }
        place(&mut image, room, address, data)?;
        parts.push(part);
    }
    let table = file.section_by_name(VECTORS).filter(|section| section.address() == u64::from(room.start));
    let length = usize::try_from(table.ok_or("the vectors are not at the start of the image")?.size())?;
    let end = u32::try_from(image.len()).map_err(|_error| "too large")?;
    vectors::check(&image, &(room.start..room.start.saturating_add(end)), length)?;
    Ok(image)
}

/// Whether `part` has an address of one of the `parts`.
pub fn is_shared(parts: &[Range<u32>], part: &Range<u32>) -> bool {
    parts.iter().any(|other| other.start < part.end && part.start < other.end)
}

/// Put `data` at `address` into the `image` of the addresses `room`.
pub fn place(image: &mut Vec<u8>, room: &Range<u32>, address: u32, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let outside = || format!("the segment at {address:#010X} is not in its part of the flash");
    let size = usize::try_from(room.end.saturating_sub(room.start))?;
    let start = usize::try_from(address.checked_sub(room.start).ok_or_else(outside)?)?;
    let end = start.checked_add(data.len()).filter(|&end| end <= size).ok_or_else(outside)?;
    if image.len() < end {
        image.resize(end, ERASED);
    }
    image.get_mut(start..end).ok_or_else(outside)?.copy_from_slice(data);
    Ok(())
}
