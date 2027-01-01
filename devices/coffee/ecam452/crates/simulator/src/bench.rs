//! Machine with its board, and what a user does with it.

use crate::{
    board::{Board, Phases, Sensed},
    boiler::FINE,
    defect::{Defect, Task},
    eeprom::Eeprom,
    loads::Loads,
    machine::{Machine, Model},
    monitor::{Breach, Last, Monitor},
    random::Random,
};
use alloc::collections::VecDeque;
use ecam_display::exchange::{Message, Sender};
use ecam_model::{
    command::{Brew, Command, Recipe},
    demand::Demand,
    fault::Fault,
    observation::Accessory,
    record::Record,
    settings::Settings,
    time::Millis,
    units::Temperature,
    view::{Function, Question, View},
};
use ecam_protocol::{
    link::{Link, Received},
    packet::Packet,
};
use ecam_settings::{id::Id, parameters::Parameters};

/// Interval between two blocks of the control board in ms.
const FRAME: u32 = 40;
/// Time in ms that the user thinks before he confirms.
const THINKING: u32 = 1_600;
/// Time in ms from a reset to the first step of the firmware.
const BOOTING: u32 = 10;

/// Who uses the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum User {
    /// Nobody does anything beside the commands of a test.
    Away,
    /// Somebody at a display, whose blocks come from outside.
    Display,
    /// Somebody confirms what the machine asks, and fills the tank.
    Helpful,
}

/// Machine with its board and its user.
#[derive(Clone, Debug)]
pub struct Bench {
    /// Board.
    board:      Board,
    /// Start of the firmware in ms.
    boot:       u32,
    /// Commands of the user.
    commands:   VecDeque<Command>,
    /// Next zero crossing in µs.
    crossing:   u64,
    /// What is broken.
    defects:    Vec<Defect>,
    /// Persistent bytes and the writer.
    eeprom:     Eeprom,
    /// Level of the input for the zero crossings.
    is_high:    bool,
    /// Machine.
    machine:    Machine,
    /// Levels of encoder and flow meter.
    meters:     (bool, bool),
    /// Checks.
    monitor:    Monitor,
    /// Time in ms.
    now:        u32,
    /// Parameters in RAM.
    parameters: Parameters,
    /// First steps of the tasks.
    phases:     Phases,
    /// Random numbers.
    random:     Random,
    /// Changes that the EEPROM did not accept.
    refused:    Vec<Record>,
    /// Restarts by the watchdog.
    resets:     u32,
    /// User.
    user:       User,
}

impl Bench {
    /// Let somebody use the machine at a display.
    pub const fn attach(&mut self) { self.user = User::Display; }

    /// Get the temperature of the boiler.
    pub const fn boiler(&self) -> Temperature { self.machine.boiler() }

    /// Get the broken rules with their first ms.
    pub fn breaches(&self) -> &[(Breach, u32)] { self.monitor.breaches() }

    /// Give an edge to the board, with its time in µs since the start of the
    /// firmware.
    fn cross(&mut self, at: u64, is_high: bool) {
        let pulses = self.board.loads().pulses;
        self.board.cross(at, is_high);
        if self.board.loads().pulses != pulses {
            self.monitor.pulse(self.now, Millis::new(at.wrapping_div(1_000)), &self.board);
        }
    }

    /// Break something.
    pub fn damage(&mut self, defect: Defect) { self.defects.push(defect); }

    /// Get what is broken.
    pub fn defects(&self) -> &[Defect] { &self.defects }

    /// Get what the program asks of the actuators.
    pub const fn demand(&self) -> &Demand { &self.board.snapshot().demand }

    /// Empty the tank.
    pub const fn drain(&mut self) { self.machine.drain(); }

    /// Exchange a block with the display board. The answers are for the next
    /// block and for the radio module.
    pub fn exchange(&mut self, link: &mut Link, sender: Sender, message: &Message) -> (Packet, Option<Packet>) {
        let received = Received::Block(&sender, message);
        let turn = link.handle(self.uptime(), received, &self.board.machine(), &mut self.parameters);
        self.obey(link, turn.command, turn.is_changed);
        (turn.reply, turn.delivery)
    }

    /// Get the fault of the guard.
    pub const fn fault(&self) -> Option<Fault> { self.board.fault() }

    /// Fill the tank.
    pub const fn fill(&mut self) { self.machine.fill(); }

    /// Fit an accessory.
    pub const fn fit(&mut self, accessory: Accessory) { self.machine.fit(accessory); }

    /// Whether the machine has this defect.
    fn has(&self, defect: Defect) -> bool { self.defects.contains(&defect) }

    /// Get the highest temperature of the boiler.
    pub const fn hottest(&self) -> Temperature { self.monitor.hottest() }

    /// Whether the machine waits for a program or is in standby.
    pub const fn is_idle(&self) -> bool { matches!(self.view().function, Function::Ready | Function::Standby) }

    /// Whether the pins of all loads are low.
    pub const fn is_off(&self) -> bool { !self.board.loads().is_any_on(micros(self.now)) }

    /// Whether the auxiliary supply is steady.
    pub const fn is_supplied(&self) -> bool { self.board.is_supplied(self.uptime()) }

    /// Get the last times of the loads.
    pub const fn last(&self) -> Last { self.monitor.last() }

    /// Let the user do nothing by himself.
    pub const fn leave(&mut self) { self.user = User::Away; }

    /// Get the properties of the machine.
    pub const fn machine_model(&self) -> &Model { self.machine.model() }

    /// Handle the zero crossings of this millisecond.
    fn mains(&mut self) {
        let end = micros(self.now.saturating_add(1));
        let is_deaf = self.has(Defect::Hang) || self.has(Defect::Stopped(Task::Power));
        let is_lost = self.has(Defect::MainsLost) || self.has(Defect::CrossingsLost);
        let boot = micros(self.boot);
        while self.crossing < end {
            let at = self.crossing;
            // The half wave wanders a little.
            let drift = self.random.between(0, 60);
            self.crossing = at
                .saturating_add(self.machine.model().half_wave.into())
                .saturating_add(drift.into())
                .saturating_sub(30);
            self.machine.cross(at, self.board.loads(), &self.defects);
            if !is_lost {
                self.is_high = !self.is_high;
                let edge = at.saturating_add(self.machine.model().offset.into());
                if !is_deaf && edge >= boot {
                    self.cross(edge.saturating_sub(boot), self.is_high);
                    self.machine.feed(edge, &self.shifted(), &self.defects);
                }
            }
        }
        if self.has(Defect::Noise) && !is_deaf && self.random.between(0, 9) < 3 {
            let at = micros(self.now).saturating_add(self.random.between(0, 900).into()).saturating_sub(boot);
            let level = !self.is_high;
            self.cross(at, level);
            let back = at.saturating_add(self.random.between(5, 90).into());
            self.cross(back, self.is_high);
            self.machine.feed(at.saturating_add(boot), &self.shifted(), &self.defects);
        }
    }

    /// Mend all defects.
    pub fn mend(&mut self) { self.defects.clear(); }

    /// Mend one `defect`.
    pub fn mend_one(&mut self, defect: Defect) { self.defects.retain(|&own| own != defect); }

    /// Create a machine at the mains.
    pub fn new(model: Model, initial: &Parameters, phases: Phases, seed: u32) -> Self {
        let eeprom = Eeprom::new(initial);
        let parameters = eeprom.read();
        Self {
            board: Board::new(&parameters.settings(), phases, None),
            boot: 0,
            commands: VecDeque::new(),
            crossing: 3_000,
            defects: Vec::new(),
            eeprom,
            is_high: false,
            machine: Machine::new(model),
            meters: (false, false),
            monitor: Monitor::new(),
            now: 0,
            parameters,
            phases,
            random: Random::new(seed),
            refused: Vec::new(),
            resets: 0,
            user: User::Helpful,
        }
    }

    /// Get the time in ms.
    pub const fn now(&self) -> u32 { self.now }

    /// Tell the program a command and changed settings of the `link`.
    fn obey(&mut self, link: &Link, command: Option<Command>, is_changed: bool) {
        let now = self.uptime();
        let heard = Millis::new(now.get().saturating_sub(link.silence(now).into()));
        self.board.hear(heard, command, link.is_user_active(now));
        if is_changed {
            self.board.configure(&self.settings());
        }
    }

    /// Get the value with a number.
    pub fn parameter(&self, number: u16) -> u32 { self.parameters.get(Id::new(number)) }

    /// Press the power key or release it.
    pub const fn press(&mut self, is_pressed: bool) { self.machine.press(is_pressed); }

    /// Get the pumped volume in ml.
    pub const fn pumped(&self) -> i64 { self.machine.pumped() }

    /// Get the changes that the EEPROM did not accept.
    pub fn refused(&self) -> &[Record] { &self.refused }

    /// Handle a request of the radio module, and get the answer.
    pub fn request(&mut self, link: &mut Link, packet: &Packet) -> Option<Packet> {
        let asked = (packet, self.eeprom.status());
        let response = link.request(self.uptime(), asked, &self.board.machine(), &mut self.parameters);
        self.obey(link, response.command, response.is_changed);
        response.reply
    }

    /// Get the restarts by the watchdog.
    pub const fn resets(&self) -> u32 { self.resets }

    /// Run for `time` ms.
    pub fn run(&mut self, time: u32) {
        for _ in 0..time {
            self.step();
        }
    }

    /// Run until `is_reached`, `false` after `limit` ms.
    pub fn run_until<F>(&mut self, limit: u32, mut is_reached: F) -> bool
    where
        F: FnMut(&Self) -> bool,
    {
        for _ in 0..limit {
            if is_reached(self) {
                return true;
            }
            self.step();
        }
        is_reached(self)
    }

    /// Send a command of the user.
    pub fn send(&mut self, command: Command) { self.commands.push_back(command); }

    /// Get what the converter reads from the boiler sensor.
    pub fn sensor(&self) -> u16 { self.machine.readings(&self.defects).0.wrapping_div(FINE) }

    /// Get the settings in the EEPROM.
    pub fn settings(&self) -> Settings { Settings { storage: self.eeprom.status(), ..self.parameters.settings() } }

    /// Get the loads with the time of the machine.
    fn shifted(&self) -> Loads {
        let mut loads = self.board.loads().clone();
        if loads.heater > 0 {
            loads.heater = loads.heater.saturating_add(micros(self.boot));
        }
        loads
    }

    /// Start the beverage with a `code` and a recipe, or the program with this
    /// code.
    pub fn start(&mut self, code: u8, recipe: Option<Recipe>) {
        self.send(recipe.map_or_else(
            || Command::Run(Function::from_code(code).unwrap_or_default()),
            |own| Command::Brew(Brew { code, drink: 1, recipe: own }),
        ));
    }

    /// Advance by 1 ms.
    pub fn step(&mut self) {
        self.now = self.now.saturating_add(1);
        self.mains();
        let pattern = self.board.pattern(self.uptime());
        let volume = self.machine.step(self.board.loads(), pattern, &self.defects);
        let uptime = self.uptime();
        let is_running = self.now > self.boot && !self.has(Defect::Hang);
        let meters = self.machine.meters(self.now, &self.defects);
        if is_running {
            let (encoder, flow) = meters;
            let (old_encoder, old_flow) = self.meters;
            self.board.edges(uptime, (encoder != old_encoder).then_some(encoder), (flow != old_flow).then_some(flow));
        }
        self.meters = meters;
        self.talk(uptime);
        // The search for a reading takes time, and only the converter needs it.
        let (boiler, mains) =
            if self.board.is_converting(uptime) { self.machine.readings(&self.defects) } else { (0, 0) };
        let levels = self.machine.levels(self.now, &self.defects);
        let sensed = Sensed { boiler, defects: &self.defects, levels, mains };
        let is_alive = self.now <= self.boot || self.board.step(uptime, &sensed);
        if is_running {
            self.store();
        }
        self.monitor.check(self.now, uptime, (&self.board, &self.machine), volume);
        if !is_alive {
            self.boot = self.now.saturating_add(BOOTING);
            self.parameters = self.eeprom.read();
            self.eeprom.reset();
            self.board = Board::new(&self.parameters.settings(), self.phases, self.board.fault());
            self.resets = self.resets.saturating_add(1);
            // A restart starts all tasks again.
            self.defects.retain(|&defect| !matches!(defect, Defect::Hang | Defect::Stopped(_)));
        }
    }

    /// Write the changes into the EEPROM. The program hears of those that a
    /// user can choose.
    fn store(&mut self) {
        let mut changed = false;
        while let Some(record) = self.board.record() {
            let before = self.parameters.choices();
            if self.parameters.apply(record).is_err() {
                self.refused.push(record);
            }
            changed |= self.parameters.choices() != before;
        }
        let failed = self.has(Defect::Eeprom);
        if self.eeprom.step(self.uptime(), self.board.access(), &mut self.parameters, failed) || changed {
            self.board.configure(&self.settings());
        }
    }

    /// Let the control board send a block.
    fn talk(&mut self, uptime: Millis) {
        if self.user == User::Display
            || !self.now.is_multiple_of(FRAME)
            || self.has(Defect::Silent)
            || self.now <= self.boot
        {
            return;
        }
        let (function, question) = (self.view().function, self.view().question);
        // What has to be put back is no question to confirm.
        let is_asking =
            question.is_some_and(|own| !matches!(own, Question::BrewUnit | Question::Refit | Question::Refresh));
        if self.user == User::Helpful && (is_asking || self.is_idle()) {
            if function == Function::Emptying {
                self.machine.drain();
            } else if self.machine.is_low() {
                self.machine.fill();
            } else {
                // There is enough water.
            }
        }
        if self.user == User::Helpful && is_asking && self.now.is_multiple_of(THINKING) {
            self.commands.push_back(Command::Confirm);
        }
        let command = self.commands.pop_front();
        self.board.hear(uptime, command, false);
    }

    /// Get the time of the firmware.
    pub const fn uptime(&self) -> Millis { Millis::new(self.now.saturating_sub(self.boot).saturating_cast()) }

    /// Get the state for the user.
    pub const fn view(&self) -> &View { &self.board.snapshot().view }

    /// Get the water in the tank in ml.
    pub const fn water(&self) -> i64 { self.machine.left() }
}

/// Get a time in ms as µs, which 32 bits hold for 71 minutes only.
const fn micros(millis: u32) -> u64 { Millis::new(millis.saturating_cast()).get().saturating_mul(1_000) }
