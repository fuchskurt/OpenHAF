//! State of the machine: standby, ready or a running program.

mod storage;

use crate::{
    beverage::{Beverage, is_cleaning},
    chamber,
    grounds::Grounds,
    input::{Events, Link, QUIET},
    ledger::{Ledger, Tariff, parameter},
    meter::{Meter, Use},
    panel::Panel,
    phase::{Codes, STORING},
    program::{Course, Program, start},
    running::{Amounts, Due, Exit, Jobs, Memory, Moment, NOTICE, Notice, Request, Running},
    steps::{
        Context,
        Step,
        Supply,
        cleaning::Cleaning,
        coffee::{Strength, cooled, started},
        descale::{Bath, Descale, Solution},
        empty::Empty,
        exercise::Exercise,
        fill::Fill,
        filter::Filter,
        flush::{Flush, Position, Purpose},
        repair::{Repair, Trouble},
    },
};
use ecam_model::{
    command::{Action, Command, Recipe},
    demand::{Demand, Heat, Order, Stroke, Valves},
    fault::Fault,
    observation::{Accessory, Observation},
    record::Record,
    report::{Progress, Report},
    settings::{Contents, Settings, Storage},
    thermistor::Reading,
    time::Millis,
    units::{Millilitres, Temperature},
    view::{Alarm, Alarms, Question, View, Warmth},
};

/// Code of the rinse.
const RINSE: u8 = 0x6D;
/// Code of the cleaning of the milk circuit.
const CLEANING: u8 = 0x6E;
/// Code of the descaling.
const DESCALING: u8 = 0x6F;
/// Code of the activation of the water filter.
const FILTER: u8 = 0x71;
/// Code for the settings of the factory.
const RESTORE: u8 = 0x72;
/// Code of the emptying.
const EMPTYING: u8 = 0x74;
/// Code for the settings of the radio module.
const RESET: u8 = 0x76;
/// Code of the removal of the brew unit.
const EXERCISE: u8 = 0x79;
/// Code of the service.
const SERVICE: u8 = 0x65;
/// Code for switching on.
const SWITCH_ON: u8 = 0x6A;
/// Code for switching off.
const SWITCH_OFF: u8 = 0x6B;
/// Code of standby.
const STANDBY: u8 = 0x69;
/// Code of the ready machine.
const READY: u8 = 0x67;

/// Number of the action that leaves the rinse before a beverage out.
const SKIP: u8 = 9;

/// Time in ms with valid mains before the machine starts.
const MAINS_CHECK: u32 = 250;
/// Longest time in ms in which an acknowledged fault is still reported, the
/// time for an answer.
const CLEARING: u32 = QUIET;
/// Temperature of the waiting boiler.
const HOLDING: Temperature = Temperature::from_degrees(90);
/// Temperature of the waiting boiler that saves energy.
const SAVING: Temperature = Temperature::from_degrees(50);
/// Time in ms after a change of the accessory or the grounds container before
/// the ready machine heats again.
const SETTLING: u32 = 250;
/// Time in ms in standby before the auxiliary supply turns off, and the longest
/// one for the control board to start.
const DROWSING: u32 = 10_000;
/// Time in ms with the auxiliary supply before a program starts.
const WAKING: u32 = 100;
/// Reading of a boiler, 48 °C, that is too cold to leave the first rinse out.
const COLD: Reading = Reading::new(211);
/// Shortest time in minutes until the machine turns itself off, and the time in
/// ms after it in which a warm machine needs no rinse.
const SHORT_REST: (u16, u32) = (14, 840_000);
/// Error of a recipe that does not stop [`Action::StartChecked`]: it needs more
/// water than the tank holds.
const TOO_LARGE: u8 = 0x10;
/// Beverage of the programs without one.
const NO_BEVERAGE: Beverage = Beverage {
    code:   0,
    recipe: Recipe {
        coffee:       Millilitres::ZERO,
        aroma:        0,
        coffee_first: false,
        cups:         0,
        dose:         None,
        is_double:    false,
        is_fixed:     false,
        milk:         0,
        pre_rinse:    false,
        profile:      0,
        size:         0,
        tea:          0,
        to_go:        0,
        water:        Millilitres::ZERO,
    },
};

/// Machine that waits for a command with a warm boiler.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Ready {
    /// Movement of the brew unit to its home switch, before the boiler heats.
    home:    Option<Order<Stroke>>,
    /// Last change of the accessory or the grounds container, after which the
    /// boiler pauses.
    touched: Option<Millis>,
    /// Milk container at the outlet.
    vessel:  Vessel,
}

/// Milk container of the ready machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Vessel {
    /// It was turned to be cleaned, but water is missing or a fault is open.
    Delayed,
    /// Milk could flow with the last accessory.
    Fitted,
    /// None, or one that has been in the cleaning position before.
    None,
}

/// Depth of the standby.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sleep {
    /// The control board works.
    Awake,
    /// The auxiliary supply is off.
    Deep,
    /// The auxiliary supply turns off soon.
    Drowsy,
    /// Tank or grounds container were taken out.
    Open,
    /// The control board starts, then this follows.
    Waking(Wake),
}

/// Reason to leave standby.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wake {
    /// The user turns the machine on.
    On,
    /// The rinse that was put off follows.
    Rinse,
}

/// Settings that are reset.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reset {
    /// Those of the user, which the EEPROM has. Later changes do not matter.
    Kept,
    /// Those of the radio module.
    Radio,
    /// Those of the user.
    User,
}

/// State of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::large_enum_variant, reason = "there is no heap, and the machine has one state")]
enum State {
    /// Ready for a beverage.
    Ready(Ready),
    /// Resets settings since this time.
    Reset(Reset, Millis),
    /// Runs a program.
    Running(Running),
    /// Off since this time.
    Standby(Sleep, Millis),
    /// Waits for valid mains, which it has had since this time.
    Start(Option<Millis>),
}

/// Request of the user.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wish {
    /// Continue, or end the part.
    Confirm,
    /// Start a program.
    Launch(Command),
    /// More of the same.
    More,
    /// Nothing.
    None,
    /// Turn the machine off.
    Off,
    /// Turn the machine on.
    On,
    /// Press of the power key.
    Power,
    /// Leave the rinse out that a beverage asks for.
    Skip,
    /// Turn the auxiliary supply off.
    Sleep,
    /// End the program.
    Stop,
}

impl Wish {
    /// Create from the inputs. The key counts more than a command.
    const fn new(is_key: bool, received: Option<Command>) -> Self {
        if is_key {
            return Self::Power;
        }
        let Some(command) = received else { return Self::None };
        match (command.action, command.code) {
            // There is no menu of the service.
            (_, SERVICE) => Self::None,
            (Action::Confirm, STANDBY) => Self::Sleep,
            (Action::More, _) => Self::More,
            (Action::Confirm, _) => Self::Confirm,
            (Action::Stop, _) => Self::Stop,
            (Action::Learn | Action::Start | Action::StartChecked, SWITCH_ON) => Self::On,
            (Action::Learn | Action::Start | Action::StartChecked, SWITCH_OFF) => Self::Off,
            (Action::Learn | Action::Start | Action::StartChecked, _) => Self::Launch(command),
            (Action::None, _) if command.number == SKIP => Self::Skip,
            (Action::Check | Action::None, _) => Self::None,
        }
    }

    /// Get the request to a running program.
    const fn request(self) -> Request {
        match self {
            Self::None | Self::On => Request::None,
            Self::Confirm | Self::Sleep => Request::Confirm,
            Self::Launch(_) => Request::Restart,
            Self::More => Request::More,
            Self::Off => Request::Off,
            Self::Power => Request::Key,
            Self::Skip => Request::Skip,
            Self::Stop => Request::Stop,
        }
    }
}

/// Programs of the machine. It turns measurements and commands into the demand
/// for the actuators and the view for the control board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Session {
    /// Number of the acknowledgements.
    acknowledged: u8,
    /// Last acknowledgement.
    clearing:     Option<Millis>,
    /// Whether the user was asked to clean the milk container that is in the
    /// cleaning position.
    has_asked:    bool,
    /// What stays when a program ends.
    memory:       Memory,
    /// Energy and time.
    meter:        Meter,
    /// Program that a fault interrupted.
    origin:       Option<Running>,
    /// Whether switching off was put off because tank or grounds container were
    /// missing.
    owes_rinse:   bool,
    /// Inputs with memory.
    panel:        Panel,
    /// Amounts of the last beverage.
    poured:       Amounts,
    /// End of the time in which a warm machine needs no rinse.
    rested:       Option<Millis>,
    /// Settings.
    settings:     Settings,
    /// State of the machine.
    state:        State,
    /// Fault that the user has not acknowledged.
    trouble:      Option<Fault>,
    /// Whether tank and grounds container were in place in the last step.
    was_closed:   bool,
}

impl Session {
    /// Let the user acknowledge the fault that the view has shown.
    fn acknowledge(&mut self, now: Millis, wish: Wish) {
        if wish == Wish::None || self.trouble.is_none_or(Fault::is_permanent) {
            return;
        }
        self.clear(now);
    }

    /// Get a number that changes when the user acknowledges a fault. The guard
    /// and the actuators then clear their faults, except the permanent ones.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn acknowledged(&self) -> u8 { self.acknowledged }

    /// Get the next state.
    fn advance(&mut self, moment: &Moment<'_>, wish: Wish) -> State {
        let now = moment.now;
        match self.state {
            State::Start(_) if moment.observation.mains.half_wave.is_none() => State::Start(None),
            State::Start(None) => State::Start(Some(now)),
            // A new machine asks for its first filling by itself.
            State::Start(Some(since)) if now.since(since) >= MAINS_CHECK && self.memory.is_new => self.fill(moment),
            State::Start(Some(since)) if now.since(since) >= MAINS_CHECK => self.sleep(now, Sleep::Awake),
            State::Ready(_) | State::Reset(_, _) | State::Running(_)
                if moment.link == Link::Lost || self.panel.has_outage(now) =>
            {
                self.sleep(now, Sleep::Awake)
            },
            State::Reset(reset, since) => self.reset(moment, wish, reset, since),
            State::Ready(ready) => self.wait(moment, wish, ready),
            State::Running(running)
                if running.is_open_for_reset() && matches!(wish, Wish::Launch(command) if command.code == RESET) =>
            {
                self.restore_radio();
                State::Reset(Reset::Radio, now)
            },
            State::Running(mut running) => {
                let exit = running.advance(moment, &mut self.memory);
                if matches!(running.program(), Program::Cleaning | Program::SwitchOn) {
                    self.has_asked = is_cleaning(moment.observation.inputs.accessory);
                }
                self.poured = running.poured();
                exit.map_or(State::Running(running), |end| self.leave(moment, &running, end))
            },
            State::Standby(sleep, since) => self.rest(moment, wish, sleep, since),
            State::Start(_) => self.state,
        }
    }

    /// Get the alarms.
    fn alarms(&self, moment: &Moment<'_>) -> Alarms {
        let ledger = &self.memory.ledger;
        let now = moment.now;
        let inputs = &moment.observation.inputs;
        let fault = moment.fault.or(self.trouble);
        let is_awake = !matches!(self.state, State::Standby(_, _) | State::Start(_));
        let is_dry = matches!(self.state, State::Running(running) if running.is_dry());
        let has_notice =
            |alarm| self.memory.notice.is_some_and(|notice| notice.alarm == alarm && now.since(notice.since) < NOTICE);
        let is_out_of_beans =
            matches!(self.state, State::Running(running) if matches!(running.step(), Step::Refill(Supply::Beans)));
        let needs_service = fault
            .is_some_and(|known| known.is_permanent() || matches!(known, Fault::BrewSwitches | Fault::LoadTime))
            || (!inputs.pb12 && inputs.is_water_low);
        let mut alarms = Alarms::default();
        for (alarm, is_on) in [
            (Alarm::WaterLow, inputs.is_water_low),
            (
                Alarm::GroundsFull,
                self.memory.grounds.is_due(now)
                    && (matches!(self.state, State::Ready(_)) || self.is_running(Program::SwitchOn)),
            ),
            (Alarm::Descale, ledger.is_scaled()),
            (Alarm::Filter, ledger.is_filter_used()),
            (Alarm::TooFine, has_notice(Alarm::TooFine)),
            (Alarm::Service, (is_awake || self.trouble == Some(Fault::LoadTime)) && needs_service),
            (Alarm::BoilerSensor, fault.is_some_and(Fault::is_permanent)),
            (Alarm::TooMuchCoffee, has_notice(Alarm::TooMuchCoffee)),
            (Alarm::BrewUnit, fault.is_some_and(Fault::is_brew_unit)),
            (Alarm::WaterCircuit, is_dry || matches!(fault, Some(Fault::NoFlow | Fault::TankEmpty))),
            (Alarm::TankMissing, !inputs.tank),
            (Alarm::MilkDirty, is_awake && self.memory.has_milk),
            (Alarm::Usual, inputs.pb12),
            (Alarm::BrewUnitMissing, self.is_running(Program::Repair(Trouble::Missing))),
            (Alarm::Waiting, is_out_of_beans),
        ] {
            alarms.set(alarm, is_on);
        }
        alarms
    }

    /// Clean the milk circuit.
    fn clean(&mut self, moment: &Moment<'_>) -> State {
        self.run(moment, Program::Cleaning, Step::Cleaning(Cleaning::Warm), NO_BEVERAGE)
    }

    /// Clear the fault that the user knows.
    const fn clear(&mut self, now: Millis) {
        self.trouble = None;
        self.clearing = Some(now);
        self.acknowledged = self.acknowledged.wrapping_add(1);
    }

    /// Take changed `settings`. The counters keep their values.
    #[inline]
    pub fn configure(&mut self, settings: &Settings) {
        self.panel.configure(settings);
        self.memory.ledger.configure(settings);
        if settings.is_new != self.settings.is_new {
            self.memory.is_new = settings.is_new;
        }
        if settings.is_first_rinse != self.settings.is_first_rinse {
            self.memory.is_first_rinse = settings.is_first_rinse;
        }
        if settings.is_saving != self.settings.is_saving {
            self.memory.is_saving = settings.is_saving;
        }
        if settings.is_descaling != self.settings.is_descaling {
            if settings.is_descaling != self.memory.is_descaling {
                self.memory.bath = Bath::restored(settings.is_descaling);
            }
            self.memory.is_descaling = settings.is_descaling;
        }
        self.settings = *settings;
    }

    /// Get what the steps of a new program are told.
    fn context(&self, moment: &Moment<'_>, beverage: Beverage) -> Context {
        let (observation, report) = (moment.observation, moment.report);
        let memory = &self.memory;
        // The short rest does not leave out a rinse that coffee needs.
        let is_cool = memory.is_brewed
            || report.heater.reading.is_none_or(|shown| shown < COLD)
            || self.rested.is_none_or(|end| moment.now >= end);
        let is_due = match memory.due {
            Due::Always => true,
            Due::Never => false,
            Due::Usual => memory.warmth != Warmth::Hot && is_cool,
        };
        Context {
            accessory: observation.inputs.accessory,
            began: report.heater.reading,
            beverage,
            boiler: report.heater.reading,
            evaporation: report.heater.evaporation,
            has_rinse: self.settings.has_rinse,
            is_after_milk: false,
            is_before_coffee: false,
            is_before_milk: false,
            is_brewed: memory.is_brewed,
            is_disposing: false,
            is_first_rinse: memory.is_first_rinse,
            is_home: observation.inputs.home,
            is_leaving: self.origin.is_some_and(|before| before.turns_off()),
            is_pressed: observation.inputs.pressed,
            is_rinse_due: is_due || memory.is_first_rinse,
            is_storable: moment.is_storable,
            is_stored: moment.is_stored,
            is_thrown: false,
            is_water_low: observation.inputs.is_water_low,
            needs_stroke: report.stroke.is_none() || memory.was_opened,
            position: report.position,
            pumped: Millilitres::ZERO,
            raised: report.heater.raised,
            steam: Reading::default(),
            strength: Strength::new(self.settings.coffee_temperature),
            stroke: report.stroke,
            thickness: report.thickness,
            waited: 0,
            warmth: memory.warmth,
        }
    }

    /// Take over a content of the grounds container that a telegram has changed
    /// from the settings `known` to `new` ones.
    #[inline]
    pub const fn correct(&mut self, known: &Settings, new: &Settings) {
        if new.grounds != known.grounds {
            self.memory.grounds.correct(new.grounds);
        }
    }

    /// Get the demand. In an open machine only heater and valves work.
    fn demand(&self, moment: &Moment<'_>) -> Demand {
        let inputs = &moment.observation.inputs;
        if self.panel.has_outage(moment.now) {
            return Demand::default();
        }
        if let State::Running(running) = self.state
            && running.is_chilling()
        {
            return running.demand(moment.now);
        }
        if moment.report.fault.is_some() {
            return Demand::default();
        }
        let demand = match self.state {
            State::Ready(Ready { home: Some(order), touched: _, vessel: _ }) => {
                Demand { brew: Some(order), ..Demand::default() }
            },
            State::Ready(ready) if ready.is_settled(moment.now) && self.trouble.is_none() => {
                Demand { heat: self.holding(inputs.accessory), ..Demand::default() }
            },
            State::Running(running) => {
                let mut demand = running.demand(moment.now);
                if matches!(inputs.accessory, Accessory::None | Accessory::Unknown) && demand.valves.outlet {
                    demand.valves = Valves::default();
                    demand.heat = Heat::Off;
                    demand.pump = None;
                }
                demand
            },
            State::Ready(_) | State::Reset(_, _) | State::Standby(_, _) | State::Start(_) => Demand::default(),
        };
        if inputs.is_closed() {
            demand
        } else {
            Demand { heat: demand.heat, valves: demand.valves, ..Demand::default() }
        }
    }

    /// End the program and turn the machine off. Without tank or grounds
    /// container the rinse follows when they are back.
    fn depart(&mut self, moment: &Moment<'_>) -> State {
        if moment.is_closed() {
            return self.switch(moment, Purpose::SwitchOff);
        }
        self.owes_rinse = true;
        self.sleep(moment.now, Sleep::Awake)
    }

    /// Start the descaling, or go on with one that was not finished.
    fn descale(&mut self, moment: &Moment<'_>) -> State {
        let is_low = moment.observation.inputs.is_water_low;
        let step = if self.memory.is_descaling { Descale::resumed(self.memory.bath, is_low) } else { Descale::Start };
        self.run(moment, Program::Descaling, Step::Descale(step), NO_BEVERAGE)
    }

    /// Go to a deeper standby with the time and the control board, or back when
    /// the user opens and closes the machine.
    const fn doze(&mut self, moment: &Moment<'_>, wish: Wish, sleep: Sleep, since: Millis) -> State {
        let now = moment.now;
        let is_opened = !moment.is_closed() && self.was_closed;
        let is_refitted = moment.is_closed() && !self.was_closed;
        match (sleep, wish) {
            (Sleep::Deep | Sleep::Drowsy, _) if is_opened => State::Standby(Sleep::Open, now),
            (Sleep::Open, _) if is_refitted || moment.is_idle => self.sleep(now, Sleep::Awake),
            (Sleep::Awake, Wish::Sleep) => State::Standby(Sleep::Drowsy, now),
            (Sleep::Drowsy, _) if now.since(since) >= DROWSING => State::Standby(Sleep::Deep, now),
            _ => State::Standby(sleep, since),
        }
    }

    /// Start the first filling.
    fn fill(&mut self, moment: &Moment<'_>) -> State {
        self.owes_rinse = false;
        self.memory.ledger.push(Record::Contents(Contents::default()));
        self.run(moment, Program::Filling, Step::Fill(Fill::Ask), NO_BEVERAGE)
    }

    /// Get the use of the boiler while the machine is ready.
    const fn holding(&self, accessory: Accessory) -> Heat {
        let has_milk = matches!(accessory, Accessory::HotMilk | Accessory::ColdMilk) || is_cleaning(accessory);
        Heat::Hold(Reading::at(if self.memory.is_saving && !has_milk { SAVING } else { HOLDING }))
    }

    /// Whether `program` runs.
    fn is_running(&self, program: Program) -> bool {
        matches!(self.state, State::Running(running) if running.program() == program)
    }

    /// Whether the EEPROM has the changes of a reset that began at `since`.
    const fn is_written(moment: &Moment<'_>, since: Millis) -> bool { moment.now.since(since) > 0 && moment.is_stored }

    /// Keep the notice while its beverage runs, and end it with the first other
    /// program.
    fn keep_notice(&mut self, now: Millis) {
        match self.state {
            State::Ready(_) => {},
            State::Running(running) if matches!(running.program(), Program::Beverage(_)) => {
                self.memory.notice = self.memory.notice.map(|notice| Notice { since: now, ..notice });
            },
            State::Reset(_, _) | State::Running(_) | State::Standby(_, _) | State::Start(_) => {
                self.memory.notice = None;
            },
        }
    }

    /// Start the program of `command`, `None` if something forbids it.
    fn launch(&mut self, moment: &Moment<'_>, command: Command) -> Option<State> {
        if moment.report.fault.is_some() {
            return None;
        }
        self.poured = Amounts::default();
        if self.memory.is_descaling && command.code != RESTORE {
            // The solution must not get into a cup.
            return Some(self.descale(moment));
        }
        match command.code {
            RINSE => {
                let step = Step::Flush(Flush::new(Purpose::Rinse));
                Some(self.run(moment, Program::Rinse, step, NO_BEVERAGE))
            },
            DESCALING => Some(self.descale(moment)),
            EMPTYING => Some(self.run(moment, Program::Emptying, Step::Empty(Empty::START), NO_BEVERAGE)),
            EXERCISE => Some(self.run(moment, Program::Exercise, Step::Exercise(Exercise::Home), NO_BEVERAGE)),
            FILTER => Some(self.run(moment, Program::Filter, Step::Filter(Filter::Wash), NO_BEVERAGE)),
            RESTORE => {
                self.memory.ledger.restore()?;
                Some(State::Reset(Reset::User, moment.now))
            },
            CLEANING if is_cleaning(moment.observation.inputs.accessory) => Some(self.clean(moment)),
            code => {
                let mut beverage = Beverage::new(code, command.recipe)?;
                beverage.recipe.pre_rinse = beverage.needs_rinse(self.memory.chamber.get());
                let part = beverage.part(0)?;
                let is_permitted = command.action != Action::StartChecked || command.errors & !TOO_LARGE == 0;
                let program =
                    Program::Beverage(Course { index: 0, is_learning: command.action == Action::Learn });
                is_permitted.then(|| {
                    self.memory.notice = None;
                    self.run(moment, program, start(part, self.memory.is_loaded), beverage)
                })
            },
        }
    }

    /// Get the state after the end of a program.
    fn leave(&mut self, moment: &Moment<'_>, running: &Running, exit: Exit) -> State {
        let program = running.program();
        let origin = self.origin.take();
        let is_leaving = running.turns_off() || origin.is_some_and(|before| before.turns_off());
        match exit {
            // The rinse follows when the control board is back.
            Exit::Left if running.is_leaving() => {
                self.owes_rinse = true;
                self.sleep(moment.now, Sleep::Awake)
            },
            Exit::Done | Exit::Left => {
                if let Program::Repair(trouble) = program {
                    if exit == Exit::Done {
                        self.trouble = None;
                    }
                    return self.resume(moment, origin.as_ref(), trouble, exit);
                }
                if matches!(program, Program::SwitchOn) && exit == Exit::Done {
                    self.memory.chamber.forget_cold();
                    self.memory.due = Due::Usual;
                    if self.memory.is_first_rinse {
                        self.memory.is_first_rinse = false;
                        self.memory.ledger.push(Record::ClearBits(parameter::FIRST_RINSE, 1));
                    }
                }
                self.ready(moment, matches!(program, Program::Cleaning | Program::SwitchOn))
            },
            Exit::Fault(fault) => {
                self.trouble = Some(fault);
                self.memory.is_misfit = matches!(fault, Fault::BrewMissing | Fault::BrewOvershoot);
                let is_repair = matches!(program, Program::Repair(_));
                self.origin = if is_repair { origin } else { Some(*running) };
                let trouble = match fault {
                    Fault::BrewBlocked => Trouble::Blocked,
                    // The original waits for ever after most of these.
                    Fault::BrewMissing
                    | Fault::BrewOvershoot
                    | Fault::BrewStall
                    | Fault::BrewSwitches
                    | Fault::BrewTimeout
                    | Fault::BrewTries => Trouble::Missing,
                    Fault::NoFlow | Fault::TankEmpty => Trouble::NoWater,
                    Fault::BoilerSensor
                    | Fault::HeaterStuck
                    | Fault::HeaterTime
                    | Fault::LoadTime
                    | Fault::NoRise
                    | Fault::OverTemperature => {
                        self.origin = None;
                        // No beverage may follow with solution in the circuit
                        // or without water.
                        if is_leaving || self.memory.is_descaling || program.leaves_off() {
                            return self.sleep(moment.now, Sleep::Awake);
                        }
                        return self.ready(moment, false);
                    },
                };
                self.mend(moment, trouble)
            },
            Exit::Off => {
                if moment.is_idle {
                    self.rest_warm(moment.now);
                } else if matches!(program, Program::Beverage(_) | Program::Rinse) {
                    self.rest_briefly(moment.now);
                } else {
                    // The machine may not have rinsed since it was switched on.
                }
                // These programs turn the machine off as soon as it is closed.
                let is_waiting =
                    matches!(program, Program::Descaling | Program::Emptying | Program::Exercise | Program::SwitchOn);
                if is_waiting { self.switch(moment, Purpose::SwitchOff) } else { self.depart(moment) }
            },
            Exit::On => self.turn_on(moment),
            Exit::Standby => self.sleep(moment.now, Sleep::Awake),
        }
    }

    /// Start the repair of `trouble`.
    fn mend(&mut self, moment: &Moment<'_>, trouble: Trouble) -> State {
        if trouble == Trouble::Blocked {
            self.memory.grounds.fill(&mut self.memory.ledger);
        }
        let tariff = self.origin.map_or(Tariff::Plain, |before| before.repair_tariff());
        let context = self.context(moment, NO_BEVERAGE);
        let step = Step::Repair(Repair::first(trouble, &context));
        let running = Running::new(moment.now, Program::Repair(trouble), step, context, &mut self.memory);
        State::Running(running.with_tariff(tariff))
    }

    /// Create the session of a machine with `settings`.
    #[inline]
    #[must_use = "the session is only made"]
    pub fn new(settings: &Settings) -> Self {
        Self {
            acknowledged: 0,
            clearing:     None,
            has_asked:    false,
            memory:       Memory {
                bath: Bath::restored(settings.is_descaling),
                chamber: chamber::Heat::default(),
                grounds: Grounds::new(settings),
                is_descaling: settings.is_descaling,
                is_first_rinse: settings.is_first_rinse,
                is_new: settings.is_new,
                is_saving: settings.is_saving,
                jobs: Jobs::default(),
                ledger: Ledger::new(settings),
                ..
            },
            meter:        Meter::default(),
            origin:       None,
            owes_rinse:   false,
            panel:        Panel::new(settings),
            poured:       Amounts::default(),
            rested:       None,
            settings:     *settings,
            state:        State::Start(None),
            trouble:      None,
            was_closed:   true,
        }
    }

    /// Get the state of a machine that is ready. `has_asked` tells that a milk
    /// container in the cleaning position is no reason for a question.
    fn ready(&mut self, moment: &Moment<'_>, has_asked: bool) -> State {
        if self.memory.is_new {
            // The boiler has no water.
            return self.sleep(moment.now, Sleep::Awake);
        }
        let memory = &mut self.memory;
        let inputs = &moment.observation.inputs;
        if inputs.is_water_low {
            memory.grounds.combine(&mut memory.ledger);
        }
        memory.ledger.share();
        memory.was_opened = false;
        self.has_asked |= has_asked;
        let is_movable = !inputs.home && self.trouble.is_none() && moment.report.fault.is_none();
        let home = is_movable.then(|| self.memory.jobs.movement(Stroke::Home));
        State::Ready(Ready { home, touched: None, vessel: Vessel::None })
    }

    /// Take the oldest change of the values that outlast a restart. Call it
    /// until it returns `None`.
    #[inline]
    pub fn record(&mut self) -> Option<Record> { self.memory.ledger.take() }

    /// Leave a reset, or wait for its end.
    fn reset(&mut self, moment: &Moment<'_>, wish: Wish, reset: Reset, since: Millis) -> State {
        let now = moment.now;
        match (reset, wish) {
            (Reset::Radio, Wish::Off | Wish::On | Wish::Power) => self.sleep(now, Sleep::Awake),
            (Reset::Kept | Reset::User, Wish::Off | Wish::Power) => self.depart(moment),
            (Reset::Kept | Reset::User, _) if moment.is_idle && !moment.is_closed() => self.depart(moment),
            (Reset::Kept | Reset::User, Wish::Stop) | (Reset::Kept, Wish::Confirm) => self.ready(moment, true),
            (Reset::User, Wish::Confirm) if Self::is_written(moment, since) => self.ready(moment, true),
            (Reset::User, _) if Self::is_written(moment, since) => State::Reset(Reset::Kept, since),
            (Reset::User, _) if now.since(since) >= STORING => self.sleep(now, Sleep::Awake),
            _ => State::Reset(reset, since),
        }
    }

    /// Stay in standby, or leave it.
    fn rest(&mut self, moment: &Moment<'_>, wish: Wish, sleep: Sleep, since: Millis) -> State {
        let now = moment.now;
        let age = now.since(since);
        let is_alive = moment.link == Link::Alive;
        let is_closed = moment.is_closed();
        let is_refitted = is_closed && !self.was_closed;
        self.memory.was_opened |= !moment.observation.inputs.tank;
        let has_vessel =
            !matches!(moment.observation.inputs.accessory, Accessory::None | Accessory::Spout | Accessory::Unknown);
        // The code may be wrong without the auxiliary supply.
        self.memory.has_milk &= has_vessel || matches!(sleep, Sleep::Deep);
        match (sleep, wish) {
            (Sleep::Open, Wish::Power) => self.sleep(now, Sleep::Awake),
            (Sleep::Deep, Wish::On | Wish::Power) => State::Standby(Sleep::Waking(Wake::On), now),
            (Sleep::Waking(Wake::Rinse), Wish::On | Wish::Power) => State::Standby(Sleep::Waking(Wake::On), since),
            (Sleep::Waking(_), _) if age >= DROWSING => self.sleep(now, Sleep::Awake),
            (Sleep::Waking(Wake::On), _) if is_alive && age >= WAKING => {
                self.owes_rinse = false;
                self.turn_on(moment)
            },
            (Sleep::Waking(Wake::Rinse), _) if !is_closed => self.sleep(now, Sleep::Awake),
            (Sleep::Waking(Wake::Rinse), _) if is_alive && age >= WAKING => self.switch(moment, Purpose::SwitchOff),
            (Sleep::Awake | Sleep::Drowsy | Sleep::Open, Wish::On | Wish::Power) if is_alive => {
                self.owes_rinse = false;
                self.turn_on(moment)
            },
            (Sleep::Awake | Sleep::Drowsy | Sleep::Open, Wish::Launch(command)) if command.code == RESET => {
                self.restore_radio();
                State::Reset(Reset::Radio, now)
            },
            (Sleep::Deep | Sleep::Drowsy | Sleep::Open, _) if is_refitted && self.owes_rinse => {
                State::Standby(Sleep::Waking(Wake::Rinse), now)
            },
            // What was taken out before this moment counts now.
            (Sleep::Awake, Wish::Sleep) if self.owes_rinse && is_closed => {
                State::Standby(Sleep::Waking(Wake::Rinse), now)
            },
            _ => self.doze(moment, wish, sleep, since),
        }
    }

    /// Remember that the user turned the machine off while it was warm.
    const fn rest_briefly(&mut self, now: Millis) {
        let (_, time) = SHORT_REST;
        self.rested = Some(now.after(time));
    }

    /// Remember that the machine turned itself off while it was warm.
    fn rest_warm(&mut self, now: Millis) {
        let (shortest, time) = SHORT_REST;
        self.rested = (self.settings.auto_off <= shortest).then(|| now.after(time));
    }

    /// Reset the settings of the radio module.
    fn restore_radio(&mut self) {
        let ledger = &mut self.memory.ledger;
        if self.memory.is_new {
            ledger.push(Record::ClearBits(parameter::VARIANT, 0x3F));
        }
        ledger.set(parameter::RADIO, 0);
    }

    /// Go on with the program that `trouble` has interrupted. `exit` tells
    /// whether the repair was successful.
    fn resume(&mut self, moment: &Moment<'_>, origin: Option<&Running>, trouble: Trouble, exit: Exit) -> State {
        let Some(before) = origin else { return self.ready(moment, false) };
        let is_done = exit == Exit::Done;
        let is_leaving = before.is_leaving();
        let is_descaling = trouble == Trouble::NoWater && self.memory.is_descaling && !is_leaving;
        if is_descaling || matches!(before.program(), Program::Descaling) {
            return self.descale(moment);
        }
        match (before.program(), trouble) {
            (Program::SwitchOff, Trouble::Missing) if is_done => return self.switch(moment, Purpose::SwitchOff),
            (Program::Filling | Program::SwitchOn, _) if is_done => return self.turn_on(moment),
            (Program::Emptying, Trouble::Blocked | Trouble::Missing) if is_done => {
                return self.run(moment, Program::Emptying, Step::Empty(Empty::START), NO_BEVERAGE);
            },
            (Program::Exercise, Trouble::Blocked | Trouble::Missing) if is_done => {
                return self.run(moment, Program::Exercise, Step::Exercise(Exercise::Home), NO_BEVERAGE);
            },
            (Program::Rinse, Trouble::Missing) if is_done && !is_leaving => {
                return self.run(moment, Program::Rinse, Step::Flush(Flush::new(Purpose::Rinse)), NO_BEVERAGE);
            },
            (Program::SwitchOff, _) | (_, Trouble::Missing) => return self.sleep(moment.now, Sleep::Awake),
            _ => {},
        }
        match before.resume(moment.now, &mut self.memory) {
            Some(running) => State::Running(running),
            None if is_leaving && is_done => self.depart(moment),
            None if is_leaving => self.sleep(moment.now, Sleep::Awake),
            None => self.ready(moment, false),
        }
    }

    /// Start `program` with `step`.
    fn run(&mut self, moment: &Moment<'_>, program: Program, step: Step, beverage: Beverage) -> State {
        let context = self.context(moment, beverage);
        State::Running(Running::new(moment.now, program, step, context, &mut self.memory))
    }

    /// Current settings of the simple test machine.
    #[cfg(test)]
    pub(crate) const fn settings(&self) -> Settings { self.settings }

    /// Get the state of a machine in standby.
    const fn sleep(&mut self, now: Millis, sleep: Sleep) -> State {
        if matches!(self.memory.due, Due::Never) {
            // The rinse is left out only if the machine stays on.
            self.memory.due = Due::Usual;
        }
        State::Standby(sleep, now)
    }

    /// Advance to `now` with new measurements. Call it every 10 ms and for each
    /// event.
    #[inline(never)]
    pub fn step(&mut self, now: Millis, observation: &Observation, report: &Report, events: Events) -> (Demand, View) {
        let link = Link::new(now, events.heard);
        let is_used = events.is_user_active && link == Link::Alive;
        let is_key = self.panel.update(now, observation, &events, is_used);
        let wish = Wish::new(is_key, events.command);
        self.memory.grounds.update(now, &observation.inputs, &mut self.memory.ledger);
        self.acknowledge(now, wish);
        self.clearing = self.clearing.filter(|&since| report.fault.is_some() && now.since(since) < CLEARING);
        let fault = report.fault.filter(|known| self.clearing.is_none() || known.is_permanent());
        self.trouble = fault.or(self.trouble);
        let request = match self.state {
            // The original takes this command for a new start.
            State::Running(running)
                if wish == Wish::Off && matches!(running.program(), Program::Descaling | Program::Emptying) =>
            {
                Request::Restart
            },
            State::Running(running) if matches!(wish, Wish::Launch(command) if is_foreign(running.program(), command.code)) => {
                Request::None
            },
            State::Ready(_) | State::Reset(_, _) | State::Running(_) | State::Standby(_, _) | State::Start(_) => {
                wish.request()
            },
        };
        let moment = Moment {
            fault,
            has_command: events.command.is_some(),
            is_idle: self.panel.is_idle(now),
            is_storable: matches!(self.settings.storage, Storage::Pending | Storage::Stored),
            is_stored: storage::stored(self),
            link,
            now,
            observation,
            report,
            request,
        };
        self.warm(&moment);
        self.state = self.advance(&moment, wish);
        let is_off = matches!(self.state, State::Standby(_, _) | State::Start(_));
        let state = if is_off { Use::Off } else { Use::On };
        self.meter.step(now, state, report.heater.power, &mut self.memory.ledger);
        self.keep_notice(now);
        self.was_closed = moment.is_closed();
        if let State::Running(running) = self.state
            && running.forgotten(moment.is_closed()).is_none()
        {
            // The time without a user counts only while the machine waits.
            self.panel.touch(now);
        }
        let view = self.view(&moment);
        (self.demand(&moment), view)
    }

    /// Whether the control board needs the auxiliary supply.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn supply(&self) -> bool {
        match self.state {
            State::Standby(sleep, _) => !matches!(sleep, Sleep::Deep),
            State::Ready(_) | State::Reset(_, _) | State::Running(_) | State::Start(_) => true,
        }
    }

    /// Start the program that turns the machine on or off.
    fn switch(&mut self, moment: &Moment<'_>, purpose: Purpose) -> State {
        self.memory.is_started_warm = purpose == Purpose::SwitchOn && self.memory.warmth == Warmth::Warm;
        self.owes_rinse = false;
        let program = if purpose == Purpose::SwitchOff { Program::SwitchOff } else { Program::SwitchOn };
        if matches!(program, Program::SwitchOff) {
            self.memory.due = Due::Usual;
        }
        self.run(moment, program, Step::Flush(Flush::new(purpose)), NO_BEVERAGE)
    }

    /// Turn the machine on: fill it, finish the descaling, or rinse it.
    fn turn_on(&mut self, moment: &Moment<'_>) -> State {
        if self.memory.is_new {
            return self.fill(moment);
        }
        self.memory.warmth = started(moment.report.heater.reading);
        let inputs = &moment.observation.inputs;
        if self.memory.is_descaling && inputs.is_closed() {
            self.owes_rinse = false;
            if inputs.is_water_low {
                // The solution is used up. Fresh water must not take its place.
                let step = Step::Descale(Descale::Refresh(Solution::Spent));
                return self.run(moment, Program::Descaling, step, NO_BEVERAGE);
            }
            return self.descale(moment);
        }
        let is_waiting = matches!(self.state, State::Running(running) if running.awaits_drawer());
        if !is_waiting && (!inputs.is_closed() || inputs.is_water_low) {
            self.owes_rinse = false;
            let flush = Flush { purpose: Purpose::SwitchOn, step: Position::Drawer };
            return self.run(moment, Program::SwitchOn, Step::Flush(flush), NO_BEVERAGE);
        }
        let state = self.switch(moment, Purpose::SwitchOn);
        self.rested = None;
        if self.memory.warmth == Warmth::Hot && !self.memory.chamber.is_warmed() {
            // Only the boiler is hot.
            self.memory.warmth = Warmth::Warm;
        }
        state
    }

    /// Get the view for the control board.
    #[inline(never)]
    fn view(&self, moment: &Moment<'_>) -> View {
        let now = moment.now;
        let alarms = self.alarms(moment);
        let Amounts { coffee, milk, water } = self.poured;
        let is_counting = !matches!(self.state, State::Standby(_, _) | State::Start(_));
        let mut view = View {
            alarms,
            chamber: self.memory.chamber.get(),
            coffee,
            defers_storage: storage::defers_storage(self),
            milk,
            until_off: if is_counting { self.panel.until_off(now) } else { 0 },
            water,
            ..View::default()
        };
        match self.state {
            State::Ready(_) => {
                view.function = READY;
                view.state = 7;
            },
            State::Running(running) => {
                let beverage = running.beverage();
                let program = running.program();
                let Codes { step, sub } = running.codes();
                view.function = running.function();
                view.progress = running.percent(now);
                view.state = program.state(beverage);
                view.question = running.question();
                view.step = step;
                view.sub_state = sub;
            },
            State::Reset(reset, since) => {
                view.function = if reset == Reset::Radio { RESET } else { RESTORE };
                if reset != Reset::Radio {
                    let is_done = reset == Reset::Kept || Self::is_written(moment, since);
                    view.question = is_done.then_some(Question::Confirm);
                    view.progress = if is_done { 100 } else { 0 };
                    view.state = 0x32;
                    view.step = if is_done { Codes::WAITING } else { 1 };
                    view.sub_state = is_done.into();
                }
            },
            State::Standby(sleep, since) => {
                view.function = STANDBY;
                let is_settled = now.since(since) > 0;
                (view.step, view.progress, view.sub_state) = match sleep {
                    Sleep::Awake if is_settled => (Codes::WAITING, 0, 5),
                    Sleep::Awake | Sleep::Waking(_) => (0, 0, 0),
                    Sleep::Deep => (0x0A, 100, 2),
                    Sleep::Drowsy => (0x0A, 50, 1),
                    Sleep::Open => (0, 100, 4),
                };
            },
            State::Start(_) => {},
        }
        view
    }

    /// Wait for the next program.
    #[inline(never)]
    fn wait(&mut self, moment: &Moment<'_>, wish: Wish, mut ready: Ready) -> State {
        let now = moment.now;
        let inputs = &moment.observation.inputs;
        let is_closed = moment.is_closed();
        let memory = &mut self.memory;
        memory.warmth = cooled(memory.warmth, moment.report.heater.reading, memory.is_started_warm);
        memory.has_milk &= !matches!(inputs.accessory, Accessory::None | Accessory::Spout | Accessory::Unknown);
        if matches!(wish, Wish::Off | Wish::Power) {
            self.rest_briefly(now);
            return self.depart(moment);
        }
        if moment.is_idle {
            self.rest_warm(now);
            return self.depart(moment);
        }
        if let Wish::Launch(command) = wish
            && moment.link == Link::Alive
            && let Some(state) = self.launch(moment, command)
        {
            return state;
        }
        if let Some(order) = ready.home {
            match moment.report.brew {
                Progress::Done(job) if job == order.job => ready.home = None,
                Progress::Failed(job, fault) if job == order.job => {
                    // Nothing moves again before a command.
                    self.trouble = Some(fault);
                    ready.home = None;
                },
                // The brew unit goes on when the machine is closed again.
                _ if is_closed && !self.was_closed => ready.home = Some(self.memory.jobs.movement(Stroke::Home)),
                Progress::Done(_) | Progress::Failed(_, _) | Progress::Idle | Progress::Running(_) => {},
            }
            return State::Ready(ready);
        }
        if !inputs.container || self.panel.is_changed(now) {
            ready.touched = Some(now);
        }
        if !is_closed || !ready.is_settled(now) {
            return State::Ready(ready);
        }
        let is_turned = is_cleaning(inputs.accessory) && !self.has_asked && !self.memory.is_descaling;
        let is_free = moment.report.fault.is_none() && self.trouble.is_none() && moment.link == Link::Alive;
        if is_turned {
            match ready.vessel {
                Vessel::None if is_free => {
                    self.has_asked = true;
                    return self.run(moment, Program::Cleaning, Step::Cleaning(Cleaning::Ask), NO_BEVERAGE);
                },
                Vessel::Delayed | Vessel::Fitted if !is_free || inputs.is_water_low => {
                    ready.vessel = Vessel::Delayed;
                    return State::Ready(ready);
                },
                // The user may still have a hand at the tank.
                Vessel::Delayed => {
                    self.has_asked = true;
                    return self.run(moment, Program::Cleaning, Step::Cleaning(Cleaning::Ask), NO_BEVERAGE);
                },
                Vessel::Fitted => {
                    self.has_asked = true;
                    return self.clean(moment);
                },
                Vessel::None => {},
            }
        }
        self.has_asked = is_cleaning(inputs.accessory);
        let has_milk = matches!(inputs.accessory, Accessory::ColdMilk | Accessory::HotMilk);
        ready.vessel = if has_milk { Vessel::Fitted } else { Vessel::None };
        State::Ready(ready)
    }

    /// Follow the temperature of the brew unit. The rinse after switching on
    /// does not count. A machine is not hot any more once the brew unit has
    /// lost its heat, although its boiler still is.
    fn warm(&mut self, moment: &Moment<'_>) {
        let (valves, is_rinse) = match self.state {
            State::Running(running) => {
                (running.demand(moment.now).valves, matches!(running.program(), Program::SwitchOn))
            },
            State::Ready(_) | State::Reset(_, _) | State::Standby(_, _) | State::Start(_) => (Valves::default(), false),
        };
        let counted = Some(valves).filter(|open| !(is_rinse && open.boiler));
        let memory = &mut self.memory;
        let was_warmed = memory.chamber.is_warmed();
        memory.chamber.follow(moment.now, counted, moment.report, moment.report.stroke);
        if was_warmed && !memory.chamber.is_warmed() && memory.warmth == Warmth::Hot {
            memory.warmth = Warmth::Warm;
        }
    }

    /// Get the warmth of the machine, and whether it was warm when it was
    /// switched on.
    #[cfg(test)]
    pub(crate) const fn warmth(&self) -> (Warmth, bool) { (self.memory.warmth, self.memory.is_started_warm) }

    /// Advance to `now` like [`Self::step`] in a build without loads. No
    /// program starts, so that none of them needs a place in its flash.
    #[inline(never)]
    pub fn watch(&mut self, now: Millis, observation: &Observation, report: &Report, events: Events) -> (Demand, View) {
        let link = Link::new(now, events.heard);
        self.panel.update(now, observation, &events, events.is_user_active && link == Link::Alive);
        let wish = if Wish::new(false, events.command) == Wish::Sleep { Wish::Sleep } else { Wish::None };
        self.trouble = report.fault.or(self.trouble);
        let moment = Moment {
            fault: report.fault,
            has_command: false,
            is_idle: self.panel.is_idle(now),
            is_storable: true,
            is_stored: true,
            link,
            now,
            observation,
            report,
            request: Request::None,
        };
        self.state = match self.state {
            State::Standby(sleep, since) => self.doze(&moment, wish, sleep, since),
            State::Start(_) if observation.mains.half_wave.is_none() => State::Start(None),
            State::Start(None) => State::Start(Some(now)),
            State::Start(Some(since)) if now.since(since) < MAINS_CHECK => self.state,
            State::Ready(_) | State::Reset(_, _) | State::Running(_) | State::Start(_) => self.sleep(now, Sleep::Awake),
        };
        self.was_closed = moment.is_closed();
        (Demand::default(), self.view(&moment))
    }
}

impl Ready {
    /// Whether the last change of the fittings is long enough ago.
    fn is_settled(&self, now: Millis) -> bool { self.touched.is_none_or(|since| now.since(since) >= SETTLING) }
}

/// Whether `code` starts another program than the descaling or the emptying
/// that runs. It must not begin anew then.
const fn is_foreign(program: Program, code: u8) -> bool {
    match program {
        Program::Descaling => code != DESCALING,
        Program::Emptying => code != EMPTYING,
        Program::Beverage(_)
        | Program::Cleaning
        | Program::Exercise
        | Program::Filling
        | Program::Filter
        | Program::Repair(_)
        | Program::Rinse
        | Program::SwitchOff
        | Program::SwitchOn => false,
    }
}
