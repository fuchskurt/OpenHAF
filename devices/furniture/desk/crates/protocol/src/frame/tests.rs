use super::{Bytes, FRAME, LONGEST, Packet, Parser, Received};
use deskshift_model::checksum::Software;

/// Create a packet with `content`.
fn packet(content: &[u8]) -> Packet {
    let mut bytes = Bytes::new();
    assert!(bytes.append(content).is_some(), "it finds room");
    Packet { content: bytes, kind: 0x10, tag: 0 }
}

/// Get the frame of `packet`.
fn frame(sent: &Packet) -> Bytes<FRAME> { sent.to_frame(&mut Software::default()).unwrap_or_default() }

/// Get the last packet in `bytes`.
fn last(parser: &mut Parser, bytes: &[u8]) -> Option<Packet> {
    bytes
        .iter()
        .filter_map(|&byte| match parser.receive(byte, &mut Software::default()) {
            Received::Packet(packet) => Some(packet),
            Received::Damaged | Received::Nothing => None,
        })
        .last()
}

#[test]
fn what_is_sent_arrives() {
    for length in 0..=LONGEST {
        for value in [0, 1, 0x10, 0xFF] {
            let sent = packet([value; LONGEST].get(..length).unwrap_or_default());
            let bytes = frame(&sent);
            assert_eq!(bytes.as_slice().split(|&byte| byte == 0).count(), 3, "zeros only at the ends");
            assert_eq!(last(&mut Parser::default(), bytes.as_slice()), Some(sent), "{length} times {value}");
        }
    }
}

#[test]
fn a_changed_bit_is_noticed() {
    let sent = packet(&[0, 1, 2, 0, 0, 0xFF]);
    let whole = frame(&sent);
    for place in 1..whole.as_slice().len().strict_sub(1) {
        for bit in 0..8 {
            let mut damaged = whole;
            if let Some(byte) = damaged.bytes.get_mut(place) {
                *byte ^= 1_u8.strict_shl(bit);
            }
            assert_eq!(last(&mut Parser::default(), damaged.as_slice()), None, "bit {bit} of byte {place}");
        }
    }
}

#[test]
fn a_frame_behind_noise_arrives() {
    let sent = packet(&[3, 0, 4]);
    for noise in [&[][..], &[0], &[5, 5], &[0, 0, 9], &[0, 0xFF, 1], &[0x55; 200]] {
        let mut parser = Parser::default();
        assert_eq!(last(&mut parser, noise), None, "noise");
        assert_eq!(last(&mut parser, frame(&sent).as_slice()), Some(sent), "behind {noise:?}");
    }
}

#[test]
fn a_broken_off_frame_does_not_spoil_the_next_one() {
    let sent = packet(&[3, 0, 4]);
    let bytes = frame(&sent);
    for length in 0..bytes.as_slice().len() {
        let mut parser = Parser::default();
        let part = bytes.as_slice().get(..length).unwrap_or_default();
        assert_eq!(last(&mut parser, part), None, "{length} bytes");
        assert_eq!(last(&mut parser, bytes.as_slice()), Some(sent), "the next one after {length} bytes");
    }
}

#[test]
fn a_reset_waits_for_the_next_frame() {
    let bytes = frame(&packet(&[1]));
    let (first, second) = bytes.as_slice().split_at(4);
    let mut parser = Parser::default();
    assert_eq!(last(&mut parser, first), None, "a part");
    parser.reset();
    assert_eq!(last(&mut parser, second), None, "the rest is ignored");
    assert_eq!(last(&mut parser, bytes.as_slice()), Some(packet(&[1])), "the next one arrives");
}

#[test]
fn damaged_frames_are_told() {
    let bytes = frame(&packet(&[1, 2, 3]));
    let count = |line: &[u8]| {
        let mut parser = Parser::default();
        line.iter().filter(|&&byte| parser.receive(byte, &mut Software::default()) == Received::Damaged).count()
    };
    assert_eq!(count(bytes.as_slice()), 0, "a whole one");
    assert_eq!(count(&[9, 9, 0, 0, 0]), 0, "noise before the first zero");
    assert_eq!(count(&[0, 9, 9, 0, 0]), 1, "a broken one");
}
