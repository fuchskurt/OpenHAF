//! Machine for a display that a person uses: the firmware of the power board
//! with its link, the simulated machine, and a radio module with an example of
//! a home.

#[cfg(test)] mod tests;

use crate::{bench::Bench, board::Phases, defect::Defect, example, home::Home, machine::Model};
use ecam_display::exchange::{Message, Sender};
use ecam_messages::{request::Stock, setting::Language};
use ecam_model::{observation::Accessory, view::Function};
use ecam_protocol::{link::Link, packet::Packet};
use ecam_talk::request::Clock;

/// Time in ms for which the power key is pressed.
const PRESS: u32 = 200;

/// First steps of the tasks, each in another ms.
const PHASES: Phases = Phases { control: 1, converter: 2, guard: 3, power: 4, supervisor: 5 };

/// What somebody does at the machine beside its display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_enums, reason = "the page has all of them")]
pub enum Deed {
    /// Take all beans out of the hopper.
    EmptyHopper,
    /// Empty the tank.
    EmptyTank,
    /// Fill beans into the hopper.
    FillHopper,
    /// Fill the tank.
    FillTank,
    /// Put an accessory on the outlet.
    Fit(Accessory),
    /// Press the power key.
    PressPower,
    /// Put the grounds container in.
    PutContainer,
    /// Put the tank in.
    PutTank,
    /// Take the grounds container out.
    TakeContainer,
    /// Take the tank out.
    TakeTank,
}

/// Machine and home.
#[derive(Debug)]
pub struct Play {
    /// Machine with its power board.
    bench:  Bench,
    /// Radio module.
    home:   Home,
    /// Link of the power board.
    link:   Link,
    /// Time in ms until the power key is released.
    press:  u32,
    /// Block that the next exchange sends.
    reply:  Message,
    /// Restarts of the power board.
    resets: u32,
}

impl Play {
    /// Do something at the machine.
    #[inline]
    pub fn act(&mut self, deed: Deed) {
        match deed {
            Deed::EmptyHopper => {
                self.home.set_stock(Stock::Low);
                self.take(Defect::BeansEmpty);
            },
            Deed::EmptyTank => self.bench.drain(),
            Deed::FillHopper => {
                self.home.set_stock(Stock::Enough);
                self.bench.mend_one(Defect::BeansEmpty);
            },
            Deed::FillTank => self.bench.fill(),
            Deed::Fit(accessory) => self.bench.fit(accessory),
            Deed::PressPower => {
                self.bench.press(true);
                self.press = PRESS;
            },
            Deed::PutContainer => self.bench.mend_one(Defect::ContainerMissing),
            Deed::PutTank => self.bench.mend_one(Defect::TankMissing),
            Deed::TakeContainer => self.take(Defect::ContainerMissing),
            Deed::TakeTank => self.take(Defect::TankMissing),
        }
    }

    /// Exchange a block with the display board, whose `message` is sent at the
    /// same time as the one that is returned.
    #[inline]
    pub fn exchange(&mut self, sender: Sender, message: &Message) -> Message {
        let (reply, delivery) = self.bench.exchange(&mut self.link, sender, message);
        if let Some(packet) = delivery {
            self.home.hear(&packet.to_message());
        }
        let sent = self.reply;
        self.reply = reply.to_message();
        sent
    }

    /// Get what the machine does.
    #[inline]
    #[must_use = "the function is only read"]
    pub const fn function(&self) -> Function { self.bench.view().function }

    /// Create a machine in standby whose display and home speak a `language`.
    #[inline]
    #[must_use = "the machine is only made"]
    pub fn new(language: Language, clock: Clock) -> Self {
        let mut bench = Bench::new(Model::default(), &example::parameters(language), PHASES, 1);
        bench.attach();
        Self {
            bench,
            home: Home::new(language, clock),
            link: Link::default(),
            press: 0,
            reply: Message::NONE,
            resets: 0,
        }
    }

    /// Set date and time of the home.
    #[inline]
    pub const fn set_clock(&mut self, clock: Clock) { self.home.set_clock(clock); }

    /// Advance by 1 ms.
    #[inline]
    pub fn step(&mut self) {
        if self.press > 0 {
            self.press = self.press.saturating_sub(1);
            self.bench.press(self.press > 0);
        }
        self.bench.step();
        if self.bench.resets() != self.resets {
            self.resets = self.bench.resets();
            self.link = Link::default();
            self.reply = Message::NONE;
        }
        let now = self.bench.uptime();
        let late = self.link.expire(now);
        let asked = if self.link.module().is_on() { self.home.ask(now) } else { None };
        let answer = asked.and_then(|own| self.bench.request(&mut self.link, &Packet::from_message(&own)));
        for packet in late.into_iter().chain(answer) {
            self.home.hear(&packet.to_message());
        }
    }

    /// Take something out of the machine.
    fn take(&mut self, defect: Defect) {
        self.bench.mend_one(defect);
        self.bench.damage(defect);
    }

    /// Get the water in the tank in ml.
    #[inline]
    #[must_use = "the water is only read"]
    pub const fn water(&self) -> u16 { self.bench.water().saturating_cast() }
}
