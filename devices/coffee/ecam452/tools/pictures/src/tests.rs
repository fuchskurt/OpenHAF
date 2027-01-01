#![expect(clippy::expect_used, reason = "a test ends with the first fault")]

use crate::{file::File, flash::Flash, part, part::Source};
use ecam_model::checksum::Software;
use ecam_pictures::{
    index::{Entry, Format, Index},
    part::{Family, Part},
    sector::LENGTH,
};
use png::{BitDepth, ColorType, Encoder};

/// Make a part with `length` bytes of this value.
fn plain(number: u16, length: usize, value: u8) -> Source {
    Source::plain(Part::new(number), Format::Table, vec![value; length])
}

/// Get the entry of a part.
fn entry(flash: &[u8], number: u16) -> Option<Entry> {
    Index::read(flash.first_chunk()?, &mut Software)?.find(Part::new(number))
}

/// Make the file of a picture with two colours or with coverage.
fn png(text: &str, colour: ColorType, size: [u32; 2], points: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let [width, height] = size;
    let mut encoder = Encoder::new(&mut bytes, width, height);
    encoder.set_color(colour);
    encoder.set_depth(BitDepth::Eight);
    if colour == ColorType::Indexed {
        encoder.set_palette(vec![1, 2, 3, 4, 5, 6]);
        encoder.set_trns(vec![0]);
    }
    encoder.add_text_chunk("part".to_owned(), text.to_owned()).expect("a text");
    encoder.write_header().expect("a head").write_image_data(points).expect("the points");
    bytes
}

#[test]
fn a_picture_is_turned_by_columns() {
    let bytes = png("colours 2 -3 40", ColorType::Indexed, [2, 4], &[0, 1, 1, 1, 0, 0, 1, 0]);
    let own = part::picture(Part::new(0x4000), &bytes).expect("a right picture");
    assert_eq!((own.size, own.count, own.place, own.colours), ([2, 2], 2, [-3, 40], 2), "its head");
    assert_eq!(own.bytes, [3, 2, 1, 0, 6, 5, 4, 255, 1, 1, 0, 1, 0, 0, 0, 1], "the right column first");
}

#[test]
fn a_mask_has_two_points_in_a_byte() {
    let bytes = png("mask 1 0 0", ColorType::Grayscale, [2, 3], &[0x10, 0x40, 0x20, 0x50, 0x30, 0x60]);
    let own = part::picture(Part::new(0x5000), &bytes).expect("a right mask");
    assert_eq!(own.bytes, [0x54, 0x06, 0x21, 0x03], "the first point in the low bits, whole bytes for a column");
}

#[test]
fn a_wrong_picture_is_refused() {
    for (text, colour, points) in [
        ("colours 1 0 0", ColorType::Grayscale, [0, 0, 0, 0]),
        ("colours 1 0 0", ColorType::Indexed, [0, 0, 0, 2]),
        ("colours 3 0 0", ColorType::Indexed, [0, 0, 0, 0]),
        ("colours 0 0 0", ColorType::Indexed, [0, 0, 0, 0]),
        ("colours 1 0", ColorType::Indexed, [0, 0, 0, 0]),
        ("film 1 0 0", ColorType::Indexed, [0, 0, 0, 0]),
    ] {
        let bytes = png(text, colour, [2, 2], &points);
        assert!(part::picture(Part::new(0x4000), &bytes).is_err(), "{text} {colour:?} {points:?}");
    }
}

#[test]
fn a_part_keeps_its_place_until_it_gets_longer() {
    let long = LENGTH.strict_mul(2);
    let first = Flash::new(vec![plain(1, long, 1), plain(2, 10, 2), plain(3, long, 3)], [1, 0, 0], None)
        .expect("a right flash");
    let parts = vec![plain(1, LENGTH, 1), plain(2, 20, 2), plain(3, long.strict_add(1), 3), plain(4, 10, 4)];
    let next = Flash::new(parts, [1, 0, 1], Some(first.bytes())).expect("a right flash");
    let place = |flash: &Flash, number| entry(flash.bytes(), number).map(|own| own.place);
    assert_eq!(place(&first, 1), place(&next, 1), "a shorter one");
    assert_eq!(place(&first, 2), place(&next, 2), "one in the same sector");
    assert_ne!(place(&first, 3), place(&next, 3), "a longer one");
    assert!(place(&next, 4).is_some(), "a new one");
    let mut places: Vec<_> = (1..5).filter_map(|number| place(&next, number)).collect();
    places.sort_unstable();
    places.dedup();
    assert_eq!(places.len(), 4, "each has its own place");
}

#[test]
fn a_file_gives_its_flash_again() {
    let noise = (0..9_000_u32).map(|one| one.wrapping_mul(2_654_435_761).to_be_bytes()[0]).collect();
    let parts = vec![Source { bytes: noise, ..plain(1, 0, 0) }, plain(2, 5_000, 7)];
    let flash = Flash::new(parts, [1, 2, 3], None).expect("a right flash");
    let file = File::new(&flash).expect("whole sectors");
    let bytes = file.to_bytes([1, 2, 3]).expect("a small file");
    assert_eq!(bytes.get(..8), Some(&b"ECPU\x01\x02\x03\x00"[..]), "its begin");
    let again = File::read(&bytes).expect("the same file");
    assert_eq!(again.flash(), flash.bytes(), "the content");
    assert_eq!((again.changes(Some(&file)), file.changes(None)), (0, file.sectors()), "what has changed");
    for place in [0, 9, 13, 20, bytes.len().strict_sub(1)] {
        let mut damaged = bytes.clone();
        damaged.iter_mut().skip(place).take(1).for_each(|byte| *byte ^= 1);
        assert!(File::read(&damaged).is_err(), "byte {place}");
    }
}

#[test]
fn the_parts_of_this_repository_are_right() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pictures/parts");
    let (parts, missing) = part::all(folder.as_ref()).expect("right files");
    assert_eq!(missing, Vec::<String>::new(), "no part is missing");
    assert!(Part::named(Family::Key, "start").is_some_and(|key| parts.iter().any(|own| own.part == key)), "a key");
    assert!(Flash::new(parts, [1, 0, 0], None).is_ok(), "they fit into the flash");
}
