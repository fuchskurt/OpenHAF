//! Limits for the time that a load is on.

use super::{Evidence, water::pulse};
use ecam_model::{demand::Valves, fault::Fault, time::Millis};

/// Longest grinding in milliseconds: 25.5 s and 0.5 s in which the grinder runs
/// out.
const GRINDER: u32 = 26_000;
/// Longest movement of the brew unit in milliseconds: 9 s and its brake of
/// 0.5 s.
const BREW: u32 = 9_500;
/// Longest pumping without flow and longest steam in milliseconds, the longest
/// milk of a recipe.
const PUMP: u32 = 180_000;
/// Longest time of an open valve without flow in milliseconds, the longest test
/// of the service.
const VALVE: u32 = 300_000;
/// Time in milliseconds without flow that each pulse of the flow meter
/// outweighs. The least flow of all patterns has two pulses in 2 s.
const EXTENSION: u32 = 1_000;
/// Most pulses of the flow meter between two checks. The original counts up to
/// 25.5 in a second.
const FASTEST: u32 = 2;
/// Shortest pause of a motor that restarts its time, in milliseconds. The brew
/// unit brakes for as long, and the grinder runs out.
const PAUSE: u32 = 500;
/// Shortest rest that restarts the time of the pump or a valve, in
/// milliseconds. As long pulses can follow the pump.
const REST: u32 = 3_000;
/// Shortest time with the pump off and all valves closed that restarts the
/// volume, in milliseconds, as at the end of the rinse.
const CLOSED: u32 = 1_000;
/// Most water without a rest of [`CLOSED`] in microlitres. The largest run of
/// the original rinses with a tank of water after the descaling: 1658 ml in its
/// entries and the 160 ml that the last one takes below the low level.
const MOST: u32 = 1_818_000;

/// Time of a load that needs flow.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Dry {
    /// Last check with the load on.
    on:    Option<Millis>,
    /// Time without flow in milliseconds.
    spent: u32,
}

impl Dry {
    /// Whether the load is on for longer than `limit` beyond the time that the
    /// `flow` in milliseconds outweighs. Flow gives no credit for later.
    fn exceeds(&mut self, now: Millis, is_on: bool, limit: u32, flow: u32) -> bool {
        if self.on.is_none_or(|last| now.since(last) >= REST) {
            *self = Self::default();
        }
        if !is_on {
            return false;
        }
        let elapsed = self.on.replace(now).map_or(0, |last| now.since(last));
        self.spent = self.spent.saturating_add(elapsed).saturating_sub(flow);
        self.spent > limit
    }
}

/// Time of a load.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Span {
    /// Last check with the load on and the first one before it without a pause.
    on: Option<(Millis, Millis)>,
}

impl Span {
    /// Whether the load is on for longer than `limit`.
    fn exceeds(&mut self, now: Millis, is_on: bool, limit: u32) -> bool {
        self.on = self.on.filter(|&(last, _)| now.since(last) < PAUSE);
        if !is_on {
            return false;
        }
        let since = self.on.map_or(now, |(_, since)| since);
        self.on = Some((now, since));
        now.since(since) > limit
    }
}

/// Water since the last rest.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Volume {
    /// Volume in microlitres.
    total:  u32,
    /// Last check with the pump or a valve on.
    worked: Millis,
}

impl Volume {
    /// Whether `water` in microlitres more makes too much.
    const fn exceeds(&mut self, now: Millis, is_working: bool, water: u32) -> bool {
        if is_working {
            self.worked = now;
        }
        if now.since(self.worked) >= CLOSED {
            self.total = 0;
        }
        self.total = self.total.saturating_add(water);
        self.total > MOST
    }
}

/// Times of all loads but the heater.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Loads {
    /// Valve in the hot path.
    boiler:  Dry,
    /// Motor of the brew unit.
    brew:    Span,
    /// Count of the flow meter in the last check.
    flow:    Option<u32>,
    /// Grinder.
    grinder: Span,
    /// Valve to the outlet.
    outlet:  Dry,
    /// Pump.
    pump:    Dry,
    /// Valve 3.
    spare:   Dry,
    /// Water.
    volume:  Volume,
}

impl Loads {
    /// Check the loads that are on.
    pub fn check(&mut self, now: Millis, seen: &Evidence) -> Option<Fault> {
        let on = &seen.switched;
        let pulses = seen.flow.wrapping_sub(self.flow.replace(seen.flow).unwrap_or(seen.flow));
        // Without the pump the pulses are noise.
        let (count, volume) = on.pump.map_or((0, 0), |pattern| (pulses.min(FASTEST), pulse(pattern)));
        let flow = count.saturating_mul(EXTENSION);
        // Steam has a time of its own, which its flow does not extend.
        let pumping = if seen.heat.is_steam() { 0 } else { flow };
        let is_working = on.pump.is_some() || on.valves != Valves::default();
        let exceeded = [
            self.boiler.exceeds(now, on.valves.boiler, VALVE, flow),
            self.brew.exceeds(now, on.brew, BREW),
            self.grinder.exceeds(now, on.grinder, GRINDER),
            self.outlet.exceeds(now, on.valves.outlet, VALVE, flow),
            self.pump.exceeds(now, on.pump.is_some(), PUMP, pumping),
            self.spare.exceeds(now, on.valves.spare, VALVE, flow),
            self.volume.exceeds(now, is_working, count.saturating_mul(volume)),
        ];
        exceeded.contains(&true).then_some(Fault::LoadTime)
    }
}
