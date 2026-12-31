use super::{Learned, Machinery, Outputs};
use crate::{
    brew::Drive,
    fresh::Fresh,
    guard::{Evidence, Guard, Sample, Switched, permit::Permit},
    rhythm::Rhythm,
    test_support::{Plant, Stream, Unit, at, mains, stroke},
    waves::Waves,
};
use ecam_model::{
    demand::{Amount, Demand, Direction, Grind, Heat, Job, Order, Pattern, Stroke, Valves, Water},
    fault::Fault,
    observation::{Inputs, Mains, Observation},
    record::Record,
    report::{Evaporation, Progress, Report},
    settings::{Coasts, Contents, Grindings, Settings},
    time::Millis,
    units::{Level, Milligrams, Millilitres},
};

/// Both valves open.
const OPEN: Valves = Valves { boiler: true, outlet: true };
/// Only the valve in the hot path open.
const HOT: Valves = Valves { boiler: true, outlet: false };

/// Machine with boiler, brew unit, flow meter, guard and mains.
struct Machine {
    /// Demand of the program.
    demand:    Demand,
    /// Flow meter.
    flow:      Stream,
    /// Supervisor.
    guard:     Guard,
    /// Whether water flows while the pump works.
    has_water: bool,
    /// Whether tank and container are in place.
    is_closed: bool,
    /// Last job.
    job:       Job,
    /// Tested actuators.
    machinery: Machinery,
    /// Mains.
    mains:     Mains,
    /// Time.
    now:       Millis,
    /// Last permit.
    permit:    Option<Permit>,
    /// Boiler.
    plant:     Plant,
    /// Last half wave of the pump.
    pumped:    Millis,
    /// Last report.
    report:    Report,
    /// Loads that are on.
    switched:  Switched,
    /// Brew unit.
    unit:      Unit,
    /// Half waves.
    waves:     Waves,
}

impl Machine {
    /// Brew 40 ml of coffee from 10.5 g.
    fn coffee(&mut self) {
        self.demand.heat = Heat::HeatUp(at(95));
        self.stroke(Stroke::Home);
        self.unit.resists = 475;
        let dose = self.order(Grind::Dose(Milligrams::new(10_500)));
        self.demand.grinder = Some(dose);
        self.wait(10_000, dose.job, |report| report.grinder);
        self.demand.grinder = None;
        self.unit.resists = 431;
        self.stroke(Stroke::Press);
        self.wait_ready();
        self.demand.valves = HOT;
        self.demand.heat = Heat::Flow(at(101));
        self.pump(Pattern::Soak, Amount::Volume(Millilitres::new(8)));
        self.demand.heat = Heat::Wet(at(101));
        self.stroke(Stroke::Press);
        self.demand.heat = Heat::Flow(at(101));
        self.pump(Pattern::Full, Amount::Volume(Millilitres::new(40)));
        assert_eq!(self.report.dispensed, Millilitres::new(40), "a coffee");
        self.demand.heat = Heat::Hold(at(90));
        self.demand.valves = Valves::default();
        self.stroke(Stroke::Home);
    }

    /// Create a machine that is ready for a program.
    fn new() -> Self {
        Self {
            demand:    Demand::default(),
            flow:      Stream::default(),
            guard:     Guard::default(),
            has_water: true,
            is_closed: true,
            job:       Job::default(),
            machinery: Machinery::new(&Settings { strokes: stroke(484), ..Settings::default() }),
            mains:     mains(230),
            now:       Millis::START,
            permit:    None,
            plant:     Plant::new(20),
            pumped:    Millis::START,
            report:    Report::default(),
            switched:  Switched::default(),
            unit:      Unit::new(100, 475),
            waves:     Waves::default(),
        }
    }

    /// Get the measurements.
    fn observation(&self) -> Observation {
        Observation {
            boiler:  Some(self.plant.reading()),
            encoder: self.unit.encoder,
            flow:    self.flow.state(),
            inputs:  Inputs {
                container: self.is_closed,
                home: self.unit.home(),
                is_full_sure: true,
                is_low_sure: true,
                pb12: true,
                pressed: self.unit.pressed(),
                tank: self.is_closed,
                ..Inputs::default()
            },
            mains:   self.mains,
        }
    }

    /// Make an order with the next number.
    const fn order<T>(&mut self, task: T) -> Order<T>
    where
        T: Copy,
    {
        self.job = self.job.next();
        Order { job: self.job, task }
    }

    /// Pump and wait for the end.
    fn pump(&mut self, pattern: Pattern, amount: Amount) {
        let water = self.order(Water { amount, pattern });
        self.demand.pump = Some(water);
        self.wait(60_000, water.job, |report| report.pump);
        self.demand.pump = None;
    }

    /// Move the water of a half wave and get its volume in µl.
    fn pump_water(&mut self, pattern: Option<Pattern>) -> i64 {
        let Some(running) = pattern else { return 0 };
        // Steam pressure slows the pump down.
        let volume = if running == Pattern::Steam { 50 } else { 47 };
        self.flow.feed(self.now, running, volume);
        volume.into()
    }

    /// Run for `millis` and get the last outputs.
    fn run(&mut self, millis: u32) -> Outputs {
        (0..millis.strict_div(10)).fold(Outputs::default(), |_, _| self.step())
    }

    /// Prepare the boiler and deliver steam for 20 s.
    fn steam(&mut self) {
        self.demand.heat = Heat::SteamUp(at(145));
        self.demand.valves = HOT;
        // The last report belongs to the last demand.
        self.step();
        self.wait_ready();
        self.demand.heat = Heat::Steam(self.report.heater.raised.unwrap_or(at(145)));
        self.pump(Pattern::SteamStart, Amount::Time(500));
        self.demand.valves = OPEN;
        self.pump(Pattern::Steam, Amount::Time(20_000));
        self.demand.heat = Heat::Hold(at(90));
        self.demand.valves = Valves::default();
        self.run(1_000);
    }

    /// Advance by a half wave and check the rules between the actuators.
    fn step(&mut self) -> Outputs {
        self.now = self.now.after(10);
        let seen = self.observation();
        let (wanted, report) = self.machinery.step(self.now, &seen, &self.demand, self.guard.fault());
        self.report = report;
        if self.now.get().strict_rem(50) == 0 {
            let reading = self.plant.reading();
            let evidence = Evidence {
                boiler:   Some(Sample { at: self.now, reading }),
                level:    wanted.heater,
                flow:     self.flow.state().pulses,
                heat:     self.demand.heat,
                inputs:   seen.inputs,
                mains:    self.mains,
                switched: self.switched,
            };
            self.permit = Some(self.guard.check(self.now, &evidence));
        }
        let outputs = wanted.permitted(self.now, self.permit.as_ref());
        let gates = self.waves.next(&outputs);
        let pattern = outputs.pump.map(|(running, _)| running);
        let is_cooling = matches!(pattern, Some(Pattern::Cool | Pattern::Drain));
        assert!(!gates.brew || !gates.grinder, "grinder and brew unit at {:?}", self.now);
        assert!(!gates.brew || !gates.pump || is_cooling, "pump and brew unit at {:?}", self.now);
        let before = self.switched.valves;
        let has_closed = before.boiler && !outputs.valves.boiler || before.outlet && !outputs.valves.outlet;
        let still = self.now.since(self.pumped);
        assert!(!has_closed || still >= 10, "a valve closed {still} ms after the pump");
        if gates.pump {
            self.pumped = self.now;
        }
        let water = if gates.pump && self.has_water { self.pump_water(pattern) } else { 0 };
        let energy = if gates.heater { 14_000 } else { 0 };
        self.plant.step(10, energy, water, self.demand.heat.is_steam());
        self.unit.step(outputs.brew);
        self.switched = Switched {
            brew:    gates.brew,
            grinder: gates.grinder,
            heater:  self.switched.heater.wrapping_add(gates.heater.into()),
            pump:    pattern,
            valves:  outputs.valves,
        };
        outputs
    }

    /// Move the brew unit and wait for the end.
    fn stroke(&mut self, stroke: Stroke) {
        let movement = self.order(stroke);
        self.demand.brew = Some(movement);
        self.wait(20_000, movement.job, |report| report.brew);
        self.demand.brew = None;
    }

    /// Wait until `progress` shows that `job` is done.
    fn wait(&mut self, millis: u32, job: Job, progress: impl Fn(&Report) -> Progress) {
        let end = self.now.after(millis);
        while !progress(&self.report).is_done(job) {
            self.step();
            assert!(self.now < end, "not done: {:?}, fault {:?}", self.report, self.guard.fault());
        }
    }

    /// Wait until the boiler has its temperature.
    fn wait_ready(&mut self) {
        let end = self.now.after(90_000);
        while !self.report.is_ready {
            self.step();
            assert!(self.now < end, "not ready: {:?}, fault {:?}", self.report, self.guard.fault());
        }
    }
}

#[test]
fn normal_operation_does_not_trip_the_guard() {
    for volts in [207, 230, 253] {
        let mut machine = Machine::new();
        machine.mains = mains(volts);
        machine.coffee();
        machine.steam();
        machine.coffee();
        machine.run(120_000);
        machine.steam();
        machine.run(30_000);
        assert_eq!(machine.guard.fault(), None, "at {volts} V");
    }
}

#[test]
fn an_hour_at_90_degrees_does_not_trip_the_guard() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::Hold(at(90));
    machine.run(3_600_000);
    assert_eq!(machine.guard.fault(), None, "no fault");
    // The law of the original lets the boiler fall a little.
    assert!((70_000_000..=92_000_000).contains(&machine.plant.water), "still at {}", machine.plant.water);
}

#[test]
fn grindings_and_strokes_are_learned() {
    let mut machine = Machine::new();
    machine.stroke(Stroke::Measure);
    let empty = machine.machinery.record();
    assert!(matches!(empty, Some(Record::Strokes(Some(strokes))) if strokes.top > 484), "a new stroke: {empty:?}");
    while machine.machinery.record().is_some() {}
    let before = Settings::default().grindings;
    machine.coffee();
    let mut learned = None;
    while let Some(record) = machine.machinery.record() {
        assert!(!matches!(record, Record::Strokes(_)), "coffee is no empty stroke");
        if let Record::Grindings(grindings) = record {
            learned = Some(grindings);
        }
    }
    let after = learned.unwrap_or(before);
    assert_ne!(after, before, "a new grinding");
    let [newest, _] = after.thickness;
    assert!((30..=50).contains(&newest), "44 edges of coffee: {newest}");
}

#[test]
fn the_default_demand_turns_everything_off() {
    let mut machine = Machine::new();
    machine.run(100);
    machine.demand.heat = Heat::Hold(at(90));
    machine.demand.valves = OPEN;
    let water = machine.order(Water { amount: Amount::Time(60_000), pattern: Pattern::Steam });
    machine.demand.pump = Some(water);
    machine.demand.grinder = Some(machine.order(Grind::Dose(Milligrams::new(10_500))));
    let outputs = machine.run(1_000);
    assert!(outputs.grinder && outputs.pump.is_some() && outputs.heater > Level::OFF, "all on: {outputs:?}");
    machine.demand = Demand::default();
    let last = machine.step();
    assert_eq!(last, Outputs { valves: OPEN, ..Outputs::default() }, "only the valves wait for the pump");
    assert_eq!(machine.step(), Outputs::default(), "all off");
}

#[test]
fn a_fault_of_the_guard_turns_everything_off() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::Flow(at(90));
    let water = machine.order(Water { amount: Amount::Time(60_000), pattern: Pattern::Full });
    machine.demand.pump = Some(water);
    machine.run(1_000);
    let seen = machine.observation();
    let now = machine.now.after(10);
    let (outputs, report) = machine.machinery.step(now, &seen, &machine.demand, Some(Fault::LoadTime));
    assert_eq!(outputs, Outputs::default(), "off at once");
    assert_eq!((report.fault, report.pump), (Some(Fault::LoadTime), Progress::Idle), "stopped");
    machine.now = now;
    assert_eq!(machine.run(1_000), Outputs::default(), "neither job nor heat resume");
}

#[test]
fn the_brew_unit_and_the_pump_wait_for_each_other() {
    let mut machine = Machine::new();
    machine.stroke(Stroke::Home);
    let press = machine.order(Stroke::Press);
    machine.demand.brew = Some(press);
    let water = machine.order(Water { amount: Amount::Time(1_000), pattern: Pattern::Full });
    machine.demand.pump = Some(water);
    machine.demand.grinder = Some(machine.order(Grind::Dose(Milligrams::new(5_000))));
    let outputs = machine.run(500);
    assert_eq!(outputs.brew, Drive::Motor(Direction::Up), "the brew unit moves");
    assert!(outputs.pump.is_none() && !outputs.grinder, "the others wait");
    assert!(matches!(machine.report.pump, Progress::Running(_)), "accepted");
    machine.wait(20_000, water.job, |report| report.pump);
    assert!(machine.report.brew.is_done(Job::default().next().next()), "one after the other");
    machine.demand.grinder = Some(machine.order(Grind::Dose(Milligrams::new(5_000))));
    machine.step();
    let home = machine.order(Stroke::Home);
    machine.demand.brew = Some(home);
    assert_eq!(machine.run(100).brew, Drive::Rest, "the grinder still runs");
    machine.wait(20_000, home.job, |report| report.brew);
}

#[test]
fn an_open_machine_stops_and_does_not_resume() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::Flow(at(90));
    machine.demand.valves = OPEN;
    let water = machine.order(Water { amount: Amount::Time(60_000), pattern: Pattern::Water });
    machine.demand.pump = Some(water);
    machine.run(1_000);
    assert!(machine.switched.pump.is_some(), "hot water flows");
    machine.is_closed = false;
    let outputs = machine.step();
    assert_eq!((outputs.pump, outputs.heater), (None, Level::OFF), "off at once");
    let open = Outputs { valves: OPEN, ..Outputs::default() };
    assert_eq!(machine.run(5_000), open, "only the valves stay as the program wants them");
    machine.is_closed = true;
    assert_eq!(machine.run(5_000), open, "nothing starts by itself");
    machine.demand = Demand { heat: Heat::Hold(at(90)), ..Demand::default() };
    assert!(machine.run(100).heater > Level::OFF, "a new demand works");
}

#[test]
fn the_boiler_stays_warm_while_the_machine_is_open() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::Hold(at(90));
    machine.is_closed = false;
    machine.demand.brew = Some(machine.order(Stroke::Press));
    machine.demand.grinder = Some(machine.order(Grind::Dose(Milligrams::new(5_000))));
    let outputs = machine.run(1_000);
    assert_eq!(outputs, Outputs { heater: outputs.heater, ..Outputs::default() }, "no motor works");
    assert!(outputs.heater > Level::OFF, "the boiler heats");
    machine.demand.heat = Heat::Steam(at(145));
    assert_eq!(machine.run(1_000), Outputs::default(), "but makes no steam");
}

#[test]
fn values_that_a_telegram_changes_replace_the_learned_ones() {
    let mut machine = Machine::new();
    let known = Settings { strokes: stroke(484), ..Settings::default() };
    let new = Settings {
        coasts: Coasts { down: 20, ..known.coasts },
        contents: Contents { count: 1, sum: 800 },
        grindings: Grindings { rate: 200, ..known.grindings },
        strokes: None,
        ..known
    };
    let actuators = &mut machine.machinery;
    actuators.correct(&known, &known);
    assert_eq!(actuators.learned().strokes, known.strokes, "the same values change nothing");
    actuators.correct(&known, &new);
    let expected =
        Learned { coasts: new.coasts, contents: new.contents, grindings: new.grindings, strokes: new.strokes };
    assert_eq!(actuators.learned(), expected, "all values");
    assert_eq!(actuators.record(), None, "nothing is written back");
}

#[test]
fn lost_water_turns_heater_and_pump_off() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::Flow(at(90));
    machine.demand.valves = OPEN;
    let water = machine.order(Water { amount: Amount::Volume(Millilitres::new(500)), pattern: Pattern::Water });
    machine.demand.pump = Some(water);
    machine.run(2_000);
    assert!(machine.step().heater > Level::OFF, "water flows");
    machine.has_water = false;
    // The pause of the pattern has 10 half waves.
    machine.run(590);
    assert_eq!(machine.step().heater, Level::OFF, "within 500 ms and the pause");
    machine.run(4_000);
    let job = machine.job;
    assert_eq!(machine.report.pump, Progress::Failed(job, Fault::NoFlow), "within two windows");
}

#[test]
fn a_dead_heater_trips_the_guard() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::Hold(at(90));
    machine.plant.capacity = 1_000_000;
    machine.run(15_000);
    assert_eq!(machine.report.fault, Some(Fault::NoRise), "no rise");
    assert_eq!(machine.step(), Outputs::default(), "everything is off");
}

#[test]
fn a_stale_demand_turns_everything_off() {
    let demand = Demand { valves: OPEN, ..Demand::default() };
    let mut machine = Machine::new();
    let fresh = Fresh::new(machine.now, demand);
    let mut open = 0_u32;
    for _ in 0_i32..100_i32 {
        machine.demand = fresh.get(machine.now.after(10));
        open = open.strict_add(machine.step().valves.boiler.into());
    }
    assert!((25..=30).contains(&open), "valves open for {open} steps");
}

#[test]
fn outputs_need_a_valid_permit() {
    let all = Outputs {
        brew:    Drive::Relay(Direction::Up),
        grinder: true,
        heater:  Level::FULL,
        pump:    Some((Pattern::Full, Rhythm::new(Pattern::Full, None))),
        valves:  OPEN,
    };
    let mut machine = Machine::new();
    assert_eq!(all.permitted(machine.now, None), Outputs::default(), "no permit yet");
    machine.demand.heat = Heat::Hold(at(90));
    machine.run(100);
    let (now, permit) = (machine.now, machine.permit);
    assert_eq!(all.permitted(now, permit.as_ref()), all, "everything allowed");
    assert_eq!(all.permitted(now.after(400), permit.as_ref()), Outputs::default(), "the guard is silent");
    machine.demand.heat = Heat::Off;
    machine.run(100);
    let without = all.permitted(machine.now, machine.permit.as_ref());
    assert_eq!(without, Outputs { heater: Level::OFF, ..all }, "all but the heater");
}

#[test]
fn water_cools_the_boiler_while_the_unit_presses() {
    let mut machine = Machine::new();
    machine.stroke(Stroke::Home);
    machine.demand.valves = HOT;
    let press = machine.order(Stroke::Press);
    machine.demand.brew = Some(press);
    let water = machine.order(Water { amount: Amount::Time(60_000), pattern: Pattern::Cool });
    machine.demand.pump = Some(water);
    let outputs = machine.run(500);
    assert_eq!(outputs.brew, Drive::Motor(Direction::Up), "the unit moves");
    assert!(outputs.pump.is_some_and(|(pattern, _)| pattern == Pattern::Cool), "and water flows");
    machine.wait(20_000, press.job, |report| report.brew);
    let home = machine.order(Stroke::Home);
    machine.demand.brew = Some(home);
    assert_eq!(machine.run(1_000).brew, Drive::Rest, "the way home waits for the pump");
    machine.demand.pump = None;
    machine.wait(20_000, home.job, |report| report.brew);
}

#[test]
fn only_steam_flows_while_the_grinder_works() {
    let mut machine = Machine::new();
    for (pattern, is_together) in [(Pattern::Steam, true), (Pattern::Full, false), (Pattern::Cool, false)] {
        let grinding = machine.order(Grind::Dose(Milligrams::new(5_000)));
        machine.demand.grinder = Some(grinding);
        machine.run(100);
        let water = machine.order(Water { amount: Amount::Time(4_000), pattern });
        machine.demand.pump = Some(water);
        let outputs = machine.run(500);
        assert_eq!(outputs.pump.is_some(), is_together, "{pattern:?}");
        assert!(outputs.grinder, "it grinds");
        machine.wait(20_000, water.job, |report| report.pump);
        assert!(machine.report.grinder.is_done(grinding.job), "both finished");
        machine.demand = Demand::default();
        machine.run(1_000);
    }
}

#[test]
fn a_litre_of_hot_water_does_not_trip_the_guard() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::HeatUp(at(90));
    machine.wait_ready();
    machine.demand.heat = Heat::Flow(at(90));
    machine.demand.valves = OPEN;
    let water = machine.order(Water { amount: Amount::Volume(Millilitres::new(1_000)), pattern: Pattern::Water });
    machine.demand.pump = Some(water);
    machine.wait(600_000, water.job, |report| report.pump);
    assert_eq!(machine.guard.fault(), None, "no fault");
}

#[test]
fn the_slow_end_of_the_descaling_does_not_trip_the_guard() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::Flow(at(60));
    machine.demand.valves = OPEN;
    let water = machine.order(Water { amount: Amount::Volume(Millilitres::new(400)), pattern: Pattern::Trickle });
    machine.demand.pump = Some(water);
    machine.wait(1_200_000, water.job, |report| report.pump);
    assert_eq!(machine.guard.fault(), None, "no fault");
}

#[test]
fn a_forgotten_stroke_comes_back_with_the_next_measurement() {
    let mut machine = Machine::new();
    machine.machinery.apply(Record::Strokes(None));
    assert_eq!(machine.machinery.record(), None, "the program knows it");
    machine.stroke(Stroke::Press);
    assert_eq!(machine.machinery.record(), None, "a press does not teach it");
    machine.stroke(Stroke::Measure);
    let learned = machine.machinery.record();
    assert!(matches!(learned, Some(Record::Strokes(Some(strokes))) if strokes.top > 470), "{learned:?}");
}

#[test]
fn air_leaves_the_pipes_while_the_unit_moves() {
    let mut machine = Machine::new();
    machine.stroke(Stroke::Press);
    machine.demand.valves = HOT;
    machine.demand.brew = Some(machine.order(Stroke::Park));
    machine.demand.pump = Some(machine.order(Water { amount: Amount::Time(2_000), pattern: Pattern::Drain }));
    let outputs = machine.run(500);
    assert_eq!(outputs.brew, Drive::Motor(Direction::Down), "the unit moves");
    assert!(outputs.pump.is_some(), "the pump works");
}

#[test]
fn an_open_boiler_loses_its_water() {
    let mut machine = Machine::new();
    machine.stroke(Stroke::Home);
    machine.steam();
    assert_eq!(machine.report.heater.evaporation, Evaporation::Steam, "it was above 120 degrees");
    machine.demand.valves = HOT;
    machine.pump(Pattern::Full, Amount::Volume(Millilitres::new(20)));
    assert_ne!(machine.report.heater.evaporation, Evaporation::Steam, "it is full again");
}

#[test]
fn water_past_the_boiler_does_not_fill_it() {
    let mut machine = Machine::new();
    machine.stroke(Stroke::Home);
    machine.steam();
    machine.demand.heat = Heat::Off;
    machine.demand.valves = Valves::default();
    machine.pump(Pattern::Cold, Amount::Volume(Millilitres::new(20)));
    assert_ne!(machine.machinery.evaporation, Evaporation::Steam, "the pipes are full");
    assert_eq!(machine.machinery.boiler, Evaporation::Steam, "the boiler is still dry");
    machine.demand.valves = HOT;
    machine.pump(Pattern::Full, Amount::Volume(Millilitres::new(20)));
    assert_ne!(machine.machinery.boiler, Evaporation::Steam, "now it is full");
}

#[test]
fn the_report_shows_what_the_original_tells() {
    let mut machine = Machine::new();
    machine.demand.heat = Heat::HeatUp(at(90));
    machine.step();
    let boiler = machine.report.heater;
    assert!(boiler.heating > 12_000 && boiler.level == Level::FULL, "a heat-up: {boiler:?}");
    machine.wait_ready();
    let after = machine.report.heater;
    assert_eq!((after.heating, after.level), (0, Level::OFF), "it is over");
    machine.demand.heat = Heat::Flow(at(95));
    machine.demand.valves = OPEN;
    let water = machine.order(Water { amount: Amount::Volume(Millilitres::new(100)), pattern: Pattern::Full });
    machine.demand.pump = Some(water);
    machine.run(3_000);
    assert!((40..=50).contains(&machine.report.heater.flow), "4.7 ml/s: {:?}", machine.report.heater);
    assert!(machine.report.pulses.abs_diff(30_u32) <= 2, "10 pulses per second: {}", machine.report.pulses);
    machine.demand = Demand::default();
    machine.demand.brew = Some(machine.order(Stroke::Home));
    machine.run(300);
    assert_eq!(machine.report.direction, Some(Direction::Down), "the way of the unit");
}

#[test]
fn valves_that_stay_open_between_the_jobs_do_not_trip_the_guard() {
    let mut machine = Machine::new();
    machine.demand.valves = OPEN;
    machine.run(100);
    // 1.8 l, nearly the largest run.
    for _ in 0_i32..18_i32 {
        let water = machine.order(Water { amount: Amount::Volume(Millilitres::new(100)), pattern: Pattern::Full });
        machine.demand.pump = Some(water);
        while !machine.report.pump.is_done(water.job) {
            assert_eq!(machine.step().valves, OPEN, "without a pause");
        }
        machine.run(15_000);
        assert_eq!(machine.guard.fault(), None, "at {:?}", machine.now);
    }
}
