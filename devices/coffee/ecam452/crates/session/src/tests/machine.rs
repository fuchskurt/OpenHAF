//! Simple machine: each actuator finishes its job after a plausible time.

use crate::{Events, Session, ledger::parameter::DESCALING, steps::Step};
use alloc::vec::Vec;
use core::mem;
use ecam_model::{
    command::{Brew, Command, Recipe},
    demand::{Amount, Demand, Grind, Heat, Job, Order, Pattern, Stroke, Valves, Water},
    fault::Fault,
    observation::{Accessory, Inputs, Mains, Observation},
    record::Record,
    report::{Boiler, Evaporation, Progress, Report},
    settings::Settings,
    thermistor::Reading,
    time::Millis,
    units::{Milligrams, Millilitres, Temperature, Volts},
    view::{Function, View},
};

/// Step in ms.
pub const STEP: u32 = 10;
/// Duration of a movement in ms.
const MOVEMENT: u32 = 2_000;
/// Duration of a grinding in ms.
const GRINDING: u32 = 6_000;
/// Time in ms for one millilitre.
const MILLILITRE: u32 = 100;
/// Time in ms for one pulse of the flow meter.
const PULSE: u32 = 47;
/// Time in ms until the tank is empty.
const REST: u32 = 60_000;
/// Duration of a heat-up in ms.
const HEATING: u32 = 4_000;

/// Valves of the way through the brew unit.
pub const BREW_PATH: Valves = Valves { boiler: true, outlet: false };
/// Valves of the way to the outlet.
pub const OUTLET_PATH: Valves = Valves { boiler: true, outlet: true };

/// Last job of an actuator.
#[derive(Clone, Copy, Debug, Default)]
pub struct Actuator {
    /// Number.
    job:   Option<Job>,
    /// Start.
    since: u32,
}

impl Actuator {
    /// Get the progress of an order that takes some ms.
    fn work(&mut self, now: u32, order: Option<(Job, u32)>) -> Progress {
        let Some((job, time)) = order else {
            return Progress::Idle;
        };
        if self.job != Some(job) {
            *self = Self { job: Some(job), since: now };
        }
        if now.saturating_sub(self.since) >= time { Progress::Done(job) } else { Progress::Running(job) }
    }
}

/// Pump with the time of its job in ms.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pump {
    /// Time in which it has worked.
    done:  u32,
    /// Number of the job.
    job:   Option<Job>,
    /// Time that the job takes.
    whole: u32,
}

impl Pump {
    /// Work for a step. Returns the progress.
    fn work(&mut self, order: Option<Order<Water>>, is_stuck: bool) -> Progress {
        let Some(Order { job, task }) = order else { return Progress::Idle };
        if self.job != Some(job) {
            let is_rest = task.amount == Amount::Resume;
            self.job = Some(job);
            if !is_rest {
                (self.done, self.whole) = (0, duration(task.amount));
            }
        } else if !is_stuck {
            self.done = self.done.strict_add(STEP);
        } else {
            // Nothing flows.
        }
        if self.done >= self.whole { Progress::Done(job) } else { Progress::Running(job) }
    }
}

/// Machine around a session.
#[derive(Clone, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "each is a switch of its own")]
pub struct Machine {
    /// Last demand.
    pub demand:      Demand,
    /// Thickness in encoder edges of the last ordered dose.
    pub dose:        u16,
    /// Last frame.
    pub heard:       u32,
    /// Start of the current heat demand.
    pub heated:      (Heat, u32),
    /// Whether hardly any water passes the coffee.
    pub is_clogged:  bool,
    /// Whether the control board sends blocks.
    pub is_linked:   bool,
    /// Whether no actuator makes progress.
    pub is_stuck:    bool,
    /// Whether the control board reports a user.
    pub is_used:     bool,
    /// Whether the build has no loads.
    pub is_watching: bool,
    /// Start of each last job: brew unit and grinder.
    pub jobs:        [Actuator; 2],
    /// Coffee in encoder edges that the next way down does not eject.
    pub leftover:    u16,
    /// Coffee in the brew unit in encoder edges.
    pub loaded:      u16,
    /// Current time.
    pub now:         u32,
    /// Inputs.
    pub observation: Observation,
    /// Pump.
    pub pump:        Pump,
    /// Changes for the EEPROM.
    pub records:     Vec<Record>,
    /// Report of the actuators.
    pub report:      Report,
    /// Session.
    pub session:     Session,
    /// Last view.
    pub view:        View,
}

impl Machine {
    /// Let the actuators work on the demand.
    fn act(&mut self) {
        let Demand { brew, grinder, heat, pump, valves: _ } = self.demand;
        if heat != self.heated.0 {
            self.heated = (heat, self.now);
        }
        let is_hot = heat != Heat::Off && self.since(self.heated.1) >= HEATING && !self.is_stuck;
        self.report.is_ready = is_hot;
        // A boiler that heats up does not cool.
        let is_above = |target| matches!(heat, Heat::HeatUp(_)) && self.report.heater.reading > Some(target);
        if let (true, Some(target)) = (is_hot, heat.target().filter(|&target| !is_above(target))) {
            self.set_boiler(target);
        }
        let now = if self.is_stuck { 0 } else { self.now };
        let [ref mut mover, ref mut miller] = self.jobs;
        self.report.brew = mover.work(now, brew.map(|order| (order.job, MOVEMENT)));
        if let Some(Order { job: _, task: Grind::Dose(dose) }) = grinder {
            self.dose = dose.get().strict_div(237);
        }
        self.report.grinder = miller.work(now, grinder.map(|order| (order.job, GRINDING)));
        self.report.pump = self.pump.work(pump, self.is_stuck);
        self.pour(pump);
        self.evaporate(heat, pump);
        if let (Progress::Done(_), Some(_)) = (self.report.grinder, grinder) {
            self.loaded = self.dose;
        }
        if let (Progress::Done(_), Some(order)) = (self.report.brew, brew) {
            match order.task {
                Stroke::Measure | Stroke::Press => {
                    self.report.position = Some(460);
                    self.report.thickness = Some(self.loaded);
                    if order.task == Stroke::Measure {
                        self.report.stroke = Some(460);
                    }
                    self.observation.inputs.home = false;
                    self.observation.inputs.pressed = true;
                },
                Stroke::Home | Stroke::Park => {
                    self.report.position = Some(0);
                    self.report.thickness = None;
                    self.observation.inputs.home = order.task == Stroke::Home;
                    self.observation.inputs.pressed = false;
                    // The way down ejects the coffee, except what is stuck.
                    self.loaded = mem::take(&mut self.leftover);
                },
                Stroke::Move(_) => {},
            }
        }
    }

    /// Confirm what the machine asks, or take a step.
    pub fn answer(&mut self) { self.step(self.is_asking().then_some(Command::Confirm)); }

    /// Get the step of the running program.
    pub fn at(&self) -> Option<Step> { self.session.running().map(|running| running.step()) }

    /// Check what holds for each demand.
    fn check(&self) {
        let Demand { brew, grinder, heat, pump, valves } = self.demand;
        let inputs = &self.observation.inputs;
        let loads = [brew.is_some(), grinder.is_some(), pump.is_some()];
        // The grinder may work for the coffee after the milk, and water may
        // cool the boiler or fill the circuit while the brew unit moves.
        let is_cooling =
            pump.is_some_and(|order| matches!(order.task.pattern, Pattern::Cool | Pattern::Prime | Pattern::Retry));
        let is_frothing = heat.is_steam() || pump.is_some() || valves != Valves::default();
        let most = if is_cooling || (grinder.is_some() && brew.is_none() && is_frothing) { 2 } else { 1 };
        assert!(loads.into_iter().filter(|&is_on| is_on).count() <= most, "one motor at a time: {:?}", self.demand);
        let is_sensor = matches!(self.report.fault, Some(Fault::BoilerSensor | Fault::NoRise));
        let is_chill = |order: Order<Water>| {
            let Water { amount, pattern } = order.task;
            (pattern, amount) == (Pattern::Full, Amount::Volume(Millilitres::new(5)))
        };
        if is_sensor && inputs.is_closed() && pump.is_some_and(is_chill) {
            let expected = Demand { pump, valves, ..Demand::default() };
            assert_eq!(self.demand, expected, "only cold water");
        } else if self.report.fault.is_some() {
            assert_eq!(self.demand, Demand::default(), "all loads off");
        } else if !inputs.is_closed() {
            assert_eq!(self.demand, Demand { heat, valves, ..Demand::default() }, "nothing moves");
            assert!(!heat.is_steam() && !matches!(heat, Heat::Wet(_)), "still water: {heat:?}");
        } else {
            // Nothing forbids a load.
        }
        if matches!(heat, Heat::Flow(_)) {
            // Without flow it is off.
            assert!(pump.is_some() || self.view.function == Function::Descaling, "heat for flow needs the pump");
        }
        if valves.outlet {
            assert!(!matches!(inputs.accessory, Accessory::None | Accessory::Unknown), "nothing at the outlet");
        }
        assert!(self.view.progress <= 100, "percent");
    }

    /// Get the code of the running beverage, else that of the function.
    pub fn code(&self) -> u8 {
        let beverage = self.session.running().filter(|_| self.view.function == Function::Drink);
        beverage.map_or_else(|| self.view.function.code(), |running| running.beverage().code)
    }

    /// Follow the water that evaporates with the steam. The next water replaces
    /// it.
    fn evaporate(&mut self, heat: Heat, pump: Option<Order<Water>>) {
        let is_filled = matches!(self.report.pump, Progress::Done(_))
            && pump.is_some_and(|order| !matches!(order.task.pattern, Pattern::Steam | Pattern::SteamStart));
        let state = &mut self.report.heater.evaporation;
        if heat.is_steam() {
            *state = Evaporation::Steam;
        } else if is_filled {
            *state = Evaporation::None;
        } else {
            // It stays.
        }
    }

    /// Report a fault of the guard until the user acknowledges it.
    pub fn fail(&mut self, fault: Fault) { self.report.fault = Some(fault); }

    /// Fit an accessory.
    pub const fn fit(&mut self, accessory: Accessory) { self.observation.inputs.accessory = accessory; }

    /// Let the job of an actuator fail and take a step.
    pub fn give_up(&mut self, fault: Fault) {
        let (brew, pump) = (self.demand.brew, self.demand.pump);
        if fault.is_brew_unit() {
            self.report.brew = brew.map_or(Progress::Idle, |order| Progress::Failed(order.job, fault));
        } else {
            self.report.pump = pump.map_or(Progress::Idle, |order| Progress::Failed(order.job, fault));
        }
        self.step(None);
    }

    /// Run for `time` ms.
    pub fn idle(&mut self, time: u32) {
        for _ in 0..time.strict_div(STEP) {
            self.step(None);
        }
    }

    /// Whether the program waits for the user.
    pub const fn is_asking(&self) -> bool { self.view.question.is_some() }

    /// Whether the machine waits for a program or is in standby.
    pub const fn is_idle(&self) -> bool { matches!(self.view.function, Function::Ready | Function::Standby) }

    /// Create a machine that waits for mains, with a hot boiler.
    pub fn new(settings: &Settings) -> Self {
        let inputs = Inputs { container: true, home: true, pb12: true, tank: true, ..Inputs::default() };
        let mains = Mains { half_wave: Some(10_000), voltage: Some(Volts::new(230)) };
        Self {
            demand:      Demand::default(),
            dose:        0,
            heard:       0,
            heated:      (Heat::Off, 0),
            is_clogged:  false,
            is_linked:   true,
            is_stuck:    false,
            is_used:     false,
            is_watching: false,
            jobs:        [Actuator::default(); 2],
            leftover:    0,
            loaded:      0,
            now:         0,
            observation: Observation { boiler: None, inputs, mains, ..Observation::default() },
            report:      Report {
                boiler: Some(Temperature::from_degrees(20)),
                heater: Boiler { reading: Some(Reading::at(Temperature::from_degrees(20))), ..Boiler::default() },
                stroke: settings.empty_stroke(),
                ..Report::default()
            },
            pump:        Pump::default(),
            records:     Vec::new(),
            session:     Session::new(settings),
            view:        View::default(),
        }
    }

    /// Count the water.
    fn pour(&mut self, pump: Option<Order<Water>>) {
        if pump.is_none() || self.is_stuck {
            return;
        }
        let poured = self.pump.done.strict_div(MILLILITRE);
        self.report.dispensed = Millilitres::new(poured.saturating_cast());
        if !self.is_clogged {
            self.report.pulses = self.pump.done.strict_div(PULSE).saturating_cast();
        }
        self.observation.flow.pulses =
            self.observation.flow.pulses.wrapping_add(u32::from(self.now.is_multiple_of(200)));
    }

    /// Press the power key and release it, and wait for the auxiliary supply
    /// in standby.
    pub fn press_key(&mut self) {
        let was_off = self.view.function == Function::Standby;
        self.observation.inputs.key = true;
        self.idle(300);
        self.observation.inputs.key = false;
        self.observation.inputs.is_clicked = true;
        self.step(None);
        self.observation.inputs.is_clicked = false;
        if was_off {
            self.idle(130);
        }
    }

    /// Create a machine that is ready.
    pub fn ready() -> Self {
        let mut machine = Self::new(&Settings::default());
        machine.idle(1_000);
        machine.start(0x6A, None);
        machine.run_until("ready", |seen| seen.view.function == Function::Ready);
        machine
    }

    /// Run until `is_done`, at most for 6 hours.
    pub fn run_until(&mut self, what: &str, is_done: impl Fn(&Self) -> bool) {
        for _ in 0_u32..2_160_000 {
            if is_done(self) {
                return;
            }
            self.step(None);
        }
        assert!(is_done(self), "never reached: {what}, but {:?} of {:?}", self.view, self.session);
    }

    /// Send a command and take a step.
    pub fn send(&mut self, command: Command) { self.step(Some(command)); }

    /// Heat the boiler to `reading` at once.
    pub fn set_boiler(&mut self, reading: Reading) {
        self.report.boiler = Some(reading.temperature());
        self.report.heater.reading = Some(reading);
    }

    /// Put tank and grounds container into place or take them out.
    pub const fn set_closed(&mut self, is_closed: bool) {
        self.observation.inputs.tank = is_closed;
        self.observation.inputs.container = is_closed;
    }

    /// Get the ms since `start`.
    const fn since(&self, start: u32) -> u32 { self.now.strict_sub(start) }

    /// Start the beverage with a `code` and a recipe, or the program with this
    /// code, and take a step.
    pub fn start(&mut self, code: u8, recipe: Option<Recipe>) {
        self.send(recipe.map_or_else(
            || Command::Run(Function::from_code(code).unwrap_or_default()),
            |own| Command::Brew(Brew { code, drink: 1, recipe: own }),
        ));
    }

    /// Take a step.
    pub fn step(&mut self, command: Option<Command>) {
        self.now = self.now.strict_add(STEP);
        if self.is_linked {
            self.heard = self.now;
        }
        let events = Events { command, heard: Millis::new(self.heard.into()), is_user_active: self.is_used };
        let acknowledged = self.session.acknowledged();
        let (demand, view) = if self.is_watching {
            self.session.watch(Millis::new(self.now.into()), &self.observation, &self.report, events)
        } else {
            self.session.step(Millis::new(self.now.into()), &self.observation, &self.report, events)
        };
        if self.session.acknowledged() != acknowledged {
            self.report.fault = self.report.fault.filter(|fault| fault.is_permanent());
        }
        self.demand = demand;
        self.view = view;
        self.check();
        self.act();
        while let Some(record) = self.session.record() {
            if let Record::Set(parameter, value) = record
                && parameter == DESCALING
            {
                self.session.configure(&Settings { is_descaling: value != 0, ..self.session.settings() });
            }
            self.records.push(record);
        }
    }
}

/// Get the time in ms that the pump needs.
fn duration(amount: Amount) -> u32 {
    match amount {
        Amount::Rest | Amount::Resume => REST,
        Amount::Time(time) => time,
        Amount::Volume(volume) => u32::from(volume.get()).strict_mul(MILLILITRE),
    }
}

/// Recipe of a coffee of 40 ml with 10.5 g.
pub fn espresso() -> Recipe {
    Recipe { coffee: Millilitres::new(40), cups: 1, dose: Some(Milligrams::new(10_500)), ..Recipe::default() }
}

/// Whether a load or a valve is on.
pub fn is_off(demand: &Demand) -> bool { *demand == Demand::default() }

/// Whether pump, grinder and brew unit are off.
pub const fn is_still(demand: &Demand) -> bool {
    demand.brew.is_none() && demand.grinder.is_none() && demand.pump.is_none()
}

/// Whether heater, pump, grinder and brew unit are off.
pub fn are_motors_off(demand: &Demand) -> bool {
    let Demand { brew, grinder, heat, pump, valves: _ } = *demand;
    brew.is_none() && grinder.is_none() && pump.is_none() && heat == Heat::Off
}
