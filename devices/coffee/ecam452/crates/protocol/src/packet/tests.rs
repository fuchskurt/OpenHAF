use super::{Damaged, LONGEST, Packet, Parser, WIRE};
use alloc::{vec, vec::Vec};
use ecam_model::checksum::Software;

/// Get the packets in `bytes`.
fn feed(parser: &mut Parser, bytes: &[u8]) -> Vec<Packet> {
    bytes.iter().filter_map(|&byte| parser.receive(byte, &mut Software).ok().flatten()).collect()
}

/// Get a packet with `content`.
fn packet_of(kind: u8, tag: u8, content: &[u8]) -> Packet {
    let mut packet = Packet::new(kind, tag);
    packet.add(content);
    packet
}

/// Get the bytes of `packet` at the port.
fn wire(packet: &Packet) -> Vec<u8> { packet.to_wire(&mut Software).map_or_default(|bytes| bytes.as_slice().to_vec()) }

#[test]
fn packets_come_back() {
    for content in [&[][..], &[0], &[0, 0, 0], &[1, 0, 2], &[7; LONGEST], &[0; LONGEST]] {
        let packet = packet_of(3, 200, content);
        let bytes = wire(&packet);
        assert!(bytes.len() <= WIRE, "{} bytes fit", bytes.len());
        assert_eq!(bytes.split(|&byte| byte == 0).count(), 3, "zeros only at both ends");
        assert_eq!(feed(&mut Parser::default(), &bytes), vec![packet], "{content:?}");
    }
}

#[test]
fn the_bytes_of_a_packet_are_fixed() {
    let hello = packet_of(1, 0, &[1, 2, 0]);
    assert_eq!(wire(&hello), [0, 2, 1, 3, 1, 2, 5, 0x99, 0xEE, 0x37, 0xAF, 0], "with their check value");
}

#[test]
fn a_content_that_is_too_long_is_left_out() {
    assert_eq!(packet_of(1, 1, &[1; LONGEST.strict_add(1)]), Packet::new(1, 1), "as a whole");
}

#[test]
fn damaged_bytes_give_no_packet() {
    let packet = packet_of(4, 9, &[1, 0, 3]);
    let bytes = wire(&packet);
    for place in 1..bytes.len().strict_sub(1) {
        for bit in 0..8_u32 {
            let mut damaged = bytes.clone();
            if let Some(byte) = damaged.get_mut(place) {
                *byte ^= 1_u8.strict_shl(bit);
            }
            let mut parser = Parser::default();
            assert_eq!(feed(&mut parser, &damaged), Vec::new(), "bit {bit} of byte {place}");
            assert_eq!(feed(&mut parser, &bytes), vec![packet], "the next one is right");
        }
    }
}

#[test]
fn noise_and_lost_ends_cost_one_packet() {
    let packet = packet_of(4, 9, &[1, 2]);
    let bytes = wire(&packet);
    let mut parser = Parser::default();
    assert_eq!(
        feed(&mut parser, &[0x48, 0, 0x5A, 0xA5, 0x77, 0x4D, 0x0C, 0x99]),
        Vec::new(),
        "a request for the loader"
    );
    assert_eq!(feed(&mut parser, &bytes), vec![packet], "the packet behind it");
    assert_eq!(feed(&mut parser, &[1; 1_000]), Vec::new(), "noise without an end");
    assert_eq!(feed(&mut parser, &bytes), vec![packet], "the packet behind it");
    assert_eq!(feed(&mut parser, bytes.get(..5).unwrap_or_default()), Vec::new(), "a part");
    parser.reset();
    assert_eq!(feed(&mut parser, &bytes), vec![packet], "after a line error");
}

#[test]
fn each_damaged_packet_counts_once() {
    let bytes = wire(&packet_of(4, 9, &[1, 2]));
    let count = |parser: &mut Parser, list: &[u8]| {
        list.iter().filter(|&&byte| parser.receive(byte, &mut Software) == Err(Damaged)).count()
    };
    let mut parser = Parser::default();
    assert_eq!(count(&mut parser, &[7, 8, 0, 0, 0]), 0, "nothing has begun before the first zero");
    assert_eq!(count(&mut parser, &bytes), 0, "a whole one");
    let mut damaged = bytes;
    damaged.iter_mut().skip(3).take(1).for_each(|byte| *byte ^= 1);
    assert_eq!(count(&mut parser, &damaged), 1, "one of them");
    assert_eq!(count(&mut parser, &[1; 1_000]), 1, "one that is too long");
}
