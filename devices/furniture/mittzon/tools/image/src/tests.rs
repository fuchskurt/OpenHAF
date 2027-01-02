use crate::{
    firmware::{image, is_shared, place},
    programs::root,
    update::Update,
    vectors::{CORE, FLASH, LOADER, MEMORY, ROOM, SIZE, check},
};
use core::panic::AssertUnwindSafe;
use mittzon_loader::{FIRMWARE, Loader, MEMORY_U32, PAGE, PAGES, Port, RECORDS, Room, SEAL};
use mittzon_model::checksum::Software;
use std::{fs, panic};

/// Time in ms after which a loader that still waits has found no firmware.
const LONG: u32 = 60_000;

/// End of a loader that has found no firmware.
struct Waits;

/// Line without a remote control, with its time in ms.
struct Silence(u32);

impl Port for &mut Silence {
    #[inline]
    fn now(&mut self) -> u32 { self.0 }

    #[inline]
    fn receive(&mut self, until: u32) -> Option<u8> {
        if self.0 >= LONG {
            panic::resume_unwind(Box::new(Waits));
        }
        self.0 = until;
        None
    }

    #[inline]
    fn send(&mut self, _bytes: &[u8]) {}
}

/// Room for the firmware that nothing changes.
struct Fixed<'content>(&'content [u8]);

impl Room for Fixed<'_> {
    #[inline]
    fn content(&self) -> &[u8] { self.0 }

    #[inline]
    fn erase(&mut self, _page: usize) {}

    #[inline]
    fn is_sound(&mut self) -> bool { true }

    #[inline]
    fn is_startable(&self, _length: usize) -> bool { true }

    #[inline]
    fn program(&mut self, _offset: usize, _bytes: [u8; 8]) {}
}

/// Check an image of 72 bytes with this stack pointer, reset vector and last
/// vector.
fn accepts(stack: u32, reset: u32, last: u32) -> bool {
    let mut bytes = [0; 72];
    for (word, value) in bytes.as_chunks_mut().0.iter_mut().zip([stack, reset]) {
        *word = value.to_le_bytes();
    }
    if let Some(word) = bytes.get_mut(60..CORE) {
        word.copy_from_slice(&last.to_le_bytes());
    }
    check(&bytes, &(FLASH..FLASH.strict_add(72)), CORE).is_ok()
}

/// Get the origin and the length of a memory in a file for the linker.
fn memory(file: &str, name: &str) -> Option<[u32; 2]> {
    let text = fs::read_to_string(root().ok()?.join(file)).ok()?;
    let line = text.lines().find_map(|line| line.trim_start().strip_prefix(name))?;
    let (origin, length) = line.split_once("ORIGIN = 0x")?.1.split_once(", LENGTH = ")?;
    let (kibibytes, less) = length.split_once('K')?;
    let seal = less.trim().strip_prefix('-').map_or(Some(0), |bytes| bytes.trim().parse().ok())?;
    let size = kibibytes.parse::<u32>().ok()?.strict_mul(0x400).strict_sub(seal);
    Some([u32::from_str_radix(origin, 16).ok()?, size])
}

/// Whether the loader starts the firmware in this content of the flash without
/// a remote control.
fn starts(flash: &[u8]) -> bool {
    let room = Fixed(flash.get(FIRMWARE..).unwrap_or_default());
    let run = || Loader { checksum: Software::default(), port: &mut Silence(0), room }.run();
    match panic::catch_unwind(AssertUnwindSafe(run)) {
        Ok(()) => true,
        Err(end) => {
            assert!(end.is::<Waits>(), "the loader fails");
            false
        },
    }
}

#[test]
fn a_segment_has_to_be_in_its_part() {
    let mut flash = Vec::new();
    assert!(place(&mut flash, &LOADER, 0x0800_0004, &[1, 2]).is_ok(), "in the flash");
    assert_eq!(flash, [0xFF, 0xFF, 0xFF, 0xFF, 1, 2], "the gap is erased");
    assert!(place(&mut flash, &ROOM, ROOM.start.strict_sub(1), &[1]).is_err(), "in the loader");
    assert!(place(&mut flash, &ROOM, ROOM.end.strict_sub(1), &[1, 2]).is_err(), "in the seal");
    assert!(place(&mut flash, &ROOM, 0x2000_0000, &[1]).is_err(), "in the RAM");
    assert!(image(&[], &ROOM).is_err(), "no file");
    assert!(!is_shared(&[0..4, 8..12], &(4..8)), "between two segments");
    assert!(is_shared(&[0..4, 8..12], &(3..5)), "the last byte of a segment");
    assert!(is_shared(&[0..4, 8..12], &(6..9)), "the first byte of a segment");
}

#[test]
fn the_linker_and_the_loader_have_the_same_layout() {
    assert_eq!(u32::try_from(SEAL).ok(), Some(ROOM.end.strict_sub(ROOM.start)), "up to the seal");
    let records = u32::try_from(RECORDS).ok().map(|offset| MEMORY_U32.strict_add(offset));
    assert_eq!(LOADER, 0x0800_0000..0x0800_1000, "two pages");
    assert_eq!(ROOM.end.strict_add(8), 0x0801_E800, "the seal ends before the records");
    assert_eq!(Some(ROOM.end.strict_add(8)), records, "the seal ends before the records");
    assert_eq!(PAGE.strict_mul(PAGES), RECORDS.strict_sub(FIRMWARE), "whole pages");
    let loader = memory("boards/controller/loader/memory.x", "FLASH");
    assert_eq!(loader, Some([LOADER.start, LOADER.end.strict_sub(LOADER.start)]), "the loader");
    let firmware = memory("boards/controller/firmware/memory.x", "FLASH");
    assert_eq!(firmware, Some([ROOM.start, ROOM.end.strict_sub(ROOM.start)]), "the firmware");
    for file in ["boards/controller/loader/memory.x", "boards/controller/firmware/memory.x"] {
        assert_eq!(memory(file, "RAM"), Some([MEMORY, SIZE]), "{file}");
    }
}

#[test]
fn the_loader_finds_its_firmware() {
    let program: Vec<u8> = (0..=250).cycle().take(9_001).collect();
    let update = Update::new(program.clone());
    let flash = update.as_ref().ok().and_then(|new| new.flash(&[7; 100]).ok()).unwrap_or_default();
    assert_eq!(flash.len(), RECORDS, "up to the records");
    assert_eq!(flash.get(FIRMWARE..).and_then(|room| room.get(..9_001)), Some(&*program), "behind the loader");
    let seal = flash.get(FIRMWARE.strict_add(SEAL)..);
    assert_eq!(seal.and_then(|bytes| bytes.first_chunk()), Some(&9_008_u32.to_le_bytes()), "whole double words");
    let file = update.as_ref().ok().and_then(|new| new.file().ok()).unwrap_or_default();
    assert_eq!(file.get(8..16), seal, "the same seal");
    assert_eq!(file.len(), 9_024, "head and firmware");
    assert!(Update::new(vec![0; SEAL.strict_add(1)]).is_err(), "too long");
    assert!(update.is_ok_and(|new| new.flash(&[0; 0x1001]).is_err()), "the loader is too long");
}

#[test]
fn the_loader_starts_the_firmware_of_the_tool() {
    for length in [64, 9_001, SEAL.strict_sub(8), SEAL] {
        let program: Vec<u8> = (0..=250).cycle().take(length).collect();
        let flash = Update::new(program).and_then(|new| new.flash(&[7; 100])).unwrap_or_default();
        assert!(starts(&flash), "{length} bytes");
        for place in [FIRMWARE, FIRMWARE.strict_add(length).strict_sub(1), RECORDS.strict_sub(1), RECORDS.strict_sub(5)]
        {
            let mut damaged = flash.clone();
            if let Some(byte) = damaged.get_mut(place) {
                *byte ^= 1;
            }
            assert_ne!(damaged, flash, "{place:#X} is in the flash");
            assert!(!starts(&damaged), "{length} bytes with another bit at {place:#X}");
        }
    }
}

#[test]
fn the_vectors_have_to_be_plausible() {
    assert!(accepts(0x2000_9000, 0x0800_0041, 0), "top of the RAM and the first instruction");
    assert!(accepts(0x2000_9000, 0x0800_0047, 0x0800_0041), "the last instruction and a handler");
    assert!(!accepts(0x2000_0000, 0x0800_0041, 0), "no room below the stack pointer");
    assert!(!accepts(0x2000_9008, 0x0800_0041, 0), "behind the RAM");
    assert!(!accepts(0x2000_0104, 0x0800_0041, 0), "not aligned");
    assert!(!accepts(0x2000_9000, 0x0800_003D, 0), "points into the vectors");
    assert!(!accepts(0x2000_9000, 0x0800_0040, 0), "no Thumb code");
    assert!(!accepts(0x2000_9000, 0x0800_0049, 0), "behind the image");
    assert!(!accepts(0x2000_9000, 0x0800_0041, 0x0800_0009), "a handler in the vectors");
    assert!(!accepts(0x2000_9000, 0x0800_0041, 0x0800_0042), "a handler without Thumb code");
    assert!(!accepts(0x2000_9000, 0x0800_0041, 0x1FFF_0001), "a handler in the ROM");
    let image = [0; 72];
    assert!(check(&image, &(FLASH..FLASH.strict_add(72)), 60).is_err(), "less than the vectors of the core");
    assert!(check(&image, &(FLASH..FLASH.strict_add(72)), 76).is_err(), "longer than the image");
    assert!(check(&image, &(FLASH..FLASH.strict_add(72)), 66).is_err(), "half a vector");
}
