use super::{Label, State, decode, encode, is_startable, runs};
use ecam_model::checksum::{Checksum as _, Software};

#[test]
fn a_seal_has_the_bytes_of_the_documentation() {
    let label = Label::new(0x1_2344, 0x8899_AABB, [1, 2, 3]);
    let wanted = [
        0x4F, 0x48, 0x44, 0x31, 1, 0, 0, 0, 0x44, 0x23, 1, 0, 0xBB, 0xAA, 0x99, 0x88, 1, 2, 3, 0, 0x30, 0x01, 0x50,
        0x55,
    ];
    assert_eq!(label.map(|own| encode(own, &mut Software)), Some(wanted), "as it is stored");
    assert_eq!(decode(&wanted, &mut Software), label, "and back");
    for offset in 0..wanted.len() {
        let mut damaged = wanted;
        damaged.iter_mut().skip(offset).take(1).for_each(|byte| *byte ^= 0x20);
        assert_eq!(decode(&damaged, &mut Software), None, "byte {offset}");
    }
    for level in [0, 0xFF] {
        assert_eq!(decode(&[level; 24], &mut Software), None, "a flash that reads {level:#X}");
    }
}

#[test]
fn labels_have_a_length_that_fits() {
    for (length, is_valid) in
        [(0, false), (0x3FC, false), (0x400, true), (0x402, false), (0xC_0000, true), (0xC_0004, false)]
    {
        assert_eq!(Label::new(length, 0, [0; 3]).is_some(), is_valid, "{length:#X}");
    }
}

#[test]
fn a_firmware_knows_whether_it_is_in_the_place() {
    let bytes = [7; 0x404];
    let [own, other] =
        [&bytes[..0x400], &[8; 0x400]].map(|content| Label::new(0x400, Software.crc32(content), [1, 2, 3]));
    for (label, is_same) in [(own, true), (other, false)] {
        for state in [State::Confirmed, State::Fresh, State::Spent].map(|make| label.map_or(State::Empty, make)) {
            assert_eq!(runs(state, &bytes, &mut Software), is_same, "{state:?}");
        }
    }
    assert!(!runs(State::Empty, &bytes, &mut Software), "nothing is there");
    assert!(!runs(own.map_or(State::Empty, State::Fresh), &[7; 8], &mut Software), "a short memory");
}

#[test]
fn the_first_words_have_to_start_the_chip() {
    for (stack, entry, is_valid) in [
        (0x2002_0000_u32, 0x2400_0009_u32, true),
        (0x2400_0008, 0x2400_03FF, true),
        (0x2410_0000, 0x2400_0101, true),
        (0x2002_0008, 0x2400_0101, false),
        (0x2000_0000, 0x2400_0101, false),
        (0x2410_0008, 0x2400_0101, false),
        (0x3000_1000, 0x2400_0101, false),
        (0x2002_0004, 0x2400_0101, false),
        (0x2002_0000, 0x2400_0100, false),
        (0x2002_0000, 0x2400_0007, false),
        (0x2002_0000, 0x2400_0401, false),
        (0x2002_0000, 0x0800_0101, false),
        (u32::MAX, u32::MAX, false),
    ] {
        let words = [stack, entry].map(u32::to_le_bytes);
        assert_eq!(is_startable(words.as_flattened(), 0x400), is_valid, "{stack:#X} {entry:#X}");
    }
    assert!(!is_startable(&[], 0x400), "nothing");
}
