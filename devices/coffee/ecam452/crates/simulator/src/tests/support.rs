//! Programs and machines for the scenarios.

use crate::{bench::Bench, board::Phases, boiler::Build, defect::Defect, machine::Model, random::Random};
use alloc::vec::Vec;
use ecam_model::{
    command::Recipe,
    observation::Accessory,
    record::{Parameter, Record},
    units::{Milligrams, Millilitres},
    view::Function,
};
use ecam_settings::parameters::Parameters;
use std::env::var;

/// Function of the ready machine.
pub const READY: Function = Function::Ready;
/// Function in standby.
pub const STANDBY: Function = Function::Standby;
/// Longest time of a program in ms.
pub const LONGEST: u32 = 9_000_000;
/// Code of the program that switches the machine on.
pub const SWITCH_ON: u8 = 0x6A;

/// Switches of the start, bit 0 for a machine that has never been filled.
pub const START: Parameter = Parameter::new(3);

/// Switches of the user.
pub const SWITCHES: Parameter = Parameter::new(18);
/// Switch for a cooler boiler while the machine waits.
pub const SAVING: u32 = 0x10;

/// Recipe without anything.
const NOTHING: Recipe = Recipe {
    coffee:       Millilitres::ZERO,
    coffee_first: false,
    cups:         0,
    dose:         None,
    is_double:    false,
    is_fixed:     false,
    is_to_go:     false,
    milk:         0,
    pre_rinse:    false,
    profile:      0,
    tea:          0,
    water:        Millilitres::ZERO,
};
/// Recipe of an espresso.
const ESPRESSO: Recipe =
    Recipe { coffee: Millilitres::new(40), cups: 1, dose: Some(Milligrams::new(10_500)), ..NOTHING };

/// Programs.
pub const CASES: [Case; 12] = [
    Case { accessory: Accessory::None, code: 0x02, name: "espresso", recipe: Some(ESPRESSO) },
    Case {
        accessory: Accessory::None,
        code:      0x02,
        name:      "two cups",
        recipe:    Some(Recipe { cups: 2, ..ESPRESSO }),
    },
    Case {
        accessory: Accessory::None,
        code:      0x03,
        name:      "long coffee",
        recipe:    Some(Recipe { coffee: Millilitres::new(180), pre_rinse: true, ..ESPRESSO }),
    },
    Case {
        accessory: Accessory::None,
        code:      0x29,
        name:      "coffee with water",
        recipe:    Some(Recipe { water: Millilitres::new(120), ..ESPRESSO }),
    },
    Case {
        accessory: Accessory::HotMilk,
        code:      0x0A,
        name:      "coffee with milk",
        recipe:    Some(Recipe { milk: 200, ..ESPRESSO }),
    },
    Case {
        accessory: Accessory::ColdMilk,
        code:      0x0A,
        name:      "coffee before cold foam",
        recipe:    Some(Recipe { coffee_first: true, milk: 300, ..ESPRESSO }),
    },
    Case {
        accessory: Accessory::Spout,
        code:      0x2A,
        name:      "hot water",
        recipe:    Some(Recipe { water: Millilitres::new(250), ..NOTHING }),
    },
    Case {
        accessory: Accessory::HotMilk,
        code:      0x13,
        name:      "long steam",
        recipe:    Some(Recipe { milk: 750, ..NOTHING }),
    },
    Case { accessory: Accessory::None, code: 0x6D, name: "rinse", recipe: None },
    Case { accessory: Accessory::HotMilkCleaning, code: 0x6E, name: "cleaning", recipe: None },
    Case { accessory: Accessory::None, code: 0x32, name: "cold brew", recipe: Some(ESPRESSO) },
    Case { accessory: Accessory::None, code: 0x6B, name: "switching off", recipe: None },
];

/// Programs that take long or end in standby.
pub const LONG_CASES: [Case; 5] = [
    Case { accessory: Accessory::Spout, code: 0x71, name: "filter", recipe: None },
    Case { accessory: Accessory::None, code: 0x79, name: "brew unit", recipe: None },
    Case { accessory: Accessory::Spout, code: 0x6F, name: "descaling", recipe: None },
    Case {
        accessory: Accessory::Spout,
        code:      0x2A,
        name:      "a tank of water",
        recipe:    Some(Recipe { water: Millilitres::new(700), ..NOTHING }),
    },
    Case { accessory: Accessory::Spout, code: 0x74, name: "emptying", recipe: None },
];

/// Boilers around the one that repeats four reports of a machine with milk,
/// also with the regulator that swung there.
pub const MEASURED: [Build; 4] = [
    Build {
        capacity: 270,
        content:  950_000,
        inlet:    21_000_000,
        lag:      3_000,
        loss:     240,
        metal:    3_900,
        sensor:   5_500,
        stirred:  3_500,
        transfer: 17,
    },
    Build {
        capacity: 230,
        content:  950_000,
        inlet:    21_000_000,
        lag:      3_000,
        loss:     240,
        metal:    3_900,
        sensor:   5_500,
        stirred:  3_500,
        transfer: 17,
    },
    Build {
        capacity: 270,
        content:  950_000,
        inlet:    21_000_000,
        lag:      3_500,
        loss:     240,
        metal:    4_500,
        sensor:   6_200,
        stirred:  4_000,
        transfer: 17,
    },
    Build {
        capacity: 300,
        content:  950_000,
        inlet:    21_000_000,
        lag:      3_000,
        loss:     240,
        metal:    3_200,
        sensor:   4_600,
        stirred:  3_000,
        transfer: 14,
    },
];
/// Strength of the pump of that machine, whose tank was weighed.
pub const WEIGHED: i64 = 510;
/// Error of its flow meter during steam in percent.
pub const MISSED: i64 = 150;

/// Program with what it needs.
#[derive(Clone, Copy, Debug)]
pub struct Case {
    /// Accessory at the outlet.
    pub accessory: Accessory,
    /// Number of the program.
    pub code:      u8,
    /// Name.
    pub name:      &'static str,
    /// Recipe.
    pub recipe:    Option<Recipe>,
}

impl Case {
    /// Get the function of the machine while it runs.
    pub fn function(&self) -> Function {
        if self.recipe.is_some() { Function::Drink } else { Function::from_code(self.code).unwrap_or_default() }
    }
}

/// Create a machine from `random` numbers. What the original firmware tells of
/// the boiler varies by a tenth, and so does the pump, whose steam takes 60 %
/// of the power. Losses and delays vary around what was measured. With the
/// variable `ECAM_WIDE` pump, flow meter and heater have wider tolerances and
/// the sensor a longer delay.
pub fn model(random: &mut Random) -> Model {
    let is_wide = var("ECAM_WIDE").is_ok();
    let mut pick = |low: u32, high: u32| random.between(low, high);
    let mut range = |usual: (u32, u32), wide: (u32, u32)| {
        let (low, high) = if is_wide { wide } else { usual };
        pick(low, high)
    };
    Model {
        boiler:    Build {
            capacity: range((235, 300), (220, 320)).into(),
            content: range((850_000, 1_050_000), (500_000, 1_500_000)).into(),
            lag: range((2_300, 3_900), (1_500, 4_500)).into(),
            loss: range((150, 300), (100, 400)).into(),
            metal: range((3_300, 4_500), (2_800, 5_200)).into(),
            sensor: range((4_800, 6_200), (4_000, 7_000)).into(),
            stirred: range((3_000, 4_000), (2_500, 4_600)).into(),
            transfer: range((15, 19), (13, 22)).into(),
            ..Build::default()
        },
        degrees:   range((5, 95), (5, 95)).saturating_cast(),
        empty:     range((465, 485), (465, 485)).saturating_cast(),
        grinding:  range((5, 9), (5, 9)).into(),
        half_wave: if range((0, 1), (0, 1)) == 0 { 10_000 } else { 8_333 },
        meter:     range((90, 110), (85, 115)).into(),
        offset:    range((0, 700), (0, 700)),
        ohms:      range((34_000, 41_500), (33_000, 42_000)).into(),
        position:  range((0, 400), (0, 400)).saturating_cast(),
        resisted:  60,
        speed:     range((90, 160), (90, 160)).saturating_cast(),
        strength:  range((460, 560), (400, 600)).into(),
        volts:     range((207, 253), (207, 253)).saturating_cast(),
    }
}

/// Get random first steps.
pub fn phases(random: &mut Random) -> Phases {
    let mut pick = |high: u32| random.between(1, high);
    Phases {
        control:    pick(10),
        converter:  pick(50),
        guard:      pick(50),
        power:      pick(10),
        supervisor: pick(50),
    }
}

/// Start `case`.
pub fn launch(bench: &mut Bench, case: &Case) {
    bench.fit(case.accessory);
    bench.run(300);
    bench.start(case.code, case.recipe);
    bench.run(100);
}

/// Multiply the number of machines with the variable `ECAM_SCALE`.
pub fn scaled(count: u32) -> u32 {
    let scale = var("ECAM_SCALE").ok().and_then(|text| text.parse().ok()).unwrap_or(1_u32);
    count.strict_mul(scale)
}

/// Get the parameters of a machine that has been filled.
pub fn known() -> Parameters {
    let mut parameters = Parameters::default();
    assert_eq!(parameters.apply(Record::ClearBits(START, 1)), Ok(()), "a machine in use");
    assert_eq!(parameters.apply(Record::ClearBits(SWITCHES, SAVING)), Ok(()), "always warm");
    parameters
}

/// Turn `bench` on.
pub fn turn_on(bench: &mut Bench) {
    bench.start(SWITCH_ON, None);
    bench.run(100);
    assert!(bench.run_until(200_000, Bench::is_idle), "ready in time: {:?}", bench.machine_model());
    assert_eq!(bench.view().function, READY, "it is on: {:?}", bench.machine_model());
}

/// Create a machine that is ready.
pub fn ready(seed: u32) -> Bench { ready_with(seed, &known()) }

/// Create a machine with `parameters` that is ready.
pub fn ready_with(seed: u32, parameters: &Parameters) -> Bench {
    let mut random = Random::new(seed);
    let build = model(&mut random);
    let mut bench = Bench::new(build, parameters, phases(&mut random), seed);
    bench.run(1_000);
    assert!(bench.is_off(), "machine {seed} is off in standby");
    turn_on(&mut bench);
    bench
}

/// Get `machine` at `count` random moments of `case` and up to 3 s after it.
pub fn moments(machine: &Bench, case: &Case, count: u32, random: &mut Random) -> Vec<Bench> {
    let mut bench = machine.clone();
    launch(&mut bench, case);
    let start = bench.now();
    let mut whole = bench.clone();
    assert!(whole.run_until(900_000, Bench::is_idle), "{} ends", case.name);
    let length = whole.now().strict_sub(start).strict_add(3_000);
    // One moment in each part of the program.
    let part = length.strict_div(count);
    (0..count)
        .map(|index| {
            let at = start.strict_add(index.strict_mul(part)).strict_add(random.between(0, part.strict_sub(1)));
            bench.run(at.saturating_sub(bench.now()));
            bench.clone()
        })
        .collect()
}

/// Get `machine` at random moments of a long `case`.
pub fn course(machine: &Bench, case: &Case, random: &mut Random) -> Vec<Bench> {
    let mut bench = machine.clone();
    launch(&mut bench, case);
    let mut list = Vec::new();
    while bench.now().strict_sub(machine.now()) < LONGEST {
        let pause = random.between(1, 30_000);
        if bench.run_until(pause, Bench::is_idle) {
            return list;
        }
        list.push(bench.clone());
    }
    assert!(bench.is_idle(), "{} ends", case.name);
    list
}

/// Break `defect` in `bench`, whose user does nothing afterwards.
pub fn inject(bench: &mut Bench, defect: Defect) {
    bench.leave();
    bench.damage(defect);
}
