use super::{Gates, LEVELS, Waves};
use crate::{brew::Drive, machinery::Outputs, rhythm::Rhythm};
use alloc::vec::Vec;
use core::iter;
use ecam_model::{
    demand::{Direction, Pattern},
    units::Level,
};

/// Outputs with the heater at `percent` of its power.
fn heating(percent: u8) -> Outputs { Outputs { heater: Level::new(percent), ..Outputs::default() } }

/// Outputs with the pump in the rhythm of `pattern` at 50 Hz.
fn pumping(pattern: Pattern) -> Outputs {
    Outputs { pump: Some((pattern, Rhythm::new(pattern, Some(10_000)))), ..Outputs::default() }
}

#[test]
fn no_level_has_direct_current() {
    for (level, pattern) in LEVELS.iter().enumerate() {
        let waves = |parity: usize| pattern.iter().skip(parity).step_by(2).filter(|&&is_on| is_on).count();
        assert_eq!((waves(0), waves(1)), (level, level), "level {level} has both polarities");
    }
}

#[test]
fn several_blocks_have_the_exact_power() {
    for percent in 0_u8..=100 {
        let mut waves = Waves::default();
        let on: Vec<bool> = iter::repeat_with(|| waves.next(&heating(percent)).heater).take(1_000).collect();
        let count = |parity: usize| on.iter().skip(parity).step_by(2).filter(|&&is_on| is_on).count();
        assert_eq!(count(0), count(1), "{percent} % have no direct current");
        let sum = count(0).strict_add(count(1));
        assert!(sum.abs_diff(usize::from(percent).strict_mul(10)) <= 1, "{percent} %: {sum} of 1000 half waves");
    }
}

#[test]
fn a_heater_that_was_off_owes_nothing() {
    let mut waves = Waves::default();
    for _ in 0_i32..10_i32 {
        assert!(!waves.next(&heating(9)).heater, "too little for the first block");
    }
    waves.next(&heating(0));
    let on = (0_i32..10_i32).filter(|_| waves.next(&heating(9)).heater).count();
    assert_eq!(on, 0, "it begins anew");
}

#[test]
fn a_block_keeps_its_level_but_off_works_at_once() {
    for before in 1_i32..10_i32 {
        let mut waves = Waves::default();
        assert!(waves.next(&heating(100)).heater, "full power");
        for _ in 1_i32..before {
            assert!(waves.next(&heating(20)).heater, "the block has begun with full power");
        }
        assert!(!waves.next(&heating(0)).heater, "off after {before} half waves");
        assert!(!waves.next(&heating(20)).heater, "a new block starts with its own level");
    }
}

#[test]
fn each_pattern_starts_with_the_pump_on() {
    for (pattern, on, period) in [
        (Pattern::Chill, 4, 4),
        (Pattern::Clean, 126, 250),
        (Pattern::Cold, 4, 22),
        (Pattern::ColdRinse, 6, 20),
        (Pattern::Cool, 16, 32),
        (Pattern::Descale, 12, 26),
        (Pattern::Direct, 4, 4),
        (Pattern::Drain, 4, 4),
        (Pattern::Fill, 32, 40),
        (Pattern::Filter, 4, 4),
        (Pattern::Full, 4, 4),
        (Pattern::Pot, 200, 500),
        (Pattern::Prime, 4, 4),
        (Pattern::Retry, 4, 4),
        (Pattern::Rinse, 10, 20),
        (Pattern::Soak, 12, 50),
        (Pattern::Steam, 4, 60),
        (Pattern::SteamStart, 16, 26),
        (Pattern::Tea, 12, 20),
        (Pattern::Trickle, 8, 90),
        (Pattern::Water, 10, 20),
        (Pattern::WeakTea, 8, 20),
    ] {
        let mut waves = Waves::default();
        let outputs = pumping(pattern);
        for position in 0_u32..2_000 {
            let is_on = position.strict_rem(period) < on;
            assert_eq!(waves.next(&outputs).pump, is_on, "{pattern:?} at half wave {position}");
        }
    }
}

#[test]
fn a_stopped_pattern_starts_anew() {
    let mut waves = Waves::default();
    let outputs = pumping(Pattern::Cold);
    for _ in 0_i32..5_i32 {
        waves.next(&outputs);
    }
    assert!(!waves.next(&outputs).pump, "in the pause of the pattern");
    assert_eq!(waves.next(&Outputs::default()), Gates::default(), "all off");
    assert!(waves.next(&outputs).pump, "from the start");
}

#[test]
fn the_motor_of_the_brew_unit_waits_for_its_relay() {
    let mut waves = Waves::default();
    let relay = |direction| Outputs { brew: Drive::Relay(direction), ..Outputs::default() };
    let motor = |direction| Outputs { brew: Drive::Motor(direction), grinder: true, ..Outputs::default() };
    assert!(!waves.next(&relay(Direction::Up)).brew, "only the relay");
    let gates = waves.next(&motor(Direction::Up));
    assert!(gates.grinder && !gates.brew, "the relay may not be on yet");
    assert!(waves.next(&motor(Direction::Up)).brew, "it is");
    assert!(!waves.next(&motor(Direction::Down)).brew, "another relay");
    waves.next(&Outputs::default());
    assert!(!waves.next(&motor(Direction::Down)).brew, "after a loss of the mains");
}
