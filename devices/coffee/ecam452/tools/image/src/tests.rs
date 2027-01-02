use crate::{
    browser,
    display,
    dump::{check, checksum},
    firmware::{image, place},
    programs::root,
    update::Update,
    vectors::{FLASH_SIZE, LOADER, RAM, ROOM},
};
use core::panic::AssertUnwindSafe;
use ecam_loader::{Cause, FIRMWARE, Loader, PAGE, PAGES, Port, Room, SEAL, checksum::Software};
use std::{fs, panic};

/// Time in ms after which a loader that still waits has found no firmware.
const LONG: u32 = 60_000;

/// End of a loader that has found no firmware.
struct Waits;

/// Line without a radio module, with its time in ms.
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
/// a radio module.
fn starts(flash: &[u8]) -> bool {
    let room = Fixed(flash.get(FIRMWARE..).unwrap_or_default());
    let run = || Loader { checksum: Software::default(), port: &mut Silence(0), room }.run(Cause::Reset);
    match panic::catch_unwind(AssertUnwindSafe(run)) {
        Ok(()) => true,
        Err(end) => {
            assert!(end.is::<Waits>(), "the loader fails");
            false
        },
    }
}

/// Write `bytes` at `place` of `dump`.
fn put(dump: &mut [u8], place: usize, bytes: [u8; 4]) {
    if let Some(words) = dump.get_mut(place..).and_then(|rest| rest.first_chunk_mut()) {
        *words = bytes;
    }
}

/// Make a dump that the check accepts.
fn valid() -> Vec<u8> {
    let mut dump = vec![0xFF; FLASH_SIZE];
    for (place, word) in [(0, 0x2000_1000_u32), (4, 0x0800_0101), (0x2000, 0x2000_2000), (0x2004, 0x0800_2101)] {
        put(&mut dump, place, word.to_le_bytes());
    }
    let sum = checksum(dump.get(0x2000..0x1_FFF8).unwrap_or_default());
    put(&mut dump, 0x1_FFF8, sum.to_le_bytes());
    dump
}

#[test]
fn zero_rotates_and_other_bytes_add() {
    assert_eq!(checksum(&[]), 0xA55A_55AA, "the start value");
    assert_eq!(checksum(&[0]), 0x4AB4_AB55, "a rotation");
    assert_eq!(checksum(&[0xFF, 0x01]), 0xA55A_56AA, "two sums");
}

#[test]
fn a_complete_dump_is_accepted() {
    assert!(check(&valid()).is_ok(), "as it was read");
}

#[test]
fn a_damaged_dump_is_rejected() {
    let dump = valid();
    assert!(check(dump.get(1..).unwrap_or_default()).is_err(), "too short");
    assert!(check(&vec![0xFF; FLASH_SIZE]).is_err(), "erased");
    for place in [0, 4, 0x2000, 0x2004, 0x1_0000, 0x1_FFF8] {
        let mut damaged = dump.clone();
        put(&mut damaged, place, [0x12, 0x34, 0x56, 0x78]);
        assert!(check(&damaged).is_err(), "damaged at {place:#X}");
    }
}

#[test]
fn a_segment_has_to_be_in_the_flash() {
    let mut flash = Vec::new();
    assert!(place(&mut flash, &LOADER, 0x0800_0004, &[1, 2]).is_ok(), "in the flash");
    assert_eq!(flash, [0xFF, 0xFF, 0xFF, 0xFF, 1, 2], "the gap is erased");
    assert!(place(&mut flash, &ROOM, 0x0800_0FFF, &[1]).is_err(), "in the loader");
    assert!(place(&mut flash, &ROOM, 0x0801_FFF7, &[1, 2]).is_err(), "in the seal");
    assert!(place(&mut flash, &ROOM, 0x2000_0000, &[1]).is_err(), "in the RAM");
    assert!(image(&[], &RAM, &ROOM).is_err(), "no file");
}

#[test]
fn the_stack_grows_down_and_the_reset_handler_follows_the_vectors() {
    let mut dump = valid();
    put(&mut dump, 0, 0x2000_0000_u32.to_le_bytes());
    assert!(check(&dump).is_err(), "no room below the stack pointer");
    put(&mut dump, 0, 0x2000_9000_u32.to_le_bytes());
    assert!(check(&dump).is_ok(), "top of RAM");
    put(&mut dump, 4, 0x0800_0005_u32.to_le_bytes());
    assert!(check(&dump).is_err(), "points into the reset vector");
}

#[test]
fn the_linker_and_the_loader_have_the_same_layout() {
    assert_eq!(LOADER, 0x0800_0000..0x0800_1000, "two pages");
    assert_eq!(ROOM.end.strict_add(8), 0x0802_0000, "the seal ends with the flash");
    assert_eq!(FIRMWARE.strict_add(PAGE.strict_mul(PAGES)), FLASH_SIZE, "whole pages");
    for (file, part) in [("boards/power/loader/memory.x", LOADER), ("boards/power/firmware/memory.x", ROOM)] {
        assert_eq!(memory(file, "FLASH"), Some([part.start, part.end.strict_sub(part.start)]), "{file}");
        assert_eq!(memory(file, "RAM"), Some([0x2000_0000, 0x9000]), "{file}");
    }
}

#[test]
fn the_loader_finds_its_firmware() {
    let program: Vec<u8> = (0..=250).cycle().take(9_001).collect();
    let update = Update::new(program.clone());
    let flash = update.as_ref().ok().and_then(|new| new.flash(&[7; 100]).ok()).unwrap_or_default();
    assert_eq!(flash.len(), FLASH_SIZE, "the whole flash");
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
        for place in
            [FIRMWARE, FIRMWARE.strict_add(length).strict_sub(1), FLASH_SIZE.strict_sub(1), FLASH_SIZE.strict_sub(5)]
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
fn the_linker_has_the_layout_of_the_display_board() {
    assert_eq!(display::LOADER, 0x0800_0000..0x0800_8000, "four sectors");
    assert_eq!(display::ROOM, 0x0800_8000..0x0801_FFF0, "up to the seal");
    for (file, part) in [
        ("boards/display/firmware/memory.x", display::PROGRAM),
        ("boards/display/loader/memory.x", display::LOADER),
        ("boards/display/start/memory.x", display::ROOM),
    ] {
        assert_eq!(memory(file, "FLASH"), Some([part.start, part.end.strict_sub(part.start)]), "{file}");
        assert_eq!(memory(file, "RAM"), Some([0x2000_0000, 0x2_0000]), "{file}");
    }
}

#[test]
fn a_firmware_is_packed_for_its_starter() {
    let mut seed = 1_u32;
    let mut noise = Vec::new();
    for _ in 0..40_000_u16 {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let [.., byte] = seed.to_le_bytes();
        noise.push(if seed.is_multiple_of(5) { byte } else { byte & 3 });
    }
    for length in [0, 1, 7, 4_096, 40_000] {
        let firmware = noise.get(..length).unwrap_or_default();
        let packed = display::pack(firmware).unwrap_or_default();
        assert!(!packed.is_empty() && packed.len() < length.strict_add(40), "{length}: {}", packed.len());
    }
}

#[test]
fn the_file_for_the_display_has_its_head() {
    let mut firmware: Vec<u8> = [0x2002_0000_u32, 0x0800_8101].into_iter().flat_map(u32::to_le_bytes).collect();
    assert!(display::file(firmware.clone()).is_err(), "too short");
    firmware.resize(0x1001, 7);
    let file = display::file(firmware.clone()).unwrap_or_default();
    assert_eq!(file.len(), 0x1020, "head and whole words");
    assert_eq!(file.first_chunk(), Some(b"ECDU"), "begin");
    assert_eq!(file.get(7..12), Some(&[0, 0x10, 0x10, 0, 0][..]), "a zero and the length");
    assert_eq!(file.get(16..0x1011), Some(&*firmware), "firmware");
    let mut foreign = firmware.clone();
    put(&mut foreign, 4, 0x2400_0101_u32.to_le_bytes());
    assert!(display::file(foreign).is_err(), "it does not run behind the loader");
    firmware.resize(0x1_7FF0, 7);
    assert!(display::file(firmware.clone()).is_ok(), "the longest one");
    firmware.push(7);
    assert!(display::file(firmware).is_err(), "too long");
}

#[test]
fn the_page_has_its_program_and_its_pictures() {
    for (bytes, text) in
        [(&b""[..], ""), (b"f", "Zg=="), (b"fo", "Zm8="), (b"foo", "Zm9v"), (b"\xFF\xFE\xFD\xFC", "//79/A==")]
    {
        assert_eq!(browser::base64(bytes), text, "{bytes:?}");
    }
    let page = browser::fill("a {{licences}} b {{program}} c {{pictures}} d", "own", b"foo", b"ECPUf");
    assert_eq!(page.unwrap_or_default(), "a own b Zm9v c RUNQVWY= d", "all");
    assert!(browser::fill("{{licences}} {{program}} {{pictures}}", "", b"foo", b"bar").is_err(), "no pictures");
    assert!(browser::fill("{{licences}} {{pictures}} {{program}}", "", b"foo", b"ECPU").is_err(), "another order");
    assert!(browser::fill("{{licences}} {{program}} {{pictures}}", "-->", b"foo", b"ECPU").is_err(), "no comment");
    let own = root().and_then(|folder| Ok(fs::read_to_string(folder.join("simulation/page.html"))?));
    assert!(own.is_ok_and(|text| browser::fill(&text, "", b"foo", b"ECPU").is_ok()), "the page of the device");
}

#[test]
fn a_page_does_not_tell_who_built_it() {
    for (home, is_told) in [("/home/some", true), ("/home/other", false), ("/", false), ("", false)] {
        let found = browser::check_paths(b"at /home/some/.rustup/library", home);
        assert_eq!(found.is_err(), is_told, "{home}");
    }
}
