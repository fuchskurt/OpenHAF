//! Running program: orders its steps and ends it in every case.

mod completion;

use crate::{
    beverage::{Beverage, Brewing, DOSE_PER_EDGE, Part},
    chamber,
    grounds::Grounds,
    input::Link,
    ledger::{Ledger, Tariff, parameter},
    phase::{Abort, CLOSED, Codes, Next, Phase, STORING, Until},
    program::{Course, Program, start},
    statistics::{self, Drawn},
    steps::{
        Context,
        Step,
        Supply,
        cleaning::Cleaning,
        coffee::{self, Coffee},
        descale::{Bath, Descale, Effect, Solution},
        empty::Empty,
        end::{DRIPPING, End, PAUSE, REFITTED, Then, UNVENTED},
        exercise::Exercise,
        fill::Fill,
        filter::{self, Filter},
        flush::{Flush, Position, Purpose},
        milk::{Milk, falling},
        repair::{Repair, Trouble},
        water::Pour,
    },
};
use core::{mem, ops::RangeInclusive};
use ecam_model::{
    demand::{Amount, Demand, Grind, Heat, Job, Order, Stroke, Water},
    fault::Fault,
    observation::{Accessory, Observation},
    record::Record,
    report::{Evaporation, Progress, Report},
    thermistor::Reading,
    time::Millis,
    units::Millilitres,
    view::{Alarm, Question, Warmth},
};

/// Thickness in encoder edges from which a low flow means too fine coffee.
const DENSE: u16 = 51;
/// Interval in ms at which the flow through the coffee is checked.
const FLOW_CHECK: u32 = 2_000;
/// The same for the pattern of the coffee pot, with its pause.
const POT_CHECK: u32 = 5_000;
/// Fewest pulses of the flow meter in an interval.
const FEWEST_PULSES: u32 = 4;
/// Volume in ml that rinses the brew unit.
const RINSED: u16 = 26;
/// Volume in ml of a coffee that makes the machine a class warmer, once for
/// each coffee.
const SOME_COFFEE: u16 = 31;
/// Volume in ml of a coffee that makes the machine hot.
const MUCH_COFFEE: u16 = 61;
/// Time in ms after the first pause in which a pause keeps the valves open. The
/// guard allows 300 s without flow, and a coffee takes at most 85 s to its
/// first water.
const VENTING: u32 = 180_000;
/// Shortest pause in ms after which the boiler heats up again. For as long the
/// original trusts the calculated temperature more than the sensor.
const COOLED: u32 = 10_000;
/// Time in ms for which the user sees a notice.
pub const NOTICE: u32 = 15_000;
/// Thickness in encoder edges of too much coffee.
const JAMMED: u16 = 91;
/// Code of the coffee pot, whose cups make one amount.
const POT: u8 = 6;
/// Codes of steam that soils no milk container.
const UNSOILED: RangeInclusive<u8> = 0x26..=0x27;
/// Tenths of a second that a learned milk time has more than the pump.
const MILK_LEAD: u16 = 5;

/// Whether switching on rinses the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Due {
    /// Yes, after the brew unit was cleaned.
    Always,
    /// No, after the user has left the removal of the brew unit.
    Never,
    /// If the machine is not hot.
    #[default]
    Usual,
}

/// Numbers of the last jobs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Jobs {
    /// Brew unit.
    brew:    Job,
    /// Grinder.
    grinder: Job,
    /// Pump.
    pump:    Job,
}

impl Jobs {
    /// Get a new order for the brew unit.
    pub const fn movement(&mut self, task: Stroke) -> Order<Stroke> { Order { job: next(&mut self.brew), task } }
}

/// Alarm that stays for a while.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Notice {
    /// Alarm.
    pub alarm: Alarm,
    /// Start, or the last moment of the beverage.
    pub since: Millis,
}

/// What stays when a program ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Memory {
    /// Solution of a descaling that is not finished.
    pub bath:            Bath,
    /// Heat in the brew unit.
    pub chamber:         chamber::Heat,
    /// Whether switching on rinses the machine.
    pub due:             Due = Due::Usual,
    /// Content of the grounds container.
    pub grounds:         Grounds,
    /// Whether milk went through the container since its last cleaning.
    pub has_milk:        bool = false,
    /// Whether coffee was brewed since the last rinse.
    pub is_brewed:       bool = false,
    /// Whether the grounds container has the coffee that was pressed last.
    pub is_counted:      bool = false,
    /// Whether a descaling is not finished.
    pub is_descaling:    bool,
    /// Whether the next rinse is the first one after the filling.
    pub is_first_rinse:  bool,
    /// Whether an interrupted grinding left coffee in the brew unit.
    pub is_loaded:       bool = false,
    /// Whether the brew unit did not fit its learned stroke.
    pub is_misfit:       bool = false,
    /// Whether the machine has never been filled, or was emptied.
    pub is_new:          bool,
    /// Whether the machine saves energy.
    pub is_saving:       bool,
    /// Whether the machine was warm when it was switched on.
    pub is_started_warm: bool = false,
    /// Numbers of the last jobs.
    pub jobs:            Jobs,
    /// Counters that outlast a restart.
    pub ledger:          Ledger,
    /// Last alarm that stays for a while.
    pub notice:          Option<Notice> = None,
    /// Warmth of the machine.
    pub warmth:          Warmth = Warmth::Cold,
    /// Whether the tank was out while the brew unit could be taken out, or the
    /// machine has restarted.
    pub was_opened:      bool = true,
}

/// Request to the running program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    /// Continue, or end the part.
    Confirm,
    /// The power key was pressed.
    Key,
    /// Go on with more of the same.
    More,
    /// Nothing.
    None,
    /// Turn the machine off.
    Off,
    /// Start the program again: descaling and emptying at any time, the filter
    /// while it waits.
    Restart,
    /// Leave the rinse out that a beverage asks for.
    Skip,
    /// End the program.
    Stop,
}

impl Request {
    /// Whether the machine shall turn off.
    const fn is_off(self) -> bool { matches!(self, Self::Key | Self::Off) }
}

/// Inputs of a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Moment<'data> {
    /// Fault that the user does not know yet.
    pub fault:       Option<Fault>,
    /// Whether this step has a command of any kind.
    pub has_command: bool,
    /// Whether nobody has used the machine for the time in the settings.
    pub is_idle:     bool,
    /// Whether the EEPROM takes changes.
    pub is_storable: bool,
    /// Whether the EEPROM has all changes.
    pub is_stored:   bool,
    /// Connection to the control board.
    pub link:        Link,
    /// Current time.
    pub now:         Millis,
    /// Measurements.
    pub observation: &'data Observation,
    /// Report of the actuators.
    pub report:      &'data Report,
    /// Request of the user.
    pub request:     Request,
}

impl Moment<'_> {
    /// Whether tank and grounds container are in place.
    pub const fn is_closed(&self) -> bool { self.observation.inputs.is_closed() }
}

/// End of a program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Exit {
    /// Complete, or ended by the user.
    Done,
    /// Ended by a fault.
    Fault(Fault),
    /// Given up.
    Left,
    /// The machine shall turn off.
    Off,
    /// The machine shall turn on again.
    On,
    /// The machine is off.
    Standby,
}

/// What follows the end of a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum After {
    /// End of the program.
    Finish,
    /// Next part.
    Next,
    /// Switching off.
    Off,
    /// The same coffee again, after the user has refilled beans.
    Refill,
    /// Repair after this fault.
    Repair(Fault),
}

/// Amounts for the user.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Amounts {
    /// Coffee.
    pub coffee: Millilitres,
    /// Milk time in tenths of a second.
    pub milk:   u16,
    /// Hot water.
    pub water:  Millilitres,
}

/// Jobs of the current step.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Orders {
    /// Movement.
    brew:    Option<Order<Stroke>>,
    /// Dose.
    grinder: Option<Order<Grind>>,
    /// Water.
    pump:    Option<Order<Water>>,
}

/// How the orders of a step begin.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Begin {
    /// From the start.
    Fresh,
    /// The last job of the pump goes on.
    Rest,
}

/// Flow through the coffee at the last check.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Flow {
    /// Pulses of the pump job.
    pulses: u32,
    /// Time.
    since:  Millis,
}

/// Whether the step runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// Runs since this time.
    Active(Millis),
    /// Interrupted by a missing tank, grounds container or accessory, since
    /// this moment.
    Paused(Millis),
    /// Heats after a pause before its water flows.
    Warming,
}

/// Steam since its first water.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Steam {
    /// Higher target of the heat-up.
    raised: Option<Reading>,
    /// First milk.
    served: Option<Millis>,
    /// First water.
    since:  Millis,
    /// Start of the pump for the steam.
    worked: Option<Millis>,
}

/// Running program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Running {
    /// What follows the end of the part.
    after:         After = After::Next,
    /// Amounts at the start of the step.
    base:          Amounts,
    /// Commands of the user while the beverage ran.
    commands:      u32 = 0,
    /// What the steps are told.
    context:       Context,
    /// Pulses of the flow meter in the beverage.
    drawn:         Drawn,
    /// Water that has evaporated at the last step.
    evaporation:   Evaporation,
    /// Flow through the coffee.
    flow:          Flow,
    /// Whether more was dispensed in this part.
    has_extra:     bool = false,
    /// Whether the boiler stays off until the next step, because the machine
    /// was open during a question or the tank is empty.
    is_cold:       bool = false,
    /// Whether the reserve of the tank was used up in this part.
    is_exhausted:  bool = false,
    /// Whether the brew unit stayed blocked.
    is_given_up:   bool = false,
    /// Whether the grinder has worked during the milk.
    is_milled:     bool = false,
    /// Whether the user has ended all parts of this kind.
    is_skipping:   bool = false,
    /// Whether the user has stopped the program at the end of its part.
    is_stopped:    bool = false,
    /// Whether the part ends as soon as tank and grounds container are back.
    is_stopping:   bool = false,
    /// Whether the coffee was pressed again because no water has flowed.
    is_tamped:     bool = false,
    /// Whether the last pause has interrupted a heat-up after a longer one.
    is_unheated:   bool = false,
    /// Whether this coffee has already made the machine warmer.
    is_warmed:     bool = false,
    /// Moment from which a later step counts its time.
    mark:          Millis,
    /// Counter of the flow meter at the last step.
    meter:         Option<u32> = None,
    /// Grinder that works during the milk for the coffee after it.
    milling:       Option<Order<Grind>> = None,
    /// Whether the grounds container has to be emptied before a start.
    must_empty:    bool = false,
    /// Whether the coffee waits for water in the tank.
    needs_water:   bool = false,
    /// First pause.
    opened:        Option<Millis> = None,
    /// Jobs of the step.
    orders:        Orders,
    /// Current amounts.
    poured:        Amounts,
    /// Program.
    program:       Program,
    /// Time in ms that the step ran before a pause.
    spent:         u32 = 0,
    /// Whether the step runs.
    stage:         Stage,
    /// Start of the program.
    started:       Millis,
    /// Steam, `None` before its first water.
    steam:         Option<Steam> = None,
    /// Current step.
    step:          Step,
    /// Volume of the step before another job.
    taken:         Millilitres = Millilitres::ZERO,
    /// What the water of a repair counts as.
    tariff:        Tariff = Tariff::Plain,
    /// Whether the reserve of the tank was used up in the beverage.
    was_exhausted: bool = false,
    /// Whether the beverage is counted.
    was_settled:   bool = false,
}

impl Running {
    /// End the program because the control board is silent. Nothing moves
    /// except to end a beverage or a rinse.
    fn abandon(&mut self, now: Millis, is_closed: bool, memory: &mut Memory) -> Option<Exit> {
        let is_brewing = matches!(self.program, Program::Beverage(_) | Program::Rinse);
        if !is_brewing || self.is_waiting() || self.is_paused() && !self.needs_water || !is_closed {
            return Some(self.left());
        }
        if self.after == After::Next || self.milling.is_some() {
            return self.stop(now, is_closed, memory);
        }
        None
    }

    /// Advance to `moment`. Returns how the program ended, if it did.
    #[inline(never)]
    pub fn advance(&mut self, moment: &Moment<'_>, memory: &mut Memory) -> Option<Exit> {
        self.read(moment, memory);
        let now = moment.now;
        let is_closed = moment.is_closed();
        if let Step::Milk(Milk::Chill(_)) = self.step {
            return self.chill(moment);
        }
        if let Some(fault) = moment.fault {
            return self.fail(now, is_closed, fault, memory);
        }
        if let Some(fault) = self.failure(moment.report) {
            return self.give_up(moment, fault, memory);
        }
        if self.awaits_drawer() {
            return self.wait_for_drawer(moment, memory);
        }
        if moment.request.is_off() {
            return self.turn_off(now, is_closed, memory);
        }
        if moment.link >= Link::Silent && !matches!(self.program, Program::SwitchOff) {
            let is_over = self.abandon(now, is_closed, memory);
            if is_over.is_some() {
                return is_over;
            }
        }
        if moment.is_idle {
            match self.forgotten(is_closed) {
                Some(Exit::Off) => return self.turn_off(now, is_closed, memory),
                Some(exit) => return Some(exit),
                None => {},
            }
        }
        if matches!(moment.request, Request::Stop) && self.is_stoppable() {
            return self.stop(now, is_closed, memory);
        }
        if !is_closed {
            let is_answer =
                matches!(self.step, Step::Empty(Empty::Finish) | Step::Exercise(Exercise::Ask) | Step::Refill(_));
            if matches!(moment.request, Request::Confirm) && is_answer {
                return self.confirm(now, memory);
            }
            if !self.runs_on(moment) {
                return self.interrupt(moment, memory);
            }
            if self.is_waiting() {
                self.await_unit(moment, memory);
                return None;
            }
            return self.proceed(moment, memory);
        }
        if self.is_paused() && self.resumes() && !self.lacks_water(moment) {
            return self.close(now, memory);
        }
        match moment.request {
            Request::Confirm => self.confirm(now, memory),
            Request::More if self.can_extend() => {
                self.extend(now, memory);
                None
            },
            Request::Restart => self.restart(moment, memory),
            Request::Skip
                if matches!(self.step, Step::Flush(Flush { purpose: Purpose::PreRinse, step: Position::Ask })) =>
            {
                self.next_part(now, memory)
            },
            Request::Key | Request::More | Request::None | Request::Off | Request::Skip | Request::Stop => {
                self.proceed(moment, memory)
            },
        }
    }

    /// Get the time of the step in ms.
    const fn age(&self, now: Millis) -> u32 {
        match self.stage {
            Stage::Active(since) => now.since(since).saturating_add(self.spent),
            Stage::Paused(_) | Stage::Warming => self.spent,
        }
    }

    /// Follow the removal of the tank, behind which the brew unit is. The user
    /// has fitted the brew unit when the tank is back.
    const fn await_unit(&mut self, moment: &Moment<'_>, memory: &mut Memory) {
        let is_out = !moment.observation.inputs.tank;
        if matches!(self.step, Step::Exercise(Exercise::Ask) | Step::Repair(Repair::Fit)) {
            memory.was_opened |= is_out;
        }
        if is_out && matches!(self.step, Step::Repair(Repair::Fit)) {
            self.stage = Stage::Paused(moment.now);
        }
    }

    /// Whether the step waits for a full tank and an empty grounds container.
    pub fn awaits_drawer(&self) -> bool { matches!(self.step, Step::Flush(flush) if flush.step == Position::Drawer) }

    /// Get the beverage, empty for the other programs.
    pub const fn beverage(&self) -> &Beverage { &self.context.beverage }

    /// Whether the coffee that follows has to be thrown away, because it is
    /// already ground.
    fn can_dispose(&self) -> bool {
        self.part().is_some_and(|part| part != Part::Coffee)
            && !self.context.is_disposing
            && self.has_grounds()
            && self.coffee().is_some()
    }

    /// Whether the user may have more of the current part, which has just
    /// ended.
    fn can_extend(&self) -> bool {
        let Program::Beverage(course) = self.program else { return false };
        let beverage = &self.context.beverage;
        let part = beverage.part(course.index);
        let is_last_step = matches!(
            self.step,
            Step::Coffee(Coffee::Drip)
                | Step::Water(Pour::Drip)
                | Step::Flush(Flush { purpose: Purpose::Dilution, step: Position::Drip })
        );
        is_last_step
            && !self.has_extra
            && !self.is_exhausted
            && !self.is_stopped
            && !course.is_learning
            && !self.is_paused()
            && !beverage.recipe.is_fixed
            && beverage.recipe.to_go == 0
            && beverage.code != 0x2C
            && beverage.part(course.index.saturating_add(1)) != part
    }

    /// Cool the boiler after a fault of its sensor. It ends with everything
    /// off.
    fn chill(&self, moment: &Moment<'_>) -> Option<Exit> {
        let is_over = self.age(moment.now) >= self.phase().limit.unwrap_or(0)
            || !moment.is_closed()
            || !self.step.accepts(&self.context)
            || moment.link >= Link::Silent
            || moment.request.is_off()
            || matches!(moment.request, Request::Stop);
        let After::Repair(fault) = self.after else { return Some(Exit::Left) };
        is_over.then_some(Exit::Fault(fault))
    }

    /// Go on by itself when tank and grounds container are back.
    fn close(&mut self, now: Millis, memory: &mut Memory) -> Option<Exit> {
        if matches!(self.step, Step::Repair(Repair::Fit)) {
            return self.follow(now, memory);
        }
        if matches!(self.step, Step::Flush(Flush { purpose: Purpose::SwitchOn, step }) if step != Position::Return) {
            // It begins anew, with what it has already decided.
            if self.context.is_rinse_due {
                memory.due = Due::Always;
            }
            memory.was_opened |= self.context.needs_stroke;
            return Some(Exit::On);
        }
        self.go_on(now, memory);
        None
    }

    /// Get the numbers of the step.
    pub fn codes(&self) -> Codes {
        let usual = self.step.codes();
        let is_ended = self.is_exhausted && usual.step == Codes::FINISHING;
        let step = match self.program {
            Program::Beverage(_) if self.can_extend() => Codes::EXTENDABLE,
            Program::Emptying if self.is_paused() => 5,
            Program::Filling if !self.step.is_prepared(&self.context) => 1,
            Program::Descaling | Program::Filter if self.is_paused() => Codes::WAITING,
            Program::Beverage(_) | Program::Rinse if self.is_paused() && matches!(self.step, Step::Flush(_)) => 0,
            Program::Beverage(_) if self.is_paused() && matches!(self.step, Step::Coffee(_)) => Codes::BREWING,
            Program::SwitchOn if self.is_paused() => Codes::BREWING,
            // The user has set the amount and does not cancel.
            Program::Beverage(course) if course.is_learning && self.after == After::Next && self.is_ending() => {
                Codes::FINISHING
            },
            Program::Beverage(_) if self.context.is_disposing || is_ended => Codes::ENDED,
            // The coffee was ground during the milk.
            Program::Beverage(_)
                if self.context.is_after_milk && self.has_grounds() && usual.step == Codes::GRINDING =>
            {
                Codes::BREWING
            },
            Program::Rinse if self.is_ending() => Codes::FINISHING,
            Program::Beverage(_)
            | Program::Cleaning
            | Program::Descaling
            | Program::Emptying
            | Program::Exercise
            | Program::Filling
            | Program::Filter
            | Program::Repair(_)
            | Program::Rinse
            | Program::SwitchOff
            | Program::SwitchOn => usual.step,
        };
        let sub = match (self.step, self.part()) {
            (Step::Water(Pour::Drip), _) if self.can_extend() => 4,
            (Step::End(_), Some(Part::Water)) => 6,
            (Step::End(End::Vent(_)), Some(Part::Milk)) => 12,
            (Step::End(_), Some(Part::Milk)) => 18,
            (Step::End(End::Eject), Some(Part::Dilution | Part::PreRinse)) => 13,
            (Step::End(_), Some(Part::Dilution | Part::PreRinse)) => 12,
            _ => usual.sub,
        };
        self.program.number(&self.context.beverage, Codes { step, sub })
    }

    /// Get the place of the next coffee after the current part.
    fn coffee(&self) -> Option<usize> {
        let Program::Beverage(course) = self.program else { return None };
        let places = self.context.beverage.parts().zip(0_usize..);
        places.skip(course.index).find_map(|(part, place)| (part == Part::Coffee).then_some(place))
    }

    /// Write what a complete step changes.
    fn complete(&self, memory: &mut Memory) {
        let ledger = &mut memory.ledger;
        match self.step {
            Step::Cleaning(Cleaning::Wash) if !self.is_exhausted => {
                ledger.add(parameter::CLEANINGS, 1);
                memory.has_milk = false;
            },
            Step::Empty(Empty::Dry) => {
                ledger.drop_filter();
            },
            Step::Repair(Repair::Fit) if mem::take(&mut memory.is_misfit) => {
                // It may be another unit.
                ledger.push(Record::Strokes(None));
            },
            Step::Exercise(Exercise::Ask) => {
                if memory.was_opened {
                    ledger.push(Record::Strokes(None));
                }
                ledger.add(parameter::BREW_CLEANINGS, 1);
                ledger.set(parameter::BREWINGS, 0);
                ledger.set(parameter::COLD_BREWINGS, 0);
                memory.is_brewed = false;
                memory.due = Due::Always;
            },
            Step::Fill(Fill::Rest) => {
                ledger.push(Record::ClearBits(parameter::NEW, 1));
                ledger.push(Record::SetBits(parameter::FIRST_RINSE, 1));
                memory.is_first_rinse = true;
                memory.is_new = false;
            },
            Step::Filter(Filter::Wash) => {
                ledger.fit_filter();
                ledger.renew_filter();
            },
            Step::Flush(Flush { purpose: Purpose::Rinse, step: Position::Rest }) => ledger.add(parameter::RINSES, 1),
            Step::Flush(Flush { purpose: Purpose::SwitchOff, step: Position::Pump }) if !self.is_exhausted => {
                memory.is_brewed = false;
            },
            Step::Cleaning(_)
            | Step::Coffee(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Filter(_)
            | Step::Flush(_)
            | Step::Milk(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => {},
        }
    }

    /// Continue after a pause or a question, or end the current part.
    fn confirm(&mut self, now: Millis, memory: &mut Memory) -> Option<Exit> {
        if matches!(self.step, Step::Descale(Descale::Resume)) && !self.context.is_stored && memory.bath == Bath::Dry {
            // No solution flows without its marker, but fresh water may.
            if !self.context.is_storable {
                self.enter(now, Step::Descale(Descale::Refresh(Solution::Broken)), memory);
            }
            return None;
        }
        if !self.step.is_prepared(&self.context) {
            return None;
        }
        if self.is_paused() {
            // Only a new start continues the rinse of the filter, and only
            // water a coffee that waits for it.
            if !matches!(self.program, Program::Filter) && !self.needs_water {
                self.go_on(now, memory);
            }
            return None;
        }
        if matches!(self.step, Step::Repair(Repair::Fit)) {
            // Only the tank tells that the brew unit was fitted.
            return None;
        }
        if self.is_waiting() {
            if matches!(self.step, Step::Refill(_)) {
                self.commands = self.commands.saturating_sub(1);
            }
            return self.follow(now, memory);
        }
        let is_learning = matches!(self.program, Program::Beverage(course) if course.is_learning);
        if self.is_late() {
            // This part goes on, but the others of its kind do not follow.
            self.is_skipping |= !is_learning && self.part() == Some(Part::Coffee);
            return None;
        }
        match self.step {
            Step::Coffee(_) | Step::Milk(_) | Step::Water(_) => {
                self.is_skipping = !is_learning;
                self.retreat(now, After::Next, memory);
            },
            Step::Flush(_) if matches!(self.program, Program::Rinse) => self.retreat(now, After::Finish, memory),
            Step::Flush(_) if matches!(self.program, Program::Beverage(_)) => {
                self.retreat(now, if is_learning { After::Next } else { After::Finish }, memory);
            },
            Step::Cleaning(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Filter(_)
            | Step::Flush(_)
            | Step::Refill(_)
            | Step::Repair(_) => {},
        }
        None
    }

    /// Count the amounts of the step.
    const fn count(&mut self, now: Millis) {
        let Amounts { coffee, milk: _, water } = self.base;
        let pumped = self.context.pumped;
        match self.step {
            Step::Coffee(Coffee::Extra) => self.poured.coffee = coffee.saturating_add(pumped),
            Step::Coffee(step) => {
                if let Some(cup) = step.cup(&self.context) {
                    self.poured.coffee = coffee.saturating_add(cup);
                }
            },
            Step::Flush(Flush { purpose: Purpose::Dilution, step: Position::Extra | Position::Pump })
            | Step::Water(Pour::Extra | Pour::Pump) => self.poured.water = water.saturating_add(pumped),
            Step::Milk(Milk::Froth | Milk::Tail) => {
                if let Some(Steam { raised: _, served: _, since: _, worked: Some(since) }) = self.steam {
                    let tenths: u16 = now.since(since).wrapping_div(100).saturating_cast();
                    self.poured.milk = tenths.saturating_add(MILK_LEAD);
                }
            },
            Step::Cleaning(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Filter(_)
            | Step::Flush(_)
            | Step::Milk(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => {},
        }
    }

    /// End the program with a pause of `time` ms and closed valves.
    fn cut(&mut self, now: Millis, time: u32, memory: &mut Memory) {
        self.end_with(After::Finish);
        self.milling = None;
        self.enter(now, Step::End(End::Rest(time, Then::Done)), memory);
    }

    /// Get the demand at `now`.
    pub fn demand(&self, now: Millis) -> Demand {
        let phase = self.phase();
        let mut demand = Demand { heat: phase.heat, valves: phase.valves, ..Demand::default() };
        match self.stage {
            Stage::Active(_) => {
                let Orders { brew, grinder, pump } = self.orders;
                demand = Demand { brew, grinder: grinder.or(self.milling), pump, ..demand };
                if self.is_cold || self.is_stopped {
                    demand.heat = Heat::Off;
                }
            },
            Stage::Paused(_) => {
                let target = self.waiting();
                // Nothing that needs a warm boiler follows in this program.
                demand.heat = target.filter(|_| !self.is_leaving()).map_or(Heat::Off, Heat::Hold);
                if target.is_none() || self.opened.is_none_or(|since| now.since(since) >= VENTING) {
                    demand.valves = CLOSED;
                }
            },
            Stage::Warming => {
                let is_coffee = self.part() == Some(Part::Coffee) && matches!(phase.heat, Heat::Flow(_));
                let target = if is_coffee { Some(coffee::reheated(&self.context)) } else { phase.heat.target() };
                demand.heat = target.map_or(Heat::Off, Heat::HeatUp);
            },
        }
        demand
    }

    /// Let `after` follow the end of the part, unless the machine turns off.
    fn end_with(&mut self, after: After) {
        if self.after != After::Off {
            self.after = after;
        }
    }

    /// Start `step` from its beginning.
    fn enter(&mut self, now: Millis, step: Step, memory: &mut Memory) {
        let before = self.step;
        self.prepare(now, step, memory);
        if step.ejects() || matches!(before, Step::Coffee(Coffee::Clear)) {
            // The upper switch still shows the coffee while it moves away.
            if let Some(thickness) = self.context.thickness.filter(|_| !memory.is_counted) {
                memory.grounds.add(thickness, &mut memory.ledger);
                memory.is_counted = true;
                if self.context.beverage.recipe.dose.is_some() {
                    // nonzero: a constant.
                    let coffee = u32::from(thickness).saturating_mul(DOSE_PER_EDGE.into()).wrapping_div(100);
                    memory.ledger.add(parameter::BEANS, coffee);
                }
            }
            memory.is_loaded = false;
        }
        let place = |current| if let Step::Descale(stage) = current { stage.place() } else { None };
        let is_same_place = place(step).is_some() && place(step) == place(before);
        let is_same_brew = matches!(
            (before, step),
            (Step::Coffee(Coffee::Brew(_)), Step::Coffee(Coffee::Repress(_)))
                | (Step::Coffee(Coffee::Repress(_)), Step::Coffee(Coffee::Brew(_)))
        );
        self.taken = if !is_same_place {
            Millilitres::ZERO
        } else if matches!(before, Step::Descale(Descale::Run(_))) {
            self.context.pumped
        } else {
            self.taken
        };
        self.step = step;
        self.needs_water = false;
        self.spent = 0;
        self.is_cold = false;
        if !is_same_brew {
            self.base = self.poured;
            self.context.pumped = Millilitres::ZERO;
        }
        self.context.began = self.context.boiler;
        self.context.evaporation = self.evaporation;
        let following = self.following().filter(|_| !self.is_stopped);
        self.context.is_before_coffee = following == Some(Part::Coffee);
        self.context.is_before_milk = following == Some(Part::Milk);
        self.context.is_brewed = memory.is_brewed;
        self.context.is_first_rinse = memory.is_first_rinse;
        self.context.waited = now.since(self.mark);
        self.context.warmth = memory.warmth;
        if matches!(self.phase().stroke, Some(Stroke::Home | Stroke::Measure | Stroke::Press)) {
            self.context.thickness = None;
        }
        if matches!(self.phase().stroke, Some(Stroke::Measure | Stroke::Press)) {
            memory.is_counted = false;
        }
        let begin = if matches!(before, Step::Coffee(Coffee::Repress(_))) { Begin::Rest } else { Begin::Fresh };
        self.order(now, begin, memory);
        let is_answered = matches!(before, Step::Descale(Descale::Refresh(_) | Descale::Resume));
        if is_answered && matches!(step, Step::Descale(Descale::Return(_) | Descale::Run(_))) {
            // The boiler was off during the question.
            self.stage = Stage::Warming;
        }
    }

    /// Pump more of the current part.
    fn extend(&mut self, now: Millis, memory: &mut Memory) {
        let step = if let Step::Flush(Flush { purpose, step: _ }) = self.step {
            Step::Flush(Flush { purpose, step: Position::Extra })
        } else if matches!(self.step, Step::Water(_)) {
            Step::Water(Pour::Extra)
        } else {
            Step::Coffee(Coffee::Extra)
        };
        self.has_extra = true;
        self.enter(now, step, memory);
    }

    /// End because of a `fault` that turns the loads off. During milk some cold
    /// water cools a boiler whose sensor has a fault, as long as the guard
    /// permits it.
    fn fail(&mut self, now: Millis, is_closed: bool, fault: Fault, memory: &mut Memory) -> Option<Exit> {
        if matches!(self.program, Program::SwitchOff) {
            return Some(Exit::Standby);
        }
        let is_sensor = matches!(fault, Fault::BoilerSensor | Fault::NoRise);
        // The guard permits no water once the steam is over, as it is when the
        // machine turns off.
        let is_cooled = is_sensor && is_closed && !self.is_leaving();
        if matches!(self.step, Step::Milk(_)) && is_cooled && self.step.accepts(&self.context) {
            self.milling = None;
            self.after = After::Repair(fault);
            let valves = self.phase().valves;
            self.enter(now, Step::Milk(Milk::Chill(valves)), memory);
            return None;
        }
        Some(Exit::Fault(fault))
    }

    /// Get a fault of a job of this step.
    fn failure(&self, report: &Report) -> Option<Fault> {
        let Orders { brew: stroke, grinder: dose, pump: water } = self.orders;
        [
            (report.brew, stroke.map(|order| order.job)),
            (report.grinder, dose.or(self.milling).map(|order| order.job)),
            (report.pump, water.map(|order| order.job)),
        ]
        .into_iter()
        .find_map(|(progress, own)| match progress {
            Progress::Failed(job, fault) if own == Some(job) => Some(fault),
            Progress::Done(_) | Progress::Failed(_, _) | Progress::Idle | Progress::Running(_) => None,
        })
    }

    /// End the part, and the program unless the coffee after it has to be
    /// thrown away.
    fn finish(&mut self, now: Millis, memory: &mut Memory) -> Option<Exit> {
        let after = self.after;
        if self.can_dispose()
            && let Some(index) = self.coffee()
        {
            self.renew();
            self.after = if after == After::Off { After::Off } else { After::Finish };
            self.program = Program::Beverage(Course { index, is_learning: self.program.is_learning() });
            self.context.is_disposing = true;
            self.enter(now, Step::Coffee(Coffee::Home), memory);
            return None;
        }
        self.settle(now, memory);
        Some(if after == After::Off { Exit::Off } else { self.finished() })
    }

    /// Get the end of a complete program.
    const fn finished(&self) -> Exit {
        match self.program {
            Program::Emptying | Program::SwitchOff => Exit::Standby,
            Program::Repair(_) if self.is_given_up => Exit::Left,
            Program::Exercise | Program::Filling => Exit::On,
            Program::Beverage(_)
            | Program::Cleaning
            | Program::Descaling
            | Program::Filter
            | Program::Repair(_)
            | Program::Rinse
            | Program::SwitchOn => Exit::Done,
        }
    }

    /// Leave a complete step.
    fn follow(&mut self, now: Millis, memory: &mut Memory) -> Option<Exit> {
        self.complete(memory);
        if self.context.is_disposing && matches!(self.step, Step::Coffee(Coffee::Press)) {
            self.enter(now, Step::End(End::Rest(PAUSE, Then::Press)), memory);
            return None;
        }
        match self.step.next(&self.context) {
            Next::Abort(reason) => self.reject(now, reason, memory),
            Next::Done => match self.after {
                After::Finish | After::Off => self.finish(now, memory),
                After::Next if self.is_exhausted && matches!(self.program, Program::Beverage(_)) => {
                    self.finish(now, memory)
                },
                After::Next => self.next_part(now, memory),
                After::Refill => {
                    self.renew();
                    let has_dose = self.context.beverage.recipe.dose.is_some();
                    let supply = if has_dose { Supply::Beans } else { Supply::Powder };
                    self.enter(now, Step::Refill(supply), memory);
                    None
                },
                After::Repair(fault) => Some(Exit::Fault(fault)),
            },
            // The accessory may be missing after a question.
            // Nobody has to take the cup away for a beverage that was stopped.
            Next::Go(Step::Flush(Flush { purpose: _, step: Position::Remove })) if self.is_stopped => {
                self.finish(now, memory)
            },
            Next::Go(step) if step.accepts(&self.context) || !self.is_waiting() => {
                self.enter(now, step, memory);
                None
            },
            Next::Go(_) => None,
        }
    }

    /// Get the part after the current one.
    fn following(&self) -> Option<Part> {
        let Program::Beverage(course) = self.program else { return None };
        self.context.beverage.part(course.index.saturating_add(1))
    }

    /// Get what follows if nobody uses the machine, `None` for a step that
    /// waits without an end or does not wait.
    pub fn forgotten(&self, is_closed: bool) -> Option<Exit> {
        match self.program {
            Program::Repair(Trouble::Missing) => Some(Exit::Standby),
            Program::Filling => (is_closed && matches!(self.step, Step::Fill(Fill::Ask))).then_some(Exit::Standby),
            Program::SwitchOn => self.awaits_drawer().then_some(Exit::Standby),
            Program::Beverage(_)
            | Program::Cleaning
            | Program::Emptying
            | Program::Filter
            | Program::Repair(_)
            | Program::Rinse
                if !is_closed =>
            {
                Some(Exit::Off)
            },
            Program::Beverage(_) => {
                let is_cup =
                    matches!(self.step, Step::Flush(Flush { purpose: _, step: Position::Ask | Position::Remove }));
                (self.needs_water || is_cup || matches!(self.step, Step::Refill(_))).then_some(Exit::Off)
            },
            Program::Cleaning => (matches!(self.step, Step::Cleaning(Cleaning::Ask))).then_some(Exit::Off),
            Program::Repair(_) => (matches!(self.step, Step::Repair(Repair::Ask))).then_some(Exit::Off),
            Program::Descaling
            | Program::Emptying
            | Program::Exercise
            | Program::Filter
            | Program::Rinse
            | Program::SwitchOff => None,
        }
    }

    /// Get the function code of the status frame.
    pub fn function(&self) -> u8 {
        let program = if self.after == After::Off { Program::SwitchOff } else { self.program };
        program.function(&self.context.beverage)
    }

    /// Follow the `fault` of a job.
    fn give_up(&mut self, moment: &Moment<'_>, fault: Fault, memory: &mut Memory) -> Option<Exit> {
        let now = moment.now;
        match (fault, self.step) {
            (Fault::BrewBlocked, Step::Repair(repair)) => {
                if let Some(step) = repair.blocked(&self.context) {
                    self.is_given_up = matches!(step, Repair::Return | Repair::Stow);
                    self.enter(now, Step::Repair(step), memory);
                    return None;
                }
                Some(Exit::Fault(fault))
            },
            // The user takes the brew unit out where it stands.
            (_, Step::Repair(Repair::Locate | Repair::Park)) => {
                self.enter(now, Step::Repair(Repair::Fit), memory);
                None
            },
            (Fault::TankEmpty, step) => self.run_empty(moment, step, memory),
            (Fault::NoFlow, step) => self.run_dry(moment, step, memory),
            _ => Some(Exit::Fault(fault)),
        }
    }

    /// Continue after a pause.
    fn go_on(&mut self, now: Millis, memory: &mut Memory) {
        if !self.step.accepts(&self.context) {
            if matches!(self.step, Step::End(_)) {
                // Nobody has to fit the accessory for the end.
                self.enter(now, Step::End(End::Rest(UNVENTED, Then::Done)), memory);
            } else if matches!(self.step, Step::Milk(_)) {
                self.retreat(now, After::Finish, memory);
            } else {
                // The user has to fit it.
            }
            return;
        }
        if mem::take(&mut self.needs_water) {
            self.was_exhausted = false;
        }
        if self.is_stopping {
            self.retreat(now, After::Finish, memory);
            return;
        }
        let heat = self.phase().heat;
        let has_cooled = matches!(self.stage, Stage::Paused(since) if self.is_unheated || now.since(since) >= COOLED);
        if has_cooled && !self.is_leaving() && heat.target().is_some() && !heat.is_steam() {
            // The original goes on with a cooler boiler.
            self.stage = Stage::Warming;
            return;
        }
        if let Step::Descale(step) = self.step
            && let Some(again) = step.repeated()
        {
            self.enter(now, Step::Descale(again), memory);
            return;
        }
        if matches!(self.step, Step::Coffee(Coffee::Rest(_))) {
            self.mark = now;
        }
        self.context.waited = now.since(self.mark);
        // The pause has ended the job of a grinder that works for the next
        // coffee.
        let jobs = &mut memory.jobs;
        self.milling = self.milling.map(|_| Order { job: next(&mut jobs.grinder), task: Grind::Resume });
        let begin = if matches!(self.program, Program::Filter) { Begin::Fresh } else { Begin::Rest };
        self.order(now, begin, memory);
    }

    /// Whether the coffee of the beverage was ground before it, during the
    /// milk or by the user.
    const fn has_grounds(&self) -> bool { self.is_milled || self.context.beverage.recipe.dose.is_none() }

    /// Stop all jobs until [`Self::go_on`]. The boiler of a coffee or a rinse
    /// stays warm.
    fn hold(&mut self, now: Millis) {
        // Only these programs go on with the rest of a time, and the flow of a
        // coffee is measured without the pause.
        let is_kept = matches!(self.step, Step::Coffee(Coffee::Brew(_)) | Step::Descale(_) | Step::Empty(_));
        self.spent = if is_kept { self.age(now) } else { 0 };
        self.is_unheated = self.stage == Stage::Warming;
        self.stage = Stage::Paused(now);
        self.opened.get_or_insert(now);
        if matches!(self.program, Program::Filter) {
            // Its rest is a new job.
            self.taken = self.context.pumped;
        }
        if let Orders { brew: _, grinder: _, pump: Some(_) } = self.orders {
            self.orders = Orders { brew: None, grinder: None, ..self.orders };
        } else {
            self.orders = Orders::default();
        }
    }

    /// Pause or end the step while the tank or the grounds container is
    /// missing.
    fn interrupt(&mut self, moment: &Moment<'_>, memory: &mut Memory) -> Option<Exit> {
        let now = moment.now;
        if self.is_paused() {
            return None;
        }
        let is_water = self.part() == Some(Part::Water);
        match self.step {
            Step::Cleaning(_) => {
                // The question comes again, and the boiler stays off.
                self.enter(now, Step::Cleaning(Cleaning::Ask), memory);
                self.is_cold = true;
                return None;
            },
            Step::Descale(step) => {
                if let Some(next) = step.removed(&self.context) {
                    self.enter(now, Step::Descale(next), memory);
                    return None;
                }
            },
            Step::Fill(step) => {
                self.leave_filling(moment.report, step, memory);
                self.enter(now, Step::Fill(Fill::Ask), memory);
                return None;
            },
            // Nothing has flowed yet, and the coffee is being ground.
            Step::Milk(Milk::Warm) if self.milling.is_some() => {},
            // Only the coffee is missing.
            Step::Milk(Milk::Cool | Milk::Drain) => self.enter(now, Step::End(End::Rest(UNVENTED, Then::Done)), memory),
            Step::Milk(_) => self.cut(now, UNVENTED, memory),
            Step::Repair(Repair::Prime) => {
                self.enter(now, Step::Repair(Repair::Ask), memory);
                return None;
            },
            Step::Water(Pour::Rest) => {
                self.enter(now, Step::End(End::Rest(REFITTED, Then::Done)), memory);
            },
            Step::Water(_) => self.cut(now, REFITTED, memory),
            Step::End(_) if is_water => self.enter(now, Step::End(End::Rest(REFITTED, Then::Done)), memory),
            Step::Flush(flush) if flush.is_parting() => {
                let step = Position::Return;
                self.enter(now, Step::Flush(Flush { step, ..flush }), memory);
            },
            Step::Coffee(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Filter(_)
            | Step::Flush(_)
            | Step::Refill(_)
            | Step::Repair(_) => {},
        }
        self.hold(now);
        None
    }

    /// Whether the boiler is cooled after a fault of its sensor.
    pub const fn is_chilling(&self) -> bool { matches!(self.step, Step::Milk(Milk::Chill(_))) }

    /// Whether the flow through the coffee is too low.
    fn is_clogged(&mut self, now: Millis, pulses: u32) -> bool {
        let is_brewing = matches!(self.step, Step::Coffee(Coffee::Brew(_) | Coffee::Extra));
        let is_pot = self.context.beverage.brewing() == Brewing::Pot;
        let interval = if is_pot { POT_CHECK } else { FLOW_CHECK };
        if !is_brewing || self.context.beverage.is_cold() || now.since(self.flow.since) < interval {
            return false;
        }
        self.flow.since = now;
        if pulses == 0 {
            return false;
        }
        let fresh = pulses.saturating_sub(self.flow.pulses);
        self.flow.pulses = pulses;
        fresh < FEWEST_PULSES && self.context.thickness.is_some_and(|thickness| thickness >= DENSE)
    }

    /// Whether the program waits because no water has flowed.
    pub const fn is_dry(&self) -> bool {
        matches!(self.step, Step::Descale(Descale::Dry(_) | Descale::Prime(_)))
            || matches!(self.program, Program::Repair(Trouble::NoWater))
            || matches!(self.after, After::Repair(Fault::NoFlow))
    }

    /// Whether the part ends early.
    const fn is_ending(&self) -> bool { matches!(self.step, Step::End(_)) }

    /// Whether the part has nothing left that the user could end.
    const fn is_late(&self) -> bool {
        matches!(self.step, Step::Flush(flush) if flush.is_late())
            || matches!(
                self.step,
                Step::Coffee(Coffee::Drip | Coffee::Eject)
                    | Step::End(_)
                    | Step::Milk(Milk::Drain)
                    | Step::Water(Pour::Drip | Pour::Rest)
            )
    }

    /// Whether the machine turns off after the program.
    pub fn is_leaving(&self) -> bool { self.after == After::Off }

    /// Whether the coffee has come loose without a pre-infusion. It is then
    /// pressed once more.
    const fn is_loose(&self, moment: &Moment<'_>) -> bool {
        let is_direct = matches!(self.context.beverage.brewing(), Brewing::Cold | Brewing::Direct | Brewing::Pot);
        is_direct && !self.is_tamped && !moment.observation.inputs.pressed
    }

    /// Whether the program waits in a step in which the settings of the radio
    /// module may be reset.
    pub fn is_open_for_reset(&self) -> bool { matches!(self.step, Step::Fill(Fill::Ask)) || self.awaits_drawer() }

    /// Whether the program is paused.
    pub const fn is_paused(&self) -> bool { matches!(self.stage, Stage::Paused(_)) }

    /// Whether a stop has an effect.
    const fn is_stoppable(&self) -> bool {
        match self.program {
            Program::Beverage(_) | Program::Cleaning | Program::Exercise | Program::Filter | Program::Rinse => true,
            Program::Filling => matches!(self.step, Step::Fill(Fill::Last | Fill::Main)),
            Program::Repair(_) => matches!(self.step, Step::Repair(Repair::Prime)),
            Program::Descaling | Program::Emptying | Program::SwitchOff | Program::SwitchOn => false,
        }
    }

    /// Whether the step waits for the user with all loads off.
    fn is_waiting(&self) -> bool { self.phase().until == Until::User }

    /// Whether a coffee still waits for water. The end of a coffee needs none.
    const fn lacks_water(&self, moment: &Moment<'_>) -> bool {
        let inputs = &moment.observation.inputs;
        self.needs_water && !self.is_stopping && (inputs.is_water_low || !inputs.is_low_sure)
    }

    /// Count the water of a filling that ends early at `step`.
    fn leave_filling(&self, report: &Report, step: Fill, memory: &mut Memory) {
        if matches!(step, Fill::Main) && self.orders.pump.is_some() {
            memory.ledger.count(Tariff::Plain, report.pulses);
        }
    }

    /// Get the end of a program without another movement.
    const fn left(&self) -> Exit { if self.program.leaves_off() { Exit::Standby } else { Exit::Left } }

    /// Create the program with its first step.
    pub fn new(now: Millis, program: Program, step: Step, context: Context, memory: &mut Memory) -> Self {
        let mut running = Self {
            base: Amounts::default(),
            context,
            drawn: Drawn::default(),
            evaporation: context.evaporation,
            flow: Flow { pulses: 0, since: now },
            mark: now,
            orders: Orders::default(),
            poured: Amounts::default(),
            program,
            stage: Stage::Active(now),
            started: now,
            step,
            ..
        };
        running.enter(now, step, memory);
        running
    }

    /// Start the next part, or end the program.
    fn next_part(&mut self, now: Millis, memory: &mut Memory) -> Option<Exit> {
        let Program::Beverage(Course { index, is_learning }) = self.program else { return Some(self.finished()) };
        let beverage = self.context.beverage;
        let current = beverage.part(index);
        // The cups of a pot are learned as one amount.
        let is_pot = is_learning && beverage.code == POT;
        if is_pot && self.is_ending() && self.poured.coffee < beverage.recipe.coffee {
            return self.finish(now, memory);
        }
        let mut next = index.saturating_add(1);
        while self.is_skipping && current.is_some() && beverage.part(next) == current {
            next = next.saturating_add(1);
        }
        self.renew();
        let Some(part) = beverage.part(next) else {
            self.settle(now, memory);
            return Some(Exit::Done);
        };
        if is_learning && !is_pot && part == Part::Coffee {
            self.poured.coffee = Millilitres::ZERO;
        }
        self.program = Program::Beverage(Course { index: next, is_learning });
        self.context.is_after_milk = current == Some(Part::Milk);
        self.context.is_thrown = false;
        let is_refill = beverage.recipe.dose.is_none() && current == Some(Part::Coffee) && part == Part::Coffee;
        let step = if is_refill {
            Step::Refill(Supply::Powder)
        } else if self.milling.is_some() && part == Part::Coffee {
            Step::Coffee(Coffee::Grind)
        } else {
            start(part, memory.is_loaded)
        };
        self.enter(now, step, memory);
        None
    }

    /// Give the orders of the step.
    fn order(&mut self, now: Millis, begin: Begin, memory: &mut Memory) {
        let phase = self.phase();
        let jobs = &mut memory.jobs;
        let water = match begin {
            Begin::Fresh => phase.water.and_then(|job| remaining(job, self.taken)),
            // A job that was over before the pause stays so.
            Begin::Rest => phase
                .water
                .filter(|_| {
                    let is_watered = self.step.is_watered();
                    self.orders.pump.is_some() || is_watered
                })
                .map(|job| Water { amount: Amount::Resume, ..job }),
        };
        let pump = if phase.keeps_pump {
            self.orders.pump
        } else {
            water.map(|task| Order { job: next(&mut jobs.pump), task })
        };
        self.orders = Orders {
            brew: phase.stroke.map(|task| jobs.movement(task)),
            grinder: phase.grind.map(|task| {
                // The grinder knows what is left of the dose.
                let work = if begin == Begin::Rest { Grind::Resume } else { task };
                self.milling.take().unwrap_or_else(|| Order { job: next(&mut jobs.grinder), task: work })
            }),
            pump,
        };
        if matches!(self.step, Step::Descale(step) if step.is_solution()) && self.orders.pump.is_some() {
            memory.bath = memory.bath.pumped(Millilitres::ZERO);
        }
        if matches!(self.step, Step::Coffee(Coffee::Brew(_) | Coffee::Infuse(_) | Coffee::Prime(_))) {
            memory.is_brewed = true;
        }
        if matches!(self.step, Step::Milk(Milk::Warm)) && self.milling.is_none() {
            let is_free = self.context.is_home && !memory.is_loaded && self.coffee().is_some();
            self.milling = self
                .context
                .beverage
                .recipe
                .dose
                .filter(|_| is_free)
                .map(|dose| Order { job: next(&mut jobs.grinder), task: Grind::Dose(dose) });
            self.is_milled |= self.milling.is_some();
        }
        if self.milling.is_some() || matches!(self.step, Step::Coffee(Coffee::Grind)) && self.orders.grinder.is_some() {
            memory.is_loaded = true;
        }
        self.stage = Stage::Active(now);
        self.flow = Flow { pulses: if begin == Begin::Fresh { 0 } else { self.flow.pulses }, since: now };
    }

    /// Get the current part of a beverage.
    pub fn part(&self) -> Option<Part> {
        let Program::Beverage(course) = self.program else { return None };
        self.context.beverage.part(course.index)
    }

    /// Get the progress in percent.
    pub fn percent(&self, now: Millis) -> u8 {
        let context = &self.context;
        let recipe = &context.beverage.recipe;
        let percent = match self.step {
            Step::Coffee(step) => step.percent(context),
            Step::End(_)
            | Step::Exercise(Exercise::Ask)
            | Step::Filter(Filter::Rest | Filter::Vent)
            | Step::Milk(Milk::Chill(_) | Milk::Cool | Milk::Drain) => 100,
            Step::Flush(step) => step.percent(context),
            Step::Milk(_) => {
                let served = self.steam.and_then(|steam| steam.served).map_or(0, |since| now.since(since));
                served.checked_div(recipe.milk.into()).unwrap_or(0).min(100).saturating_cast()
            },
            Step::Water(step) => step.percent(recipe.water, context.pumped),
            Step::Filter(Filter::Wash) => {
                let share = u32::from(context.pumped.get()).saturating_mul(100);
                share.checked_div(filter::VOLUME.get().into()).unwrap_or(100).min(100).saturating_cast()
            },
            Step::Cleaning(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Refill(_)
            | Step::Repair(_) => 0,
        };
        let is_over = self.context.is_disposing || self.is_exhausted && !self.is_waiting();
        match self.program {
            Program::Beverage(_) if matches!(self.step, Step::End(_)) && self.after != After::Next => 100,
            Program::Beverage(_) if is_over => 100,
            Program::Beverage(course) => context.beverage.progress(course.index, percent),
            Program::Cleaning
            | Program::Descaling
            | Program::Emptying
            | Program::Exercise
            | Program::Filling
            | Program::Filter
            | Program::Repair(_)
            | Program::Rinse
            | Program::SwitchOff
            | Program::SwitchOn => percent,
        }
    }

    /// Get the demand of the step with its end.
    fn phase(&self) -> Phase { self.step.phase(&self.context) }

    /// Get the current amounts.
    pub const fn poured(&self) -> Amounts { self.poured }

    /// Change what a new `step` begins with.
    fn prepare(&mut self, now: Millis, step: Step, memory: &mut Memory) {
        match step {
            Step::Coffee(Coffee::Clear | Coffee::Grind | Coffee::Home) => {
                self.is_tamped = false;
                self.is_warmed = false;
            },
            Step::Coffee(Coffee::Rest(_))
            | Step::Flush(Flush { purpose: Purpose::SwitchOn, step: Position::Press(_) }) => {
                self.mark = now;
            },
            Step::Descale(Descale::Finish) => {
                if memory.bath == Bath::Spent(Effect::Weak) {
                    memory.ledger.rinse();
                } else {
                    memory.ledger.descale();
                }
                memory.bath = Bath::Dry;
                memory.is_descaling = false;
                memory.is_brewed = false;
                memory.chamber = chamber::Heat::default();
            },
            Step::Descale(Descale::Start) => {
                memory.ledger.set(parameter::DESCALING, 1);
                memory.bath = Bath::Dry;
                memory.is_descaling = true;
            },
            Step::Descale(Descale::Refresh(_)) => memory.bath = memory.bath.spent(),
            Step::Empty(Empty::Mark) => {
                // The next start has to fill the circuit, also if the user ends
                // the program now.
                memory.ledger.push(Record::SetBits(parameter::NEW, 1));
                memory.is_brewed = false;
                memory.is_new = true;
            },
            Step::Milk(Milk::Flash) => {
                self.context.steam = falling(self.raised(), self.context.accessory, 0);
                self.steam = Some(Steam { raised: self.raised(), served: None, since: now, worked: None });
            },
            Step::Milk(Milk::Purge) => {
                self.steam = self.steam.map(|steam| Steam { worked: Some(now), ..steam });
            },
            Step::Milk(Milk::Froth) => {
                self.steam = self.steam.map(|steam| Steam { served: Some(now), ..steam });
                memory.has_milk |= !UNSOILED.contains(&self.context.beverage.code);
            },
            Step::Cleaning(_)
            | Step::Coffee(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Filter(_)
            | Step::Flush(_)
            | Step::Milk(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => {},
        }
    }

    /// Go on with the step.
    #[inline(never)]
    fn proceed(&mut self, moment: &Moment<'_>, memory: &mut Memory) -> Option<Exit> {
        let now = moment.now;
        if self.is_paused() {
            return None;
        }
        if !self.step.accepts(&self.context) {
            return self.unfit(moment, memory);
        }
        if self.stage == Stage::Warming {
            if moment.report.is_ready {
                self.go_on(now, memory);
            }
            return None;
        }
        if self.is_clogged(now, moment.report.pulses) {
            memory.notice = Some(Notice { alarm: Alarm::TooFine, since: now });
            self.retreat(now, After::Finish, memory);
            return None;
        }
        let is_supervised = matches!(self.step, Step::Descale(Descale::Run(_)));
        if is_supervised && self.context.thickness.is_some_and(|thickness| thickness >= JAMMED) {
            return Some(Exit::Fault(Fault::BrewBlocked));
        }
        let age = self.age(now);
        let phase = self.phase();
        if matches!(phase.until, Until::Stored(_)) && !moment.is_stored {
            if age < STORING {
                return None;
            }
            // Without an EEPROM the machine is still emptied.
            if !matches!(self.step, Step::Empty(Empty::Mark)) {
                return Some(Exit::Standby);
            }
        }
        if !completion::is_over(self, &phase, age, moment.report) {
            return None;
        }
        if matches!(self.step, Step::Fill(Fill::Main)) && phase.limit.is_some_and(|limit| age >= limit) {
            self.leave_filling(moment.report, Fill::Main, memory);
            self.enter(now, Step::Fill(Fill::Ask), memory);
            return None;
        }
        self.follow(now, memory)
    }

    /// Get the program.
    pub const fn program(&self) -> Program { self.program }

    /// Get what the program waits for.
    pub fn question(&self) -> Option<Question> {
        if self.is_paused() { Some(Question::Refit) } else { self.is_waiting().then(|| self.step.question()) }
    }

    /// Get the higher target of the last heat-up.
    const fn raised(&self) -> Option<Reading> { self.context.raised }

    /// Take over the measurements and count the amounts.
    fn read(&mut self, moment: &Moment<'_>, memory: &mut Memory) {
        let &Moment {
            now,
            observation,
            report,
            fault: _,
            has_command,
            is_idle: _,
            is_storable,
            is_stored,
            link: _,
            request: _,
        } = moment;
        let inputs = &observation.inputs;
        self.commands = self.commands.saturating_add(has_command.into());
        self.evaporation = report.heater.evaporation;
        let context = &mut self.context;
        context.accessory = inputs.accessory;
        context.boiler = report.heater.reading;
        context.is_home = inputs.home;
        context.is_pressed = inputs.pressed;
        context.is_storable = is_storable;
        context.is_stored = is_stored;
        context.is_water_low = inputs.is_water_low;
        context.position = report.position;
        context.raised = report.heater.raised;
        context.stroke = report.stroke;
        context.thickness = report.thickness.or(context.thickness);
        if let Some(Steam { raised, served: _, since, worked: _ }) = self.steam {
            context.steam = falling(raised, inputs.accessory, now.since(since));
        }
        if matches!(self.step, Step::Coffee(Coffee::Press))
            && matches!(inputs.accessory, Accessory::None | Accessory::Unknown)
        {
            // The cooling water needs an accessory.
            self.orders.pump = None;
        }
        let pulses = observation.flow.pulses.wrapping_sub(self.meter.unwrap_or(observation.flow.pulses));
        self.meter = Some(observation.flow.pulses);
        self.tally(pulses, &mut memory.ledger);
        if self.is_paused() {
            return;
        }
        if let (Progress::Done(job) | Progress::Running(job), Some(order)) = (report.pump, self.orders.pump)
            && order.job == job
        {
            let before = self.context.pumped.max(self.taken);
            self.context.pumped = self.taken.saturating_add(report.dispensed);
            if matches!(self.step, Step::Descale(step) if step.is_solution()) {
                memory.bath = memory.bath.pumped(self.context.pumped.saturating_sub(before));
            }
            self.warm(memory);
        }
        self.count(now);
    }

    /// Follow a brew unit whose content is not as expected.
    fn reject(&mut self, now: Millis, reason: Abort, memory: &mut Memory) -> Option<Exit> {
        let (after, pause) = match reason {
            Abort::Blocked => {
                memory.grounds.fill(&mut memory.ledger);
                (After::Finish, PAUSE)
            },
            Abort::NoCoffee => {
                self.context.is_thrown = true;
                (After::Refill, DRIPPING)
            },
            Abort::TooMuchCoffee => {
                memory.notice = Some(Notice { alarm: Alarm::TooMuchCoffee, since: now });
                (After::Finish, DRIPPING)
            },
        };
        if matches!(self.program, Program::Emptying) {
            return Some(Exit::Done);
        }
        self.end_with(after);
        if reason == Abort::Blocked {
            // It is counted as a full container.
            self.context.thickness = None;
        }
        self.enter(now, Step::End(End::Rest(pause, Then::Eject)), memory);
        None
    }

    /// Forget what concerns only the last part.
    fn renew(&mut self) {
        if self.part() == Some(Part::Coffee) {
            self.is_milled = false;
        }
        self.after = After::Next;
        self.has_extra = false;
        self.is_exhausted = false;
        self.is_skipping = false;
        self.is_stopped = false;
        self.steam = None;
    }

    /// Get what the water of a repair counts as after this program.
    pub fn repair_tariff(&self) -> Tariff {
        if matches!(self.program, Program::Beverage(_)) { self.usage() } else { Tariff::Plain }
    }

    /// Follow a new start of the running program.
    fn restart(&mut self, moment: &Moment<'_>, memory: &mut Memory) -> Option<Exit> {
        let now = moment.now;
        match self.program {
            Program::Descaling => {
                let step = if memory.is_descaling {
                    Descale::resumed(memory.bath, self.context.is_water_low)
                } else {
                    Descale::Start
                };
                self.stage = Stage::Active(now);
                self.enter(now, Step::Descale(step), memory);
                None
            },
            Program::Emptying => {
                self.enter(now, Step::Empty(Empty::START), memory);
                None
            },
            Program::Filter if self.is_paused() => {
                self.go_on(now, memory);
                None
            },
            Program::Beverage(_)
            | Program::Cleaning
            | Program::Exercise
            | Program::Filling
            | Program::Filter
            | Program::Repair(_)
            | Program::Rinse
            | Program::SwitchOff
            | Program::SwitchOn => self.proceed(moment, memory),
        }
    }

    /// Go on after the repair of a fault, `None` if the program is over.
    pub fn resume(mut self, now: Millis, memory: &mut Memory) -> Option<Self> {
        self.meter = None;
        self.milling = None;
        match self.program {
            Program::Beverage(_) => {
                self.end_with(After::Finish);
                self.finish(now, memory).is_none().then_some(self)
            },
            Program::Filter => {
                // The user starts the rest.
                self.hold(now);
                Some(self)
            },
            Program::Cleaning
            | Program::Descaling
            | Program::Emptying
            | Program::Exercise
            | Program::Filling
            | Program::Repair(_)
            | Program::Rinse
            | Program::SwitchOff
            | Program::SwitchOn => None,
        }
    }

    /// Whether a paused step goes on by itself when tank and grounds container
    /// are back. The others wait for a command.
    const fn resumes(&self) -> bool {
        match self.step {
            Step::Descale(step) => !step.is_supervised(),
            Step::Empty(_) | Step::Filter(_) => false,
            Step::Cleaning(_)
            | Step::Coffee(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Flush(_)
            | Step::Milk(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => true,
        }
    }

    /// End the part early.
    fn retreat(&mut self, now: Millis, after: After, memory: &mut Memory) {
        self.end_with(after);
        self.is_stopping = false;
        // The coffee after the milk takes what the grinder makes.
        if self.after != After::Next {
            self.milling = None;
        }
        let is_fitted = !matches!(self.context.accessory, Accessory::None | Accessory::Unknown);
        let end = match self.step {
            Step::Coffee(Coffee::Clear | Coffee::Home) => {
                if memory.is_loaded {
                    End::Rest(PAUSE, Then::Press)
                } else {
                    End::Eject
                }
            },
            Step::Coffee(Coffee::Grind | Coffee::Settle | Coffee::Press | Coffee::Dwell(_) | Coffee::Lead(_)) => {
                End::Rest(PAUSE, Then::Press)
            },
            Step::Coffee(_) => End::Rest(DRIPPING, Then::Eject),
            Step::Flush(_) => End::Rest(PAUSE, Then::Eject),
            Step::Milk(_) if is_fitted => End::Vent(self.phase().valves),
            Step::Milk(_) => End::Rest(UNVENTED, Then::Done),
            Step::Cleaning(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Filter(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => End::Rest(PAUSE, Then::Done),
        };
        self.enter(now, Step::End(end), memory);
    }

    /// Follow a job of the pump without flow.
    fn run_dry(&mut self, moment: &Moment<'_>, step: Step, memory: &mut Memory) -> Option<Exit> {
        let now = moment.now;
        let repair = After::Repair(Fault::NoFlow);
        match step {
            Step::Coffee(Coffee::Brew(puck)) if self.is_loose(moment) => {
                self.is_tamped = true;
                self.enter(now, Step::Coffee(Coffee::Repress(puck)), memory);
            },
            Step::Coffee(coffee) if coffee.is_wet(&self.context) => {
                memory.notice = Some(Notice { alarm: Alarm::TooFine, since: now });
                self.retreat(now, After::Finish, memory);
            },
            Step::Descale(stage) => {
                if let Some(dried) = stage.dried() {
                    self.enter(now, Step::Descale(dried), memory);
                }
            },
            Step::Fill(stage) => {
                self.leave_filling(moment.report, stage, memory);
                self.enter(now, Step::Fill(stage.unfinished().unwrap_or(Fill::Ask)), memory);
            },
            Step::Repair(_) => self.enter(now, Step::Repair(Repair::Ask), memory),
            Step::Flush(Flush { purpose, step: _ }) if matches!(purpose, Purpose::SwitchOff | Purpose::SwitchOn) => {
                if purpose == Purpose::SwitchOn {
                    self.after = repair;
                }
                self.enter(now, Step::Flush(Flush { purpose, step: Position::Return }), memory);
            },
            Step::End(_) => {
                self.end_with(repair);
                self.enter(now, Step::End(End::Rest(DRIPPING, Then::Eject)), memory);
            },
            Step::Coffee(_) | Step::Flush(_) => self.retreat(now, repair, memory),
            Step::Cleaning(_)
            | Step::Empty(_)
            | Step::Exercise(_)
            | Step::Filter(_)
            | Step::Milk(_)
            | Step::Refill(_)
            | Step::Water(_) => return Some(Exit::Fault(Fault::NoFlow)),
        }
        None
    }

    /// Follow a job of the pump that has used up the reserve of the tank. A
    /// coffee and its water wait, in most other steps the job is complete.
    fn run_empty(&mut self, moment: &Moment<'_>, step: Step, memory: &mut Memory) -> Option<Exit> {
        let now = moment.now;
        self.was_exhausted = true;
        if step.needs_refill(&self.context) && self.after != After::Off {
            // The rest of the water follows when the tank is refilled.
            self.hold(now);
            self.orders.pump = None;
            self.needs_water = true;
            return None;
        }
        // The next coffee and its water wait by themselves.
        let is_followed = self.after == After::Next && matches!(self.following(), Some(Part::Coffee | Part::Dilution));
        let is_before_coffee = match step {
            Step::Coffee(coffee) => coffee == Coffee::Press || is_followed,
            Step::Flush(_) => is_followed,
            Step::Milk(milk) => milk.exhausted().is_some() && self.after == After::Next && self.coffee().is_some(),
            Step::Cleaning(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Filter(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => false,
        };
        self.is_exhausted = !is_before_coffee;
        if let Step::Fill(stage) = step {
            self.leave_filling(moment.report, stage, memory);
        }
        if let Some(following) = step.exhausted() {
            self.enter(now, following, memory);
            return None;
        }
        match step {
            Step::Milk(_) => {
                // The steam has not reached the outlet yet.
                self.milling = None;
                self.finish(now, memory)
            },
            Step::Filter(_) => {
                self.hold(now);
                // The failed job would end each further step.
                self.orders.pump = None;
                None
            },
            Step::Cleaning(_)
            | Step::Coffee(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Flush(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => {
                self.orders.pump = None;
                // There is no heat for flowing water without any.
                self.is_cold |= matches!(self.phase().heat, Heat::Flow(_));
                None
            },
        }
    }

    /// Whether the time of the step goes on without tank or grounds container,
    /// with heater and valves alone.
    fn runs_on(&self, moment: &Moment<'_>) -> bool {
        self.is_waiting()
            || match self.step {
                Step::Cleaning(step) => step == Cleaning::Rest,
                // Only the container ends the last heat-up.
                Step::Descale(Descale::Warm) => moment.observation.inputs.container,
                Step::Descale(step) => step.is_resting(),
                Step::Fill(step) => matches!(step, Fill::Last | Fill::Rest | Fill::Store),
                Step::Filter(step) => step == Filter::Rest,
                Step::Coffee(_)
                | Step::Empty(_)
                | Step::End(_)
                | Step::Exercise(_)
                | Step::Flush(_)
                | Step::Milk(_)
                | Step::Refill(_)
                | Step::Repair(_)
                | Step::Water(_) => false,
            }
    }

    /// Count the beverage once, unless its coffee was wrong or its water was
    /// not enough.
    pub fn settle(&mut self, now: Millis, memory: &mut Memory) {
        let is_wrong = memory.notice.is_some_and(|notice| now.since(notice.since) < NOTICE);
        let is_short = self.was_exhausted && self.context.is_water_low;
        if matches!(self.program, Program::Beverage(_)) && !self.was_settled && !is_wrong && !is_short {
            statistics::count(&mut memory.ledger, &self.context.beverage, self.drawn);
        }
        self.was_settled = true;
    }

    /// Get the current step.
    pub const fn step(&self) -> Step { self.step }

    /// End the program at the wish of the user.
    fn stop(&mut self, now: Millis, is_closed: bool, memory: &mut Memory) -> Option<Exit> {
        match self.program {
            Program::Beverage(_) | Program::Rinse => {
                if matches!(self.step, Step::Refill(_)) {
                    self.settle(now, memory);
                    return Some(Exit::Done);
                }
                if !is_closed && !self.is_waiting() {
                    // The end needs the brew unit.
                    self.is_stopping |= !self.is_late();
                    self.is_stopped |= !self.is_ending();
                    self.milling = None;
                    if matches!(self.after, After::Next | After::Refill) {
                        self.after = After::Finish;
                    }
                    return None;
                }
                if self.is_late() && !self.is_paused() {
                    self.milling = None;
                    self.is_stopped |= !self.is_ending();
                    self.context.is_before_milk = false;
                    if matches!(self.after, After::Next | After::Refill) {
                        self.after = After::Finish;
                    }
                } else {
                    self.retreat(now, After::Finish, memory);
                }
            },
            Program::Cleaning if matches!(self.step, Step::Cleaning(Cleaning::Ask)) => return Some(Exit::Done),
            Program::Cleaning if !matches!(self.step, Step::Cleaning(Cleaning::Rest)) => {
                self.enter(now, Step::Cleaning(Cleaning::Rest), memory);
            },
            Program::Filter if !matches!(self.step, Step::Filter(Filter::Rest)) => {
                self.enter(now, Step::Filter(Filter::Rest), memory);
            },
            Program::Exercise => {
                memory.due = Due::Never;
                return Some(Exit::On);
            },
            Program::Filling => {
                if let Step::Fill(step) = self.step
                    && let Some(next) = step.unfinished()
                {
                    self.enter(now, Step::Fill(next), memory);
                }
            },
            Program::Repair(_) => self.enter(now, Step::Repair(Repair::Ask), memory),
            Program::Cleaning
            | Program::Descaling
            | Program::Emptying
            | Program::Filter
            | Program::SwitchOff
            | Program::SwitchOn => {},
        }
        None
    }

    /// Count `pulses` of the flow meter.
    fn tally(&mut self, pulses: u32, ledger: &mut Ledger) {
        let drawn = &mut self.drawn;
        if matches!(self.step, Step::Coffee(Coffee::Brew(_) | Coffee::Drip | Coffee::Extra)) {
            drawn.coffee = drawn.coffee.saturating_add(pulses);
        } else if matches!(
            self.step,
            Step::Milk(Milk::Cool) | Step::Water(Pour::Cool(_) | Pour::Delay(_) | Pour::Settle | Pour::Warm)
        ) {
            // It cools the boiler and does not reach the cup.
        } else if matches!(self.step, Step::Flush(_) | Step::Water(_)) {
            drawn.water = drawn.water.saturating_add(pulses);
        } else if matches!(self.step, Step::Milk(_)) {
            drawn.milk = drawn.milk.saturating_add(pulses);
        } else {
            // No content of a beverage.
        }
        let usage = self.usage();
        if usage != Tariff::Free && !matches!(self.program, Program::Beverage(_)) {
            ledger.add(parameter::RINSED, pulses);
        }
        ledger.count(usage, pulses);
    }

    /// End the program and turn the machine off.
    fn turn_off(&mut self, now: Millis, is_closed: bool, memory: &mut Memory) -> Option<Exit> {
        match self.program {
            Program::SwitchOff => None,
            Program::Filling | Program::Repair(Trouble::Missing) => Some(Exit::Standby),
            Program::Descaling | Program::Emptying | Program::Exercise | Program::Repair(_) | Program::SwitchOn => {
                Some(Exit::Off)
            },
            Program::Beverage(_) | Program::Cleaning | Program::Filter | Program::Rinse => {
                let exit = self.stop(now, is_closed, memory);
                if exit.is_some() {
                    return Some(Exit::Off);
                }
                self.after = After::Off;
                None
            },
        }
    }

    /// Whether the machine is off after the program, also after the one that
    /// switches it off.
    pub fn turns_off(&self) -> bool { self.is_leaving() || matches!(self.program, Program::SwitchOff) }

    /// Follow an accessory that does not fit.
    fn unfit(&mut self, moment: &Moment<'_>, memory: &mut Memory) -> Option<Exit> {
        let now = moment.now;
        match self.step {
            Step::Cleaning(Cleaning::Ask) => return Some(Exit::Done),
            Step::Cleaning(_) => self.enter(now, Step::Cleaning(Cleaning::Rest), memory),
            Step::Fill(step) => {
                self.leave_filling(moment.report, step, memory);
                self.enter(now, Step::Fill(Fill::Ask), memory);
            },
            Step::Repair(_) => self.enter(now, Step::Repair(Repair::Ask), memory),
            // The valves close, and the steam needs more time.
            Step::End(_) => self.enter(now, Step::End(End::Rest(UNVENTED, Then::Done)), memory),
            Step::Descale(_) | Step::Empty(_) | Step::Filter(_) => self.hold(now),
            Step::Coffee(_) | Step::Exercise(_) | Step::Flush(_) | Step::Milk(_) | Step::Refill(_) | Step::Water(_) => {
                self.retreat(now, After::Finish, memory);
            },
        }
        None
    }

    /// Get what the water of the step counts as.
    fn usage(&self) -> Tariff {
        match self.program {
            // The cooling water does not evaporate.
            Program::Beverage(_) if matches!(self.step, Step::Milk(step) if step != Milk::Cool) => Tariff::Steam,
            Program::Beverage(_) if self.context.beverage.is_cold() => Tariff::Plain,
            Program::Beverage(_) | Program::Cleaning | Program::Rinse | Program::SwitchOff | Program::SwitchOn => {
                Tariff::Scale
            },
            Program::Repair(_) => self.tariff,
            Program::Emptying if matches!(self.step, Step::Empty(Empty::First)) => Tariff::Plain,
            // The large volume counts only if it ends early.
            Program::Filling if !matches!(self.step, Step::Fill(Fill::Main)) => Tariff::Plain,
            Program::Filter => Tariff::Plain,
            Program::Descaling | Program::Emptying | Program::Exercise | Program::Filling => Tariff::Free,
        }
    }

    /// Wait with all loads off until tank and grounds container are in place,
    /// the tank is refilled and a grounds container that was nearly full is
    /// empty.
    fn wait_for_drawer(&mut self, moment: &Moment<'_>, memory: &mut Memory) -> Option<Exit> {
        if moment.request.is_off() || moment.link >= Link::Silent || moment.is_idle {
            return Some(Exit::Standby);
        }
        let inputs = &moment.observation.inputs;
        if inputs.is_water_low {
            self.must_empty |= memory.grounds.combine(&mut memory.ledger);
        } else if !memory.grounds.is_due(moment.now) {
            self.must_empty = false;
        } else {
            // The container is still full.
        }
        // A descaling asks for its water by itself.
        let is_ready = memory.is_descaling || !inputs.is_water_low && !self.must_empty;
        (inputs.is_closed() && is_ready).then_some(Exit::On)
    }

    /// Get the temperature of the boiler while the machine is open, `None` if
    /// it stays off with closed valves.
    fn waiting(&self) -> Option<Reading> {
        let purpose = match (self.program, self.part()) {
            (_, Some(Part::Coffee)) => return coffee::waiting(&self.context),
            (_, Some(Part::Dilution | Part::PreRinse)) => Purpose::Dilution,
            (Program::Rinse, _) => Purpose::Rinse,
            _ => return None,
        };
        Flush::new(purpose).target(&self.context)
    }

    /// Follow what the present water changes: the warmth of the machine and the
    /// coffee in the brew unit.
    fn warm(&mut self, memory: &mut Memory) {
        let pumped = self.context.pumped;
        match self.step {
            Step::Coffee(Coffee::Brew(_) | Coffee::Extra) if self.context.beverage.is_cold() => {
                memory.warmth = Warmth::Cold;
            },
            Step::Coffee(Coffee::Brew(_) | Coffee::Extra) => {
                if pumped.get() >= MUCH_COFFEE {
                    memory.warmth = Warmth::Hot;
                } else if pumped.get() >= SOME_COFFEE && !self.is_warmed && memory.warmth != Warmth::Hot {
                    memory.warmth = if memory.warmth == Warmth::Cold { Warmth::Warm } else { Warmth::Hot };
                    memory.is_started_warm = false;
                    self.is_warmed = true;
                } else {
                    // Not enough yet, or done.
                }
            },
            Step::Flush(Flush { purpose, step: Position::Extra | Position::Pump })
                if !matches!(purpose, Purpose::SwitchOff | Purpose::SwitchOn) && pumped.get() >= RINSED =>
            {
                memory.is_brewed = false;
            },
            Step::Cleaning(_)
            | Step::Coffee(_)
            | Step::Descale(_)
            | Step::Empty(_)
            | Step::End(_)
            | Step::Exercise(_)
            | Step::Fill(_)
            | Step::Filter(_)
            | Step::Flush(_)
            | Step::Milk(_)
            | Step::Refill(_)
            | Step::Repair(_)
            | Step::Water(_) => {},
        }
    }

    /// Count the water of the program as `tariff`.
    pub const fn with_tariff(mut self, tariff: Tariff) -> Self {
        self.tariff = tariff;
        self
    }
}

/// Get the next number of a job.
const fn next(job: &mut Job) -> Job {
    *job = job.next();
    *job
}

/// Get what remains of `water` after `taken`, `None` for nothing.
fn remaining(water: Water, taken: Millilitres) -> Option<Water> {
    match water.amount {
        Amount::Rest | Amount::Resume | Amount::Time(_) => Some(water),
        Amount::Volume(volume) => {
            let rest = volume.saturating_sub(taken);
            (rest > Millilitres::ZERO).then_some(Water { amount: Amount::Volume(rest), ..water })
        },
    }
}
