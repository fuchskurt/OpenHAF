use super::{Reader, SECTION_LENGTH, Section, decode, simulated};
use crate::{
    id::Id,
    page::Map,
    parameters::{Condition, Parameters},
    writer::tests::Memory,
};
use alloc::{vec, vec::Vec};
use ecam_model::checksum::Software;

/// Get parameters with some values.
fn some() -> Parameters {
    let mut parameters = Parameters::default();
    for (id, value) in [(Id::HARDNESS, 2), (Id::SCALE, 0x01_2345), (Id::IDENTITY[4], 0x3132_3334)] {
        assert_eq!(parameters.set(id, value), Ok(()), "{id:?}");
    }
    let _changes = parameters.take_changes();
    parameters
}

#[test]
fn all_pages_are_read_once() {
    let mut reader = Reader::default();
    let image = simulated(&some());
    let mut next = 0_u16;
    while let Some(Section { address, length }) = reader.section() {
        assert_eq!(address, next, "one after the other");
        assert!(usize::from(length) <= SECTION_LENGTH, "it fits the buffer");
        next = next.strict_add(length);
        reader.receive(image.get(address.into()..next.into()).unwrap_or_default(), &mut Software);
    }
    assert_eq!(next, 4_096, "the whole EEPROM");
    let before = reader.clone();
    reader.receive(&image, &mut Software);
    assert_eq!(reader, before, "there is nothing more to read");
    let (parameters, _) = reader.finish();
    assert_eq!(parameters.condition(), Condition::Complete, "all groups");
    assert_eq!((parameters.get(Id::HARDNESS), parameters.get(Id::SCALE)), (2, 0x01_2345), "with their values");
}

#[test]
fn each_page_may_be_damaged() {
    let whole = simulated(&some());
    for bit in (0..4_096_usize.strict_mul(8)).step_by(61) {
        let mut memory = Memory::new(Vec::from(whole));
        for byte in memory.bytes.iter_mut().skip(bit.strict_div(8)).take(1) {
            *byte ^= 1_u8.strict_shl(bit.strict_rem(8).saturating_cast());
        }
        let (mut parameters, map) = decode(&memory.bytes);
        assert_eq!(parameters.condition(), Condition::Complete, "bit {bit}: the other page has it");
        assert_eq!((parameters.get(Id::HARDNESS), parameters.get(Id::SCALE)), (2, 0x01_2345), "bit {bit}");
        memory.run(&mut parameters, map);
        assert!(memory.writes <= 1 && memory.is_twice(), "bit {bit}: it is repaired");
    }
}

#[test]
fn a_group_without_a_page_makes_it_incomplete() {
    for group in 0..42 {
        let mut memory = Memory::new(Vec::from(simulated(&some())));
        memory.lose(group);
        let (mut parameters, map) = decode(&memory.bytes);
        assert_eq!(parameters.condition(), Condition::Partial, "group {group}");
        assert_eq!(parameters.get(Id::HARDNESS), if group == 0 { 3 } else { 2 }, "group {group}: the default");
        memory.run(&mut parameters, map);
        assert_eq!(memory.writes, 0, "group {group}: nothing is written");
    }
}

#[test]
fn a_group_that_came_later_gets_its_pages() {
    let energy = Id::new(8_000);
    let mut older = some();
    assert_eq!(older.set(energy, 5), Ok(()), "a value of the group");
    let mut memory = Memory::new(Vec::from(simulated(&older)));
    memory.lose(42);
    let (mut parameters, map) = decode(&memory.bytes);
    assert_eq!((parameters.condition(), parameters.get(energy)), (Condition::Complete, 0), "it has its defaults");
    memory.run(&mut parameters, map);
    assert!(memory.writes == 2 && memory.is_twice(), "it is written");
    assert_eq!(decode(&memory.bytes).0.get(Id::HARDNESS), 2, "the others stay");
}

#[test]
fn an_early_end_is_not_complete() {
    let mut reader = Reader::default();
    assert_eq!(reader.finish(), (&mut Parameters::default(), &mut Map::default()), "nothing was read");
    reader.receive(simulated(&some()).get(..256).unwrap_or_default(), &mut Software);
    let (parameters, _) = reader.finish();
    assert_eq!((parameters.condition(), parameters.get(Id::HARDNESS)), (Condition::Partial, 2), "eight pages");
}

#[test]
fn a_foreign_eeprom_is_not_used() {
    // The original begins with its identification.
    let mut original = vec![0; 4_096];
    for (into, byte) in original.iter_mut().zip([0x13, 0xE0, 0xEC, 0x1F]) {
        *into = byte;
    }
    for image in [original, vec![0; 4_096], vec![0xFF; 4_096], Vec::new()] {
        let (mut parameters, map) = decode(&image);
        assert_eq!((&parameters, &map), (&Parameters::default(), &Map::default()), "defaults");
        let mut memory = Memory::new(image);
        memory.run(&mut parameters, map);
        assert_eq!(memory.writes, 0, "nothing is written");
    }
}

#[test]
fn an_unread_section_leaves_everything_alone() {
    let image = simulated(&some());
    let mut reader = Reader::default();
    while let Some(Section { address, length }) = reader.section() {
        let bytes = image.get(address.into()..address.strict_add(length).into()).unwrap_or_default();
        reader.receive(if address == 0xF00 { &[] } else { bytes }, &mut Software);
    }
    let (parameters, _) = reader.finish();
    assert_eq!(parameters.condition(), Condition::Partial, "it can have newer values");
    assert_eq!(parameters.get(Id::HARDNESS), 2, "the others count until then");
}
