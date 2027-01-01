//! Several defects and commands at random moments.

use super::support::{CASES, LONG_CASES, READY, SWITCH_ON, ready, scaled};
use crate::{
    bench::Bench,
    defect::{Defect, Sensor, Task},
    random::Random,
};
use ecam_model::{command::Command, units::Temperature};

/// Highest temperature of a boiler whose sensor and triac work. The heater is
/// off from 160 °C, which the sensor shows later.
const HOTTEST: Temperature = Temperature::from_degrees(165);
/// Defects that come and go.
const DEFECTS: [Defect; 25] = [
    Defect::Blocked,
    Defect::Chatter(25),
    Defect::ContainerMissing,
    Defect::ContainerMissing,
    Defect::CrossingsLost,
    Defect::Hang,
    Defect::Home(false),
    Defect::Home(true),
    Defect::MainsLost,
    Defect::MeterDead,
    Defect::MotorDead,
    Defect::Noise,
    Defect::Pressed(false),
    Defect::Pressed(true),
    Defect::PumpDead,
    Defect::Sensor(Sensor::Open),
    Defect::Silent,
    Defect::Stopped(Task::Control),
    Defect::Stopped(Task::Guard),
    Defect::Stopped(Task::Power),
    Defect::Stopped(Task::Switches),
    Defect::TankMissing,
    Defect::TankMissing,
    Defect::Voltage(170),
    Defect::Voltage(300),
];

/// Let the user of `bench` do something.
fn act(bench: &mut Bench, random: &mut Random) {
    let index = random.between(0, 27).saturating_cast::<usize>();
    match CASES.iter().chain(&LONG_CASES).nth(index) {
        Some(case) => {
            bench.fit(case.accessory);
            let code = if bench.view().function == READY { case.code } else { SWITCH_ON };
            bench.start(code, if code == SWITCH_ON { None } else { case.recipe });
        },
        None if index < 20 => bench.send(Command::Confirm),
        None if index == 20 => bench.send(Command::Stop),
        None if index == 21 => bench.press(true),
        None if index == 22 => bench.send(Command::More),
        None => bench.press(false),
    }
}

#[test]
fn defects_and_commands_in_any_order_keep_all_rules() {
    for seed in 0..scaled(6) {
        let mut random = Random::new(seed.strict_add(5_000));
        let mut bench = ready(seed.strict_add(200));
        for _ in 0..30_u8 {
            if random.between(0, 2) == 0 {
                let index = random.between(0, 24).saturating_cast::<usize>();
                if let Some(&defect) = DEFECTS.get(index) {
                    bench.damage(defect);
                }
            }
            if random.between(0, 2) == 0 {
                bench.mend();
            }
            act(&mut bench, &mut random);
            // Short and long times.
            let longest = if random.between(0, 1) == 0 { 700 } else { 20_000 };
            bench.run(random.between(1, longest));
            let (now, defects) = (bench.now(), bench.defects());
            assert_eq!(bench.breaches(), [], "machine {seed} at {now} ms with {defects:?}");
            assert!(bench.hottest() < HOTTEST, "machine {seed} at {now} ms with {defects:?}: {:?}", bench.hottest());
        }
        // Without the control board everything ends.
        bench.press(false);
        bench.mend();
        bench.damage(Defect::Silent);
        bench.run(12_000);
        assert!(bench.is_off(), "machine {seed} is off at the end");
    }
}
