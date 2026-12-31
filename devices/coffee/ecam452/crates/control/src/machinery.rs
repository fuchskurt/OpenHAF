//! All actuators and the rules between them.

use crate::{
    brew::{self, Brew, Drive},
    evaporation,
    flow::Flow,
    grinder::Grinder,
    guard::permit::Permit,
    heater::{self, Heater},
    job::Clearance,
    pump::{self, Pump},
    rhythm::Rhythm,
};
use ecam_model::{
    demand::{Amount, Demand, Heat, Order, Pattern, Stroke, Valves, Water},
    fault::Fault,
    observation::{Inputs, Observation},
    record::Record,
    report::{Evaporation, Progress, Report},
    settings::{Coasts, Contents, Grindings, Settings, Strokes},
    thermistor::Reading,
    time::Millis,
    units::{Level, Millilitres},
};

/// Length of a half wave of a mains of 50 Hz in µs.
const HALF_WAVE: u16 = 10_000;
/// Most cold water after a fault of the boiler.
const CHILL: Millilitres = Millilitres::new(5);

/// What the loads should do.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Outputs {
    /// Brew unit.
    pub brew:    Drive,
    /// Whether the grinder is on.
    pub grinder: bool,
    /// Heater.
    pub heater:  Level,
    /// Pattern of the pump with its properties.
    pub pump:    Option<(Pattern, Rhythm)>,
    /// Valves.
    pub valves:  Valves,
}

impl Outputs {
    /// Get the outputs that `permit` allows at `now`.
    #[inline]
    #[must_use = "the outputs are only computed"]
    pub fn permitted(self, now: Millis, permit: Option<&Permit>) -> Self {
        let Some(valid) = permit.filter(|given| given.valves(now)) else { return Self::default() };
        let heater = if valid.heater(now) { self.heater } else { Level::OFF };
        if valid.loads(now) {
            return Self { heater, ..self };
        }
        let pump = self.pump.filter(|&(pattern, _)| valid.cooling(now) && pattern == Pattern::Full);
        Self { heater, pump, valves: self.valves, ..Self::default() }
    }
}

/// Content of the brew unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Chamber {
    /// Nothing that the grinder made.
    #[default]
    Empty,
    /// Ground coffee.
    Ground,
    /// Pressed coffee.
    Pressed,
}

/// Values that the actuators learned.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Learned {
    /// Coasts of the brew unit.
    coasts:    Coasts,
    /// Content of the tank.
    contents:  Contents,
    /// Last grindings.
    grindings: Grindings,
    /// Empty strokes of the brew unit.
    strokes:   Option<Strokes>,
}

/// All actuators.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Machinery {
    /// Water of the boiler alone that evaporated. Water past it does not fill
    /// it.
    boiler:         Evaporation,
    /// Brew unit.
    brew:           Brew,
    /// Content of the brew unit.
    chamber:        Chamber,
    /// Water of the boiler and the pipes that evaporated.
    evaporation:    Evaporation,
    /// Flow of the pump.
    flow:           Flow,
    /// Grinder.
    grinder:        Grinder,
    /// Heater.
    heater:         Heater,
    /// Whether a fault ended the use of heat, valves or both, until the program
    /// demands neither flow, steam nor a valve.
    is_interrupted: bool,
    /// Learned values that the EEPROM has.
    kept:           Learned,
    /// Outputs of the last step.
    outputs:        Outputs,
    /// Pump.
    pump:           Pump,
}

impl Machinery {
    /// Take from `demand` what a machine with a fault must not do. Afterwards
    /// nothing starts again by itself except holding the boiler warm. In an
    /// open machine no motor works.
    fn allowed(&mut self, inputs: &Inputs, demand: Demand, fault: Option<Fault>) -> Demand {
        if fault.is_some_and(|known| cools(known, &demand)) && inputs.is_closed() {
            return demand;
        }
        let is_working = matches!(demand.heat, Heat::Flow(_) | Heat::Steam(_)) || demand.valves != Valves::default();
        self.is_interrupted = is_working && (self.is_interrupted || fault.is_some());
        if fault.is_some() {
            Demand::default()
        } else if self.is_interrupted {
            Demand { heat: Heat::Off, valves: Valves::default(), ..demand }
        } else {
            demand
        }
    }

    /// Take over what a `record` of the program changes for the actuators.
    #[inline]
    pub fn apply(&mut self, record: Record) {
        match record {
            Record::Contents(contents) => {
                self.pump.set_contents(contents);
                self.kept.contents = contents;
            },
            Record::Strokes(strokes) => {
                self.brew.set_strokes(strokes);
                self.kept.strokes = strokes;
            },
            Record::Add(..)
            | Record::ClearBits(..)
            | Record::Coasts(_)
            | Record::Grindings(_)
            | Record::Restore
            | Record::Set(..)
            | Record::SetBits(..) => {},
        }
    }

    /// Take over the learned values that a telegram has changed from the
    /// settings `known` to `new` ones.
    #[inline]
    pub fn correct(&mut self, known: &Settings, new: &Settings) {
        if new.strokes != known.strokes {
            self.apply(Record::Strokes(new.strokes));
        }
        if new.contents != known.contents {
            self.apply(Record::Contents(new.contents));
        }
        if new.coasts != known.coasts {
            self.brew.set_coasts(new.coasts);
            self.kept.coasts = new.coasts;
        }
        if new.grindings != known.grindings {
            self.grinder.set_grindings(new.grindings);
            self.kept.grindings = new.grindings;
        }
    }

    /// Follow the water of the boiler that evaporates.
    fn evaporate(&mut self, now: Millis, seen: &Observation, heat: Heat, pump: Option<Pattern>) {
        // The job that shows whether water flows again does not count.
        let is_filling = pump.is_some_and(|pattern| pattern != Pattern::Retry);
        let pipes = evaporation::Seen {
            dispensed:    is_filling.then(|| self.pump.dispensed()),
            empty_stroke: self.brew.strokes().map(|strokes| strokes.top),
            is_steaming:  heat.is_steam() || pump.is_some_and(is_steam),
            position:     self.brew.position(),
            temperature:  self.heater.temperature(now, seen.boiler),
        };
        let boiler = evaporation::Seen { dispensed: pipes.dispensed.filter(|_| self.outputs.valves.boiler), ..pipes };
        self.evaporation = evaporation::follow(self.evaporation, pipes);
        self.boiler = evaporation::follow(self.boiler, boiler);
    }

    /// Whether brew unit or grinder keep a new job of the pump waiting.
    fn is_occupied(&self, order: Option<Order<Water>>, is_pressing: bool) -> bool {
        let Some(Order { job: _, task: Water { amount: _, pattern } }) = order else { return false };
        self.brew.is_busy() && !(is_pressing && pattern == Pattern::Cool) && pattern != Pattern::Drain
            || self.grinder.is_busy() && !is_steam(pattern)
    }

    /// Learn from a finished job of the brew unit. Only a `press` ends with the
    /// pressure that the thickness belongs to.
    fn learn(&mut self, inputs: &Inputs, is_press: bool) {
        if !matches!(self.brew.progress(), Progress::Done(_)) {
            return;
        }
        match self.chamber {
            Chamber::Ground if inputs.pressed => {
                self.chamber = Chamber::Pressed;
                if let Some(thickness) = self.brew.thickness(inputs).filter(|_| is_press) {
                    self.grinder.learn(thickness);
                }
            },
            // The coffee falls into the container.
            Chamber::Pressed if inputs.home => self.chamber = Chamber::Empty,
            Chamber::Empty | Chamber::Ground | Chamber::Pressed => {},
        }
    }

    /// Get the learned values.
    const fn learned(&self) -> Learned {
        Learned {
            coasts:    self.brew.coasts(),
            contents:  self.pump.contents(),
            grindings: self.grinder.grindings(),
            strokes:   self.brew.strokes(),
        }
    }

    /// Create the actuators with the learned values of `settings`, all off.
    #[inline]
    #[must_use = "the actuators are needed to run them"]
    pub fn new(settings: &Settings) -> Self {
        let kept = Learned {
            coasts:    settings.coasts,
            contents:  settings.contents,
            grindings: settings.grindings,
            strokes:   settings.strokes,
        };
        Self {
            boiler: Evaporation::default(),
            brew: Brew::new(kept.strokes, kept.coasts),
            chamber: Chamber::default(),
            evaporation: Evaporation::default(),
            flow: Flow::default(),
            grinder: Grinder::new(kept.grindings),
            heater: Heater::default(),
            is_interrupted: false,
            kept,
            outputs: Outputs::default(),
            pump: Pump::new(kept.contents),
        }
    }

    /// Get the next learned value for the EEPROM.
    #[inline]
    #[must_use = "the change is lost otherwise"]
    pub fn record(&mut self) -> Option<Record> {
        let Learned { coasts, contents, grindings, strokes } = self.learned();
        let kept = &mut self.kept;
        if kept.strokes != strokes {
            kept.strokes = strokes;
            return Some(Record::Strokes(strokes));
        }
        if kept.coasts != coasts {
            kept.coasts = coasts;
            return Some(Record::Coasts(coasts));
        }
        if kept.grindings != grindings {
            kept.grindings = grindings;
            return Some(Record::Grindings(grindings));
        }
        (kept.contents != contents).then(|| {
            kept.contents = contents;
            Record::Contents(contents)
        })
    }

    /// Get the report.
    fn report(&self, seen: &Observation, heater: &heater::Seen, fault: Option<Fault>) -> Report {
        Report {
            boiler: seen.boiler.map(Reading::temperature),
            brew: self.brew.progress(),
            direction: self.outputs.brew.direction().filter(|_| self.outputs.brew.is_on()),
            dispensed: self.pump.dispensed(),
            expected: self.grinder.expected(),
            fault,
            grinder: self.grinder.progress(),
            heater: self.heater.report(heater),
            is_ready: self.heater.is_ready(),
            position: self.brew.position(),
            pulses: self.pump.pulses(),
            pump: self.pump.progress(),
            stroke: self.brew.strokes().map(|strokes| strokes.top),
            tank: self.pump.tank(),
            thickness: self.brew.thickness(&seen.inputs),
        }
    }

    /// Advance all actuators, every 10 ms and at once when the brew unit
    /// reaches a switch. A `fault` of the guard turns everything off.
    #[inline(never)]
    pub fn step(
        &mut self,
        now: Millis,
        seen: &Observation,
        demand: &Demand,
        fault: Option<Fault>,
    ) -> (Outputs, Report) {
        let inputs = &seen.inputs;
        let wanted = self.allowed(inputs, *demand, fault);

        // The brew unit moves alone, except that water may cool the boiler
        // while it presses, and air may leave the pipes. Only steam flows while
        // the grinder works.
        let before = self.brew.progress();
        let stroke = wanted.brew.map(|order| order.task);
        let is_pressing = matches!(stroke, Some(Stroke::Measure | Stroke::Press));
        let is_pumping = self
            .pump
            .pattern()
            .is_some_and(|pattern| !(is_pressing && pattern == Pattern::Cool) && pattern != Pattern::Drain);
        let brew = self.brew.step(now, wanted.brew, brew::Seen {
            clearance: clearance(inputs, is_pumping || self.grinder.is_busy()),
            encoder: seen.encoder,
            inputs,
        });
        if self.brew.progress() != before {
            self.learn(inputs, is_pressing);
        }
        let is_wet = self.pump.pattern().is_some_and(|pattern| !is_steam(pattern));
        let grinder = self.grinder.step(now, wanted.grinder, clearance(inputs, self.brew.is_busy() || is_wet));
        if grinder {
            self.chamber = Chamber::Ground;
        }
        let is_occupied = self.is_occupied(wanted.pump, is_pressing);
        let pump = self.pump.step(now, wanted.pump, pump::Seen {
            clearance: clearance(inputs, is_occupied),
            count: seen.flow.pulses,
            half_wave: seen.mains.half_wave,
            inputs,
        });
        let rhythm = pump.map(|(_, rhythm)| rhythm);
        let half_wave = seen.mains.half_wave.unwrap_or(HALF_WAVE);
        let is_flowing = self.flow.step(now, seen.flow.pulses, rhythm, half_wave);
        // Water past the boiler does not cool it.
        let pulses = if self.outputs.valves.boiler { self.flow.fresh() } else { 0 };
        let boiler = heater::Seen {
            boiler: seen.boiler,
            evaporation: self.boiler,
            is_flowing,
            mains: seen.mains,
            pulses,
            rate: self.flow.rate(now, seen.flow.rate),
            rhythm,
        };
        let heater = self.heater.step(now, wanted.heat, &boiler);
        self.evaporate(now, seen, wanted.heat, pump.map(|(pattern, _)| pattern));
        self.outputs = Outputs { brew, grinder, heater, pump, valves: self.valves(wanted.valves) };
        let state = heater::Seen { evaporation: self.evaporation, ..boiler };
        (self.outputs, self.report(seen, &state, fault))
    }

    /// Get the valves. An open one closes in the step after the pump, whose
    /// last half wave is then over.
    const fn valves(&self, demanded: Valves) -> Valves {
        if self.outputs.pump.is_none() {
            return demanded;
        }
        let open = self.outputs.valves;
        Valves {
            boiler: demanded.boiler || open.boiler,
            outlet: demanded.outlet || open.outlet,
            spare:  demanded.spare || open.spare,
        }
    }
}

/// Get whether an actuator may work while others are `is_occupied`.
const fn clearance(inputs: &Inputs, is_occupied: bool) -> Clearance {
    match (inputs.is_closed(), is_occupied) {
        (false, _) => Clearance::Refused,
        (true, false) => Clearance::Free,
        (true, true) => Clearance::Waiting,
    }
}

/// Whether `demand` is the cold water that cools a boiler after a `fault` of
/// its sensor. The guard decides whether it flows.
fn cools(fault: Fault, demand: &Demand) -> bool {
    let is_cold = matches!(demand.pump, Some(Order { job: _, task: Water { amount: Amount::Volume(volume), pattern: Pattern::Full } }) if volume <= CHILL);
    is_cold
        && matches!(fault, Fault::BoilerSensor | Fault::NoRise)
        && demand.heat == Heat::Off
        && demand.brew.is_none()
        && demand.grinder.is_none()
}

/// Whether `pattern` makes steam, which does not pass the brew unit.
const fn is_steam(pattern: Pattern) -> bool { matches!(pattern, Pattern::Steam | Pattern::SteamStart) }

#[cfg(test)] mod tests;
