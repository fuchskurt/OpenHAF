use super::{Counter, Window, Windows};
use deskshift_model::units::{Level, Steps};

/// Windows of the four states, with 8 bits.
const WINDOWS: Windows = Windows([window(193, 220), window(245, 255), window(160, 189), window(87, 145)]);

/// Voltages in the middle of the states, with 8 bits.
const MIDDLES: [u8; 4] = [206, 250, 175, 116];

/// Get the window between two thresholds with 8 bits, both included.
const fn window(from: u8, to: u8) -> Window {
    Window { from: Level::from_byte(from), to: Level::new(Level::from_byte(to).get().strict_add(15)) }
}

/// Take `frames` with one voltage.
fn hold(counter: &mut Counter, byte: u8, frames: u8) {
    for _ in 0..frames {
        counter.count(&WINDOWS, [Level::from_byte(byte); 4].into_iter());
    }
}

/// Create a counter in the first state.
fn ready() -> Counter {
    let mut counter = Counter::default();
    hold(&mut counter, 206, 2);
    assert!(counter.is_ready(), "a state");
    counter
}

#[test]
fn both_directions_are_counted() {
    let mut counter = ready();
    for state in MIDDLES.into_iter().cycle().skip(1).take(40) {
        hold(&mut counter, state, 2);
    }
    assert_eq!(counter.position(), Steps::new(40), "up");
    for state in MIDDLES.into_iter().rev().cycle().take(41) {
        hold(&mut counter, state, 2);
    }
    assert_eq!((counter.position(), counter.skips()), (Steps::new(-1), 0), "down");
}

#[test]
fn each_window_has_both_ends() {
    for (inside, outside) in
        [([193, 220], [192, 221]), ([245, 255], [244, 244]), ([160, 189], [159, 190]), ([87, 145], [86, 146])]
    {
        for byte in inside {
            assert!(WINDOWS.phase(Level::from_byte(byte)).is_some(), "{byte} is a state");
        }
        for byte in outside {
            assert!(WINDOWS.phase(Level::from_byte(byte)).is_none(), "{byte} is none");
        }
    }
    assert!(WINDOWS.phase(Level::new(4_095)).is_some(), "full scale");
}

#[test]
fn a_flank_is_no_state() {
    let mut counter = ready();
    // From the second to the third state the voltage passes the first one.
    hold(&mut counter, 250, 2);
    let flank = [250, 225, 205, 185].map(Level::from_byte);
    counter.count(&WINDOWS, flank.into_iter());
    assert_eq!(counter.position(), Steps::new(1), "nothing yet");
    hold(&mut counter, 175, 2);
    assert_eq!((counter.position(), counter.skips()), (Steps::new(2), 0), "one step");
}

#[test]
fn wrong_readings_change_nothing() {
    let mut counter = ready();
    for wrong in [250, 206, 116, 206, 175, 206] {
        counter.count(&WINDOWS, [206, wrong, wrong, wrong].map(Level::from_byte).into_iter());
        counter.count(&WINDOWS, [206, 20, 206, 20].map(Level::from_byte).into_iter());
    }
    assert_eq!((counter.position(), counter.skips(), counter.blind()), (Steps::REFERENCE, 0, 0), "no step");
}

#[test]
fn a_short_state_is_seen() {
    let mut counter = ready();
    let readings = [206, 250, 230, 250, 250, 250, 175, 175].map(Level::from_byte);
    for frame in readings.as_chunks::<4>().0 {
        counter.count(&WINDOWS, frame.iter().copied());
    }
    assert_eq!((counter.position(), counter.skips()), (Steps::new(1), 0), "over the end of a frame");
}

#[test]
fn a_new_position_keeps_the_way() {
    let mut counter = ready();
    counter.set(Steps::new(500));
    hold(&mut counter, 250, 1);
    assert_eq!((counter.position(), counter.travelled()), (Steps::new(501), Steps::new(1)), "one step");
}

#[test]
fn a_jump_is_noticed() {
    let mut counter = ready();
    hold(&mut counter, 175, 2);
    assert_eq!((counter.position(), counter.skips()), (Steps::REFERENCE, 1), "the direction is unknown");
    counter.set(Steps::new(7));
    assert_eq!((counter.position(), counter.skips()), (Steps::new(7), 0), "a new reference");
}

#[test]
fn a_broken_line_is_noticed() {
    let mut counter = ready();
    hold(&mut counter, 0, 9);
    assert_eq!(counter.blind(), 9, "no voltage");
    hold(&mut counter, 206, 1);
    assert_eq!(counter.blind(), 0, "it is back");
}

#[test]
fn a_pause_keeps_the_position() {
    let mut counter = ready();
    counter.set(Steps::new(100));
    counter.pause();
    hold(&mut counter, 0, 3);
    assert!(!counter.is_ready(), "no sensors");
    hold(&mut counter, 175, 2);
    assert_eq!((counter.position(), counter.skips()), (Steps::new(100), 0), "any state is the first one");
}
