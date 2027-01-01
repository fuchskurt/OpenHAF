//! Image of a program from its ELF file.

use crate::vectors;
use core::{error::Error, ops::Range};
use object::{
    Endianness,
    elf::{EM_ARM, ET_EXEC, PT_LOAD},
    read::elf::{ElfFile32, ProgramHeader as _},
};

/// Value of erased flash.
const ERASED: u8 = 0xFF;

/// Get the content of the part `room` of the memory, up to its last used byte,
/// for a program with its stack in `ram`.
pub fn image(elf: &[u8], ram: &Range<u32>, room: &Range<u32>) -> Result<Vec<u8>, Box<dyn Error>> {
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
    for header in file.elf_program_headers() {
        let data = header.data(endian, elf).map_err(|()| "a segment is not in the file")?;
        if header.p_type.get(endian) != PT_LOAD || data.is_empty() {
            continue;
        }
        let address = header.p_paddr.get(endian);
        place(&mut image, room, address, data)?;
    }
    let end = u32::try_from(image.len()).map_err(|_error| "too large")?;
    vectors::check(&image, ram, &(room.start..room.start.saturating_add(end)))?;
    Ok(image)
}

/// Put `data` at `address` into the `image` of the addresses `room`.
pub fn place(image: &mut Vec<u8>, room: &Range<u32>, address: u32, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let outside = || format!("the segment at {address:#010X} is not in its part of the memory");
    let size = usize::try_from(room.end.saturating_sub(room.start))?;
    let start = usize::try_from(address.checked_sub(room.start).ok_or_else(outside)?)?;
    let end = start.checked_add(data.len()).filter(|&end| end <= size).ok_or_else(outside)?;
    if image.len() < end {
        image.resize(end, ERASED);
    }
    image.get_mut(start..end).ok_or_else(outside)?.copy_from_slice(data);
    Ok(())
}
