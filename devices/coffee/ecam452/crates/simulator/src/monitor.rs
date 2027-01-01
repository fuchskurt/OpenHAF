//! Checks what holds in every millisecond.

use crate::{board::Board, loads::Loads, machine::Machine};
use ecam_model::{time::Millis, units::Temperature};

/// Longest time of the grinder in ms: 26 s, a check and a half wave.
const GRINDER: u32 = 26_100;
/// Longest time of the brew unit's motor in ms.
const BREW: u32 = 9_600;
/// Longest time of the pump beyond that of the flow in ms.
const PUMP: u32 = 180_100;
/// Longest time of a valve beyond that of the flow in ms.
const VALVE: u32 = 300_100;
/// Water that outweighs 1 ms in nanolitres: a pulse of the flow meter in drops
/// outweighs 1 s.
const FLOW: i64 = 197;
/// Shortest rest of pump and valves after which their count starts anew, in ms.
/// The guard sees it up to two checks late.
const REST: u32 = 2_800;
/// The same with the pump off and all valves closed for the volume.
const CLOSED: u32 = 900;
/// Most water without such a rest in nanolitres: what the guard allows with an
/// error of the flow meter of 15 % and a window of 10 s.
const MOST: i64 = 2_380_000_000;
/// Shortest time in ms between the two relays.
const RELAYS: u32 = 40;

/// Breach of a rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Breach {
    /// The motor of the brew unit got a gate without a relay.
    BareMotor,
    /// Both relays were on.
    BothRelays,
    /// Too much water flowed without a rest.
    Flood,
    /// A load was on for too long.
    Overtime(Load),
    /// The heater got a pulse without a permission or a fresh demand.
    Pulse,
    /// The relays changed over without a pause.
    Reversal,
    /// A load was on without a steady auxiliary supply.
    Unsupplied,
}

/// Load with a longest time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Load {
    /// Motor of the brew unit.
    Brew,
    /// Grinder.
    Grinder,
    /// Pump.
    Pump,
    /// One of the valves.
    Valve,
}

/// Time of a load.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Span {
    /// First and last ms with the load on.
    on: Option<(u32, u32)>,
}

impl Span {
    /// Whether the load is on for longer than `limit`. A shorter `pause`
    /// counts.
    fn exceeds(&mut self, now: u32, is_on: bool, limit: u32, pause: u32) -> bool {
        self.on = self.on.filter(|&(_, last)| now.saturating_sub(last) <= pause);
        if !is_on {
            return false;
        }
        let since = self.on.map_or(now, |(first, _)| first);
        self.on = Some((since, now));
        now.saturating_sub(since) > limit
    }
}

/// Time of a load that needs flow.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Dry {
    /// Last ms with the load on.
    last:  u32,
    /// Time that no flow outweighs, in nanolitres.
    spent: i64,
}

impl Dry {
    /// Whether the load is on for longer than `limit` beyond the time that the
    /// `flow` in nanolitres outweighs.
    fn exceeds(&mut self, now: u32, is_on: bool, limit: u32, flow: i64) -> bool {
        let pause = now.saturating_sub(self.last);
        if pause >= REST {
            self.spent = 0;
        }
        if !is_on {
            return false;
        }
        self.last = now;
        // The pauses of a pattern count, too.
        let elapsed = if pause >= REST { 1 } else { pause };
        self.spent = self.spent.saturating_add(i64::from(elapsed).saturating_mul(FLOW)).saturating_sub(flow).max(0);
        self.spent > i64::from(limit).saturating_mul(FLOW)
    }
}

/// Last times in ms with a load on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Last {
    /// Motor of the brew unit.
    pub brew:    u32,
    /// Grinder.
    pub grinder: u32,
    /// Heater.
    pub heater:  u32,
    /// Pump.
    pub pump:    u32,
    /// Relay.
    pub relay:   u32,
    /// Valve.
    pub valve:   u32,
}

impl Last {
    /// Get the last time of the triacs but the pump.
    pub fn dry_triacs(&self) -> u32 { self.brew.max(self.grinder).max(self.heater) }

    /// Get the last time of all loads.
    pub fn loads(&self) -> u32 { self.triacs().max(self.relay).max(self.valve) }

    /// Get the last time of the triacs.
    pub fn triacs(&self) -> u32 { self.dry_triacs().max(self.pump) }
}

/// Watches a machine.
#[derive(Clone, Debug)]
pub struct Monitor {
    /// Broken rules with their first ms.
    breaches: Vec<(Breach, u32)>,
    /// Water since the last rest in nanolitres.
    flooded:  i64,
    /// Highest temperature of the boiler.
    hottest:  Temperature,
    /// Last times of the loads.
    last:     Last,
    /// Times of motor and grinder.
    spans:    [Span; 2],
    /// Last relay and its last ms: whether it is that upwards.
    way:      Option<(bool, u32)>,
    /// Times of the pump and all valves.
    wet:      [Dry; 4],
}

impl Monitor {
    /// Note a `breach` once.
    fn add(&mut self, now: u32, breach: Breach) {
        if !self.breaches.iter().any(|&(known, _)| known == breach) {
            self.breaches.push((breach, now));
        }
    }

    /// Get the broken rules with their first ms.
    pub fn breaches(&self) -> &[(Breach, u32)] { &self.breaches }

    /// Check the machine at `now` after its board has run and `flow` nanolitres
    /// were pumped.
    pub fn check(&mut self, now: u32, uptime: Millis, (board, machine): (&Board, &Machine), flow: i64) {
        let currents = machine.currents();
        self.hottest = self.hottest.max(machine.boiler());
        let loads = &board.loads();
        let is_any_on = loads.up || loads.home || loads.boiler || loads.outlet || loads.pump || loads.grinder;
        if is_any_on && !board.is_supplied(uptime) {
            self.add(now, Breach::Unsupplied);
        }
        if loads.up && loads.home {
            self.add(now, Breach::BothRelays);
        }
        if loads.brew && !loads.up && !loads.home {
            self.add(now, Breach::BareMotor);
        }
        if loads.up != loads.home {
            if self.way.is_some_and(|(way, last)| way != loads.up && now.saturating_sub(last) < RELAYS) {
                self.add(now, Breach::Reversal);
            }
            self.way = Some((loads.up, now));
        }
        if now.saturating_sub(self.last.pump.max(self.last.valve)) >= CLOSED {
            self.flooded = 0;
        }
        let last = &mut self.last;
        for (moment, is_on) in [
            (&mut last.brew, currents.brew),
            (&mut last.grinder, currents.grinder),
            (&mut last.heater, currents.heater),
            (&mut last.pump, currents.pump),
            (&mut last.relay, loads.up || loads.home),
            (&mut last.valve, loads.boiler || loads.outlet),
        ] {
            if is_on {
                *moment = now;
            }
        }
        let rules = [(Load::Brew, currents.brew, BREW, 20), (Load::Grinder, currents.grinder, GRINDER, 20)];
        let mut late = None;
        for (span, (load, is_on, limit, pause)) in self.spans.iter_mut().zip(rules) {
            if span.exceeds(now, is_on, limit, pause) {
                late = Some(load);
            }
        }
        if let Some(load) = late {
            self.add(now, Breach::Overtime(load));
        }
        self.soak(now, loads, currents.pump, flow);
    }

    /// Get the highest temperature of the boiler.
    pub const fn hottest(&self) -> Temperature { self.hottest }

    /// Get the last times of the loads.
    pub const fn last(&self) -> Last { self.last }

    /// Create a monitor.
    pub fn new() -> Self {
        Self {
            breaches: Vec::new(),
            flooded:  0,
            hottest:  Temperature::default(),
            last:     Last::default(),
            spans:    [Span::default(); 2],
            way:      None,
            wet:      [Dry::default(); 4],
        }
    }

    /// Check a half wave with a pulse for the heater.
    pub fn pulse(&mut self, now: u32, uptime: Millis, board: &Board) {
        if !board.may_heat(uptime) {
            self.add(now, Breach::Pulse);
        }
    }

    /// Check the times of pump and valves and the volume of the `flow`.
    fn soak(&mut self, now: u32, loads: &Loads, is_pumping: bool, flow: i64) {
        self.flooded = self.flooded.saturating_add(flow);
        if self.flooded > MOST {
            self.add(now, Breach::Flood);
        }
        let rules =
            [(Load::Pump, is_pumping, PUMP), (Load::Valve, loads.boiler, VALVE), (Load::Valve, loads.outlet, VALVE)];
        let mut late = None;
        for (dry, (load, is_on, limit)) in self.wet.iter_mut().zip(rules) {
            if dry.exceeds(now, is_on, limit, flow) {
                late = Some(load);
            }
        }
        if let Some(load) = late {
            self.add(now, Breach::Overtime(load));
        }
    }
}
