use crate::{
    guard::{Evidence, Guard, Sample, Switched},
    heater::{Heater, Seen},
    machinery::Outputs,
    rhythm::Rhythm,
    test_support::{Plant, Stream, at, mains},
    waves::Waves,
};
use ecam_model::{
    demand::{Heat, Pattern},
    fault::Fault,
    observation::Inputs,
    report::Evaporation,
    thermistor::Reading,
    time::Millis,
};

/// Heat a boiler for steam.
const STEAM: Heat = Heat::Steam(at(145));

/// Make steam after a heat-up with a raised target.
const HOTTER: Heat = Heat::Steam(at(156));
/// Heat it up before.
const STEAM_UP: Heat = Heat::SteamUp(at(145));

/// Boiler with its controller and the guard.
struct Bench {
    /// Water that evaporated.
    evaporation: Evaporation,
    /// Tested guard.
    guard:       Guard,
    /// Controller.
    heater:      Heater,
    /// Time.
    now:         Millis,
    /// Boiler.
    plant:       Plant,
    /// What the guard sees.
    seen:        Evidence,
    /// Share of the steam's water in percent that the flow meter counts.
    share:       u32,
    /// Reading of a sensor that is stuck.
    stuck:       Option<Reading>,
    /// Mains voltage.
    volts:       u16,
    /// Water with its flow meter.
    water:       Stream,
    /// Patterns of the heater.
    waves:       Waves,
}

impl Bench {
    /// Create a boiler of `degrees`, whose sensor is stuck at `stuck` °C.
    fn new(degrees: u8, stuck: Option<u8>) -> Self {
        let inputs = Inputs { container: true, tank: true, ..Inputs::default() };
        Self {
            evaporation: Evaporation::None,
            guard:       Guard::default(),
            heater:      Heater::default(),
            now:         Millis::START,
            plant:       Plant::new(degrees.into()),
            seen:        Evidence { inputs, ..Evidence::default() },
            share:       100,
            stuck:       stuck.map(at),
            volts:       230,
            water:       Stream::default(),
            waves:       Waves::default(),
        }
    }

    /// Run for up to `tenths` of a second with `flow` in µl per second, and get
    /// the fault.
    fn run(&mut self, tenths: u32, heat: Heat, flow: Option<(Pattern, u32)>) -> Option<Fault> {
        for step in 0..tenths.strict_mul(10) {
            self.step(heat, flow, step.strict_rem(5) == 0);
            if self.guard.fault().is_some() {
                break;
            }
        }
        self.guard.fault()
    }

    /// Advance by a half wave, with a check of the guard if it `is_due`.
    fn step(&mut self, heat: Heat, flow: Option<(Pattern, u32)>, is_due: bool) {
        self.now = self.now.after(10);
        let reading = self.stuck.unwrap_or_else(|| self.plant.reading());
        let rate = flow.map_or(0, |(_, rate)| rate);
        if let Some((pattern, _)) = flow {
            self.evaporation = if heat.is_steam() { Evaporation::Steam } else { Evaporation::None };
            let share = if pattern == Pattern::Steam { self.share } else { 100 };
            self.water.feed(self.now, pattern, rate.strict_mul(share).strict_div(10_000));
        }
        let before = self.seen.flow;
        let meter = self.water.state();
        let level = self.heater.step(self.now, heat, &Seen {
            boiler:      Some(reading),
            evaporation: self.evaporation,
            is_flowing:  flow.is_some(),
            mains:       mains(self.volts),
            pulses:      meter.pulses.wrapping_sub(before),
            rate:        if flow.is_some() { meter.rate } else { 0 },
            rhythm:      flow.map(|(pattern, _)| Rhythm::new(pattern, None)),
        });
        let is_on = self.waves.next(&Outputs { heater: level, ..Outputs::default() }).heater;
        let power = i64::from(self.volts).strict_mul(self.volts.into()).strict_mul(1_000).strict_div(37_786);
        let energy = if is_on { power.strict_mul(10) } else { 0 };
        self.plant.step(10, energy, i64::from(rate).strict_div(100), heat.is_steam());
        let heater = self.seen.switched.heater.wrapping_add(is_on.into());
        self.seen = Evidence {
            boiler: Some(Sample { at: self.now, reading }),
            flow: meter.pulses,
            heat,
            level,
            mains: mains(self.volts),
            switched: Switched { heater, pump: flow.map(|(pattern, _)| pattern), ..Switched::default() },
            ..self.seen
        };
        if is_due {
            self.guard.check(self.now, &self.seen);
        }
    }

    /// Get the temperature of the boiler in degrees.
    const fn water(&self) -> i64 { self.plant.water.strict_div(1_000_000) }
}

/// Get a demand to hold `degrees`.
const fn hold(degrees: u8) -> Heat { Heat::Hold(at(degrees)) }

#[test]
fn a_stuck_sensor_trips_before_the_fuses_blow() {
    for (heat, stuck, limit) in [
        // The heat of the limit warms the measured boiler by 66 K.
        (hold(90), 20, 90),
        (hold(90), 60, 130),
        (hold(90), 80, 150),
        (hold(90), 82, 150),
        (STEAM, 90, 135),
        (STEAM, 125, 170),
        (STEAM, 129, 175),
        (STEAM, 135, 180),
        (STEAM, 140, 185),
        (STEAM, 145, 190),
    ] {
        let mut bench = Bench::new(stuck, Some(stuck));
        // Steam gets no heat without water.
        let flow = heat.is_steam().then_some((Pattern::Steam, 366));
        // The measured flow meter misses a third of this water.
        bench.share = 67;
        let fault = bench.run(12_000, heat, flow);
        let water = bench.water();
        assert_eq!(fault, Some(Fault::NoRise), "{heat:?} with a sensor stuck at {stuck} °C, {water} °C");
        assert!(water < limit, "{heat:?} with a sensor stuck at {stuck} °C: {water} °C");
    }
}

#[test]
fn a_sensor_stuck_near_the_target_does_not_blow_the_fuses_while_the_machine_waits() {
    for stuck in 83..=89 {
        let mut bench = Bench::new(stuck, Some(stuck));
        let fault = bench.run(108_000, hold(90), None);
        assert!(bench.water() < 192, "stuck at {stuck} °C: {} °C with {fault:?}", bench.water());
    }
}

#[test]
fn a_working_boiler_does_not_trip() {
    let flow = Heat::Flow(at(95));
    let full = Some((Pattern::Full, 4_500));
    let phases = [
        (600, hold(90), None),
        (200, flow, full),
        (600, hold(90), None),
        (200, Heat::Off, full),
        (600, Heat::HeatUp(at(130)), None),
        (300, Heat::Off, full),
        // The rinse after switching on flows during the heat-up.
        (30, Heat::HeatUp(at(130)), None),
        (200, Heat::HeatUp(at(130)), Some((Pattern::Fill, 3_600))),
        (100, Heat::Off, None),
        (600, STEAM_UP, None),
        (5, STEAM, Some((Pattern::SteamStart, 3_500))),
        (1_650, STEAM, Some((Pattern::Steam, 366))),
        // A second milk raises the target.
        (120, STEAM_UP, None),
        (5, HOTTER, Some((Pattern::SteamStart, 3_500))),
        (200, HOTTER, Some((Pattern::Steam, 366))),
        (300, Heat::Off, None),
        (150, Heat::Off, full),
        (600, STEAM_UP, None),
        (6_000, hold(90), None),
    ];
    for volts in [207, 230, 253] {
        for (lag, capacity, loss) in [(500, 230, 100), (4_000, 255, 280), (6_000, 280, 100), (10_000, 255, 240)] {
            let mut bench = Bench::new(23, None);
            bench.volts = volts;
            bench.plant = Plant { capacity, lag, loss, ..bench.plant };
            for (index, (tenths, heat, water)) in phases.into_iter().enumerate() {
                let fault = bench.run(tenths, heat, water);
                assert_eq!(fault, None, "phase {index}: {heat:?} with {water:?} at {volts} V: {:?}", bench.plant);
            }
        }
    }
}
