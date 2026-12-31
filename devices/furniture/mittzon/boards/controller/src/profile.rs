//! Values of the desk, from its original firmware, its circuit and its type
//! label.
//!
//! Lengths are in micrometres, speeds in micrometres per second, currents in
//! milliamperes and voltages in microvolts at the chip or in millivolts of the
//! supply. A test compares them with the numbers of the original firmware.

#![no_std]
#![forbid(unsafe_code)]
#![feature(const_trait_impl, integer_casts)]

use deskshift_control::{
    budget,
    guard,
    hall::{Window, Windows},
    obstacle::{self, Edge, Relief, Rise, Way},
    pace::Pacing,
    profile::{Duties, Gauges, Homing, Profile, Reserve, Scale, Supply, Travel},
};
use deskshift_model::{
    time::Span,
    units::{Duty, Gauge, Height, Level, Speed, Temperature, Thermistor},
};

/// Voltage at the end of the converter in millivolts.
const FULL: u32 = 3_300;

/// Shunt of a motor in milliohms.
const SHUNT: u32 = 20;

/// Resistors of the amplifier of a shunt in ohms, at its input and behind it.
const AMPLIFIER: [u32; 2] = [6_800, 100_000];

/// Resistors of the supply in kiloohms, above the input and to ground.
const DIVIDER: [u32; 2] = [1_000, 75];

/// Resistor between the input of the thermistor and ground in ohms.
const PULLDOWN: u32 = 1_700;

/// Steps of 10 mm.
const SCALE: Scale = Scale { reference: Height::from_millimetres(613), steps: 156 };

/// Time of a frame of the converter in microseconds.
const FRAME: u32 = 368;

/// Currents, whose end is at 11.22 A.
const CURRENT: Gauge = {
    let [input, feedback] = AMPLIFIER;
    // Amperes behind the amplifier without its gain, in milliamperes.
    let plain = FULL.strict_mul(1_000).strict_div(SHUNT);
    Gauge::new(plain.strict_mul(input).strict_div(feedback))
};

/// Supply, whose end is at 47.3 V.
const SUPPLY: Gauge = {
    let [above, below] = DIVIDER;
    Gauge::new(FULL.strict_mul(above.strict_add(below)).strict_div(below))
};

/// Current of a motor at the end of the converter, beyond which the mean of
/// the guard would be too low.
pub const SURGE: Level = CURRENT.level(11_173);

/// Values of the desk.
pub static PROFILE: Profile = Profile {
    back_off: steps(60_000),
    budget:   budget::Limits { slow: Span::from_secs(75), stop: Span::from_secs(120) },
    duties:   Duties {
        homing: Duty::from_permille(399),
        most:   Duty::from_permille(988),
        soft:   Span::from_secs(3),
        start:  Duty::from_permille(938),
    },
    gauges:   Gauges { current: CURRENT, supply: SUPPLY, temperature: Thermistor(&THERMISTOR) },
    guard:    guard::Limits {
        blind:    frames(Span::from_millis(20)),
        combined: CURRENT.level(16_961),
        crooked:  steps(20_000),
        current:  CURRENT.level(9_423),
        // In 100 ms: 58.5 mm/s.
        fast:     steps(5_850),
        leveling: steps(30_000),
        overrun:  steps(3_850),
        reverse:  steps(1_300),
        skips:    2,
        start:    Span::from_millis(750),
        still:    1,
    },
    hall:     Windows([
        window(2_488_000, 2_848_000),
        window(3_158_000, 3_299_000),
        window(2_062_500, 2_448_500),
        window(1_121_500, 1_881_000),
    ]),
    heat:     [Temperature::from_tenths(1_114), Temperature::from_tenths(524)],
    homing:   Homing {
        current: CURRENT.level(9_423),
        dip:     80,
        freeze:  CURRENT.level(7_012),
        gentle:  CURRENT.level(4_712),
        proof:   steps(2_550),
        rise:    steps(10_000),
        settle:  Span::from_millis(300),
        speed:   speed(19_200),
        time:    Span::from_secs(60),
    },
    obstacle: obstacle::Limits {
        blind:  Span::from_millis(500),
        coarse: Span::from_secs(5),
        down:   Way {
            ahead:   Edge { far: volts(225_500), near: volts(113_000) },
            behind:  Edge { far: volts(644_500), near: volts(354_500) },
            coarse:  Rise { pair: [rise(438), rise(482)], single: rise(657), slow: None },
            current: Rise { pair: [rise(159), rise(203)], single: rise(373), slow: Some(rise(203)) },
        },
        heavy:  (rise(115), rise(2_454)),
        mean:   volts(209_500),
        onset:  Span::from_secs(1),
        relief: [Relief { current: rise(44), edge: volts(32_000) }, Relief {
            current: rise(88),
            edge:    volts(48_000),
        }],
        settle: Span::from_millis(400),
        up:     Way {
            ahead:   Edge { far: volts(258_000), near: volts(145_000) },
            behind:  Edge { far: volts(644_500), near: volts(354_500) },
            coarse:  Rise { pair: [rise(438), rise(482)], single: rise(877), slow: None },
            current: Rise { pair: [rise(159), rise(203)], single: rise(898), slow: None },
        },
    },
    pacing:   Pacing {
        acceleration: speed(44_870).get(),
        approach:     speed(6_400),
        arrival:      speed(19_200).get(),
        cruise:       speed(38_450),
        fade:         1,
        // In 0.28 s to the full acceleration.
        jerk:         speed(3_210).get(),
        margin:       steps(400),
        slowest:      speed(6_400),
    },
    pause:    Span::from_millis(181),
    reserve:  Reserve {
        combined: CURRENT.level(5_961),
        current:  [CURRENT.level(4_821), CURRENT.level(6_355)],
        dip:      [SUPPLY.level(1_848), SUPPLY.level(4_250)],
        duty:     [Duty::from_permille(898), Duty::from_permille(978)],
        early:    Span::from_millis(1_500),
        rated:    CURRENT.level(6_000),
        steady:   SUPPLY.level(3_326),
    },
    retreat:  Span::from_millis(80),
    scale:    SCALE,
    slow:     80,
    supply:   Supply {
        good:   SUPPLY.level(31_410),
        idle:   SUPPLY.level(36_953),
        lowest: SUPPLY.level(27_900),
        onset:  Span::from_secs(2),
        rest:   Span::from_secs(120),
    },
    travel:   Travel {
        highest: SCALE.position(Height::from_millimetres(1_260)),
        lowest:  SCALE.position(Height::from_millimetres(620)),
    },
};

/// Resistance of the thermistor in ohms: 12.8 kΩ at 28 °C. Its B value of 3950
/// is a typical one.
static THERMISTOR: [(Temperature, Level); 19] = [
    (Temperature::from_tenths(-200), thermistor(153_000)),
    (Temperature::from_tenths(-100), thermistor(85_000)),
    (Temperature::from_tenths(0), thermistor(49_000)),
    (Temperature::from_tenths(100), thermistor(29_500)),
    (Temperature::from_tenths(200), thermistor(18_300)),
    (Temperature::from_tenths(280), thermistor(12_800)),
    (Temperature::from_tenths(300), thermistor(11_750)),
    (Temperature::from_tenths(400), thermistor(7_750)),
    (Temperature::from_tenths(524), thermistor(4_795)),
    (Temperature::from_tenths(600), thermistor(3_630)),
    (Temperature::from_tenths(700), thermistor(2_570)),
    (Temperature::from_tenths(800), thermistor(1_856)),
    (Temperature::from_tenths(900), thermistor(1_363)),
    (Temperature::from_tenths(1_000), thermistor(1_019)),
    (Temperature::from_tenths(1_114), thermistor(745)),
    (Temperature::from_tenths(1_200), thermistor(594)),
    (Temperature::from_tenths(1_300), thermistor(463)),
    (Temperature::from_tenths(1_400), thermistor(366)),
    (Temperature::from_tenths(1_500), thermistor(292)),
];

/// Get the frames of the converter in this `time`.
const fn frames(time: Span) -> u16 { time.micros().div_euclid(FRAME).saturating_cast() }

/// Get the change of a reading for a change of a current in milliamperes.
const fn rise(milliamperes: u16) -> i32 { CURRENT.level(milliamperes).get().saturating_cast() }

/// Get the steps per second of a speed in micrometres per second.
const fn speed(micrometres: u32) -> Speed { Speed::new(steps(micrometres).saturating_cast()) }

/// Get the steps of a way in micrometres, rounded.
const fn steps(micrometres: u32) -> u32 {
    micrometres.saturating_mul(SCALE.steps.saturating_cast()).saturating_add(5_000).div_euclid(10_000)
}

/// Get the reading of a thermistor with this resistance in ohms, rounded.
const fn thermistor(ohms: u32) -> Level {
    let whole = ohms.saturating_add(PULLDOWN);
    // nonzero: the resistor to ground is a part of it
    Level::new(PULLDOWN.saturating_mul(4_096).saturating_add(whole.div_euclid(2)).div_euclid(whole).saturating_cast())
}

/// Get the change of a reading for a change of a voltage at the chip in
/// microvolts, rounded.
const fn volts(microvolts: u32) -> i32 {
    // An eighth of all keeps the product within the range.
    let end = FULL.saturating_mul(125);
    // nonzero: a constant voltage
    microvolts.saturating_mul(512).saturating_add(end.div_euclid(2)).div_euclid(end).saturating_cast()
}

/// Get the window between two voltages at the chip in microvolts.
const fn window(from: u32, to: u32) -> Window {
    Window { from: Level::new(volts(from).saturating_cast()), to: Level::new(volts(to).saturating_cast()) }
}

#[cfg(test)]
mod tests {
    use super::{CURRENT, PROFILE, SUPPLY, SURGE};
    use deskshift_control::{
        hall::{Window, Windows},
        obstacle::{Relief, Rise, Way},
    };
    use deskshift_model::units::{Duty, Gauge, Level, Speed, Steps, Temperature};

    #[test]
    fn the_limits_are_those_of_the_original_firmware() {
        let byte = Level::from_byte;
        let guard = PROFILE.guard;
        assert_eq!((guard.current, guard.combined), (byte(215), Level::new(6_192)), "guard");
        let homing = PROFILE.homing;
        assert_eq!((homing.current, homing.freeze, homing.gentle), (byte(215), byte(160), Level::new(1_720)), "search");
        let reserve = PROFILE.reserve;
        assert_eq!((reserve.combined, reserve.current), (Level::new(2_176), [110, 145].map(byte)), "strain");
        assert_eq!((reserve.dip, reserve.steady), ([10, 23].map(byte), byte(18)), "dips");
        let heat = [178, 67].map(|number| PROFILE.gauges.temperature.value(byte(number)));
        assert_eq!(heat, PROFILE.heat, "temperature");
        let below = PROFILE.gauges.temperature.value(Level::new(2_847));
        assert!(below < Temperature::from_tenths(1_114), "not earlier");
        let supply = PROFILE.supply;
        assert_eq!((supply.good, supply.idle, supply.lowest), (byte(170), byte(200), byte(151)), "supply");
        let obstacle = PROFILE.obstacle;
        let coarse = |single| Rise { pair: [160_i32, 176_i32], single, slow: None };
        assert_eq!((obstacle.down.coarse, obstacle.up.coarse), (coarse(240_i32), coarse(320_i32)), "coarse");
        let fine = |single, slow| Rise { pair: [58_i32, 74_i32], single, slow };
        assert_eq!(
            (obstacle.down.current, obstacle.up.current),
            (fine(136_i32, Some(74_i32)), fine(328_i32, None)),
            "fine"
        );
        assert_eq!(obstacle.heavy, (42_i32, 896_i32), "a high current");
        let edges = |way: &Way| [way.ahead.far, way.ahead.near, way.behind.far, way.behind.near];
        assert_eq!(edges(&obstacle.down), [280_i32, 140_i32, 800_i32, 440_i32], "edges down");
        assert_eq!(edges(&obstacle.up), [320_i32, 180_i32, 800_i32, 440_i32], "edges up");
        assert_eq!(obstacle.mean, 260_i32, "distance to the mean");
        let relief = [Relief { current: 16_i32, edge: 40_i32 }, Relief { current: 32_i32, edge: 60_i32 }];
        assert_eq!(obstacle.relief, relief, "sensitivity");
    }

    #[test]
    fn ways_speeds_and_duties_are_those_of_the_original_firmware() {
        let guard = PROFILE.guard;
        assert_eq!((PROFILE.back_off, PROFILE.scale.steps), (936, 156_i32), "way back");
        assert_eq!((guard.blind, guard.fast, guard.still), (54, 91, 1), "frames and steps in 100 ms");
        assert_eq!((guard.crooked, guard.leveling, guard.overrun, guard.reverse), (312, 468, 60, 20), "guard");
        let homing = PROFILE.homing;
        assert_eq!((homing.proof, homing.rise, homing.speed), (40, 156, Speed::new(300)), "search");
        let pacing = PROFILE.pacing;
        assert!(pacing.acceleration <= 1_000_i32, "not harder at the start");
        let speeds = [pacing.cruise, pacing.slowest].map(Speed::get);
        assert_eq!(speeds, [600_i32, 100_i32], "speeds");
        let travel = PROFILE.travel;
        assert_eq!((travel.lowest, travel.highest), (Steps::new(109), Steps::new(10_093)), "travel");
        // Parts of 501.
        let duty = |number: u32| Duty::new(number.strict_mul(4_000).strict_div(501).strict_cast());
        let duties = PROFILE.duties;
        assert_eq!([duties.homing, duties.start, duties.most], [200, 470, 495].map(duty), "duties");
        assert_eq!(PROFILE.reserve.duty, [450, 490].map(duty), "reserve");
    }

    #[test]
    fn the_circuit_gives_the_scales() {
        assert_eq!((CURRENT, SUPPLY), (Gauge::new(11_220), Gauge::new(47_300)), "11.22 A and 47.3 V");
        assert_eq!(SURGE, Level::new(4_079), "just below the end");
        let ends = |[from, to]: [u8; 2]| Window {
            from: Level::from_byte(from),
            to:   Level::new(Level::from_byte(to).get().strict_add(15)),
        };
        assert_eq!(PROFILE.hall, Windows([[193, 220], [245, 255], [160, 189], [87, 145]].map(ends)), "Hall sensors");
    }
}
