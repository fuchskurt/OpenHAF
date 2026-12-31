use super::VALUES;
use crate::{
    check::Check,
    link::{Link, Turn},
    test_support::{Bench, frame},
};
use alloc::vec::Vec;
use ecam_model::{checksum::Software, time::Millis};
use ecam_settings::{id::Id, parameters::Parameters};

/// Send the request with `header` and `content` of the control board to a
/// machine.
fn ask(bench: &Bench, parameters: &mut Parameters, header: u8, content: &[u8]) -> Turn {
    let request = frame(0xF0, &[&[3], frame(header, content).bytes()].concat());
    Link::default().handle(Millis::START, Some(&request), &bench.machine(), parameters, &mut Software)
}

/// Get the bytes of the answer to a request, nothing without one.
fn bytes(bench: &Bench, parameters: &mut Parameters, header: u8, content: &[u8]) -> Vec<u8> {
    inner(&ask(bench, parameters, header, content))
}

/// Get the bytes of the answer inside of the reply of `turn`.
fn inner(turn: &Turn) -> Vec<u8> {
    let content = turn.reply.content(Check::Crc, &mut Software).unwrap_or_default();
    let inside = content.split_first_chunk().filter(|&(head, _): &(&[u8; 3], _)| head.last() == Some(&3));
    inside.map_or_default(|(_, bytes)| bytes.to_vec())
}

#[test]
fn reads_are_those_of_the_original() {
    let bench = Bench::default();
    let mut parameters = Parameters::default();
    let one = bytes(&bench, &mut parameters, 0x0D, &[0x95, 0x0F, 0, 50, 1]);
    assert_eq!(one, [0xD0, 0x0B, 0x95, 0x0F, 0, 0x32, 0, 0, 0, 3, 0xF8, 0x96], "the hardness");
    let many = bytes(&bench, &mut parameters, 0x0D, &[0xA1, 0x0F, 0, 50, 255]);
    assert_eq!(many.len(), usize::from(VALUES).strict_mul(4).strict_add(8), "only as many as fit");
    assert_eq!(many.get(1), Some(&143), "with their length");
    let last = bytes(&bench, &mut parameters, 0x0D, &[0x95, 0x0F, 0xFF, 0xFF, 2]);
    assert_eq!(last.get(6..14), Some(&[0; 8][..]), "there is nothing behind the last identifier");
    let none = bytes(&bench, &mut parameters, 0x0D, &[0x95, 0x0F, 0, 50, 0]);
    assert_eq!(none.len(), 8, "no value is possible");
    assert!(bytes(&bench, &mut parameters, 0x0D, &[0x95, 0x0F, 0, 50]).is_empty(), "without a number");
}

#[test]
fn a_write_is_answered_like_the_original() {
    let bench = Bench::default();
    let mut parameters = Parameters::default();
    let written = ask(&bench, &mut parameters, 0x0D, &[0x90, 0x0F, 0, 0x32, 0, 0, 0, 2]);
    let expected = [0xD0, 8, 0x90, 0x0F, 0, 0x32, 0, 0xC5, 0xCD];
    assert_eq!(inner(&written), expected, "it is stored");
    assert!(written.is_changed, "the settings have changed");
    let refused = ask(&bench, &mut parameters, 0x0D, &[0x90, 0x0F, 0, 0x32, 0, 0, 0, 4]);
    assert_eq!(inner(&refused).get(6), Some(&1), "it is refused");
    assert!(!refused.is_changed, "nothing has changed");
    assert_eq!(parameters.get(Id::HARDNESS), 2, "the first value stays");
}

#[test]
fn only_one_header_cannot_give_the_permission() {
    let bench = Bench::default();
    for header in [0x0D, 0x0A, 0xB0] {
        let is_masked = header == 0x0D;
        let mut parameters = Parameters::default();
        let response = ask(&bench, &mut parameters, header, &[0x90, 0x0F, 0, 45, 0, 0, 0, 3]);
        let byte = inner(&response).get(6).copied();
        assert_eq!(byte, Some(is_masked.into()), "{header:#X}: the answer");
        assert_eq!(parameters.get(Id::RADIO), if is_masked { 1 } else { 3 }, "{header:#X}: what is stored");
        assert_eq!(parameters.set(Id::RADIO, 2), Ok(()), "the permission");
        let kept = ask(&bench, &mut parameters, header, &[0x90, 0x0F, 0, 45, 0, 0, 0, 3]);
        assert_eq!(inner(&kept).get(6), Some(&0), "{header:#X}: stored");
        assert_eq!(parameters.get(Id::RADIO), 3, "{header:#X}: it may keep it");
    }
}

#[test]
fn answers_fit_their_frames() {
    let mut parameters = Parameters::default();
    for opcode in 0..=u8::MAX {
        for header in [0x0A, 0x0D, 0xB0, 0xC0] {
            for subcode in [0x0F, 0x1F, 0xBF, 0xF0] {
                let mut content = Vec::from([opcode, subcode]);
                content.resize(100, 0xFF);
                let reply = ask(&Bench::default(), &mut parameters, header, &content).reply;
                let is_valid = reply.content(Check::Crc, &mut Software).is_some();
                assert!(is_valid, "{header:#X} {opcode:#X} {subcode:#X}: {reply:?}");
            }
        }
    }
}
