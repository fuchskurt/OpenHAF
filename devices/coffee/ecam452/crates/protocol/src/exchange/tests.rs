use super::{Exchange, Outcome};
use crate::{
    frame::{Frame, LONGEST},
    test_support::frame,
};

/// Clock `request` and then zeros through an exchange with `reply`, and get the
/// number of bytes and the received frame.
fn clock(reply: &Frame, request: &[u8]) -> (usize, Frame) {
    let mut exchange = Exchange::new(reply);
    let mut bytes = request.iter().copied().chain([0; 200]);
    assert_eq!(bytes.next().map(|byte| exchange.receive(byte)), Some(Outcome::Continue), "the header");
    let Some(Outcome::Rest(count)) = bytes.next().map(|byte| exchange.receive(byte)) else {
        return (0, Frame::empty());
    };
    (count.strict_add(2), exchange.finish(bytes.take(count)))
}

#[test]
fn a_longer_reply_extends_the_exchange() {
    let poll = frame(0xF0, &[0, 0]);
    let reply = frame(0xF0, &[1; 14]);
    let expected = (reply.bytes().len(), poll.clone());
    assert_eq!(clock(&reply, poll.bytes()), expected, "the filling is no part of the request");
}

#[test]
fn a_longer_request_is_whole() {
    let request = frame(0xF0, &[2; 20]);
    let reply = frame(0xF0, &[0, 0]);
    assert_eq!(clock(&reply, request.bytes()), (request.bytes().len(), request.clone()), "all of its bytes");
}

#[test]
fn a_wrong_start_is_rejected() {
    let reply = frame(0xF0, &[0, 0]);
    for (first, reason) in [(0x0F, "no header"), (0, "a zero")] {
        assert_eq!(Exchange::new(&reply).receive(first), Outcome::Reject, "{reason}");
    }
    for (second, reason) in [(4, "too short"), (0, "without content"), (150, "too long"), (0xFF, "far too long")] {
        let mut exchange = Exchange::new(&reply);
        assert_eq!(exchange.receive(0xF0), Outcome::Continue, "the header");
        assert_eq!(exchange.receive(second), Outcome::Reject, "{reason}");
    }
}

#[test]
fn the_longest_request_fits() {
    let (count, request) = clock(&Frame::empty(), &[[0xF0, 149].as_slice(), &[0xF0; 398]].concat());
    assert_eq!((count, request.bytes().len()), (LONGEST, LONGEST), "it ends after its length");
}

#[test]
fn only_two_bytes_tell_the_length() {
    let mut exchange = Exchange::new(&Frame::empty());
    assert_eq!([0xF0, 5, 0].map(|byte| exchange.receive(byte)), [Outcome::Continue, Outcome::Rest(4), Outcome::Reject]);
}

#[test]
fn bytes_that_are_missing_make_a_short_frame() {
    let mut exchange = Exchange::new(&Frame::empty());
    assert_eq!([0xF0, 5].map(|byte| exchange.receive(byte)), [Outcome::Continue, Outcome::Rest(4)], "four follow");
    assert_eq!(exchange.finish([0]).bytes(), [0xF0, 5, 0], "its check value cannot be right");
}
