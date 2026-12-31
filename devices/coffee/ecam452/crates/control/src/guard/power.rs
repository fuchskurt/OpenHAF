//! Comparison of the heater's power with the temperature.

use super::{Evidence, water::pulse};
use crate::mains::boiler_power;
use ecam_model::{
    demand::{Heat, Pattern},
    fault::Fault,
    thermistor::Reading,
    time::Millis,
    units::{Temperature, Volts},
};

/// Heat that has to show in millijoules: 1399 W, the power at 230 V, for the
/// 12 s of the check of the original for full power. The sensor follows still
/// water after about 10 s.
const HEAT: u32 = 16_788_000;
/// Time in which [`HEAT`] has to show in milliseconds, as in the check of the
/// original for still water.
const PATIENCE: u32 = 60_000;
/// Rise that counts in 0.01 K. As far the calculated temperature of the
/// original may be from the sensor.
const RISE: i32 = 400;

/// Most power that a boiler without steam loses, in milliwatts per kelvin above
/// [`ROOM`]. A measured one loses 130 to 200.
const LOSS: u32 = 300;
/// The same with steam, whose water the flow meter does not see completely.
const LOSS_WITH_STEAM: u32 = 600;
/// Temperature of the machine.
const ROOM: Temperature = Temperature::from_degrees(23);
/// Temperature of the coldest water in the tank. Colder water than the guard
/// expects takes heat that seems to have no effect.
const INLET: Temperature = Temperature::from_degrees(5);
/// Heat that warms 1 µl of water by 1 K, in hundredths of a millijoule.
const WARMING: u32 = 419;
/// Heat of a pulse of the flow meter with steam in millijoules: 2660 J turn 1
/// ml of 23 °C into steam of 160 °C, which gives at least 8 pulses. The flow
/// meter misses a part of this water.
const STEAM: u32 = 330_000;
/// Most pulses of the flow meter between two checks. The original counts up to
/// 25.5 in a second.
const FASTEST: u32 = 2;

/// Temperature below which no steam leaves the boiler, where the original
/// counts the heat of the steam from.
const BOILING: Temperature = Temperature::from_degrees(105);
/// Longest time in milliseconds that a sensor may show less with steam without
/// a rise, as in the check of the original for full power.
const SAGGING: u32 = 12_000;
/// Counts of the sensor that are no rise in the same check.
const FLAT: u16 = 10;

/// Length of a slice for the mean power in milliseconds, a tick of the
/// regulator.
const SLICE: u32 = 1_000;
/// Slices above half power that make a fault. The original checks still water
/// every 60 s, and its longest heat-up takes 48 s at 207 V.
const SLICES: u8 = 60;

/// Time in milliseconds after which a heater that is off no longer warms the
/// sensor, which is up to 13 s late.
const REST: u32 = 15_000;
/// Time in milliseconds over which the rise of a resting boiler is measured.
/// As long the original heats after the last pulse of the flow meter.
const WINDOW: u32 = 5_000;
/// Rise within [`WINDOW`] of a heater that cannot be turned off, in 0.01 K.
/// Four of ten half waves at 230 V warm the measured 255 J/K by more.
const STUCK: i32 = 1_070;

/// Length of a half wave in µs while it is unknown.
const HALF_WAVE: u16 = 10_000;
/// Voltage while it is unknown.
const VOLTAGE: Volts = Volts::new(230);

/// Temperature at a moment.
type Mark = (Temperature, Millis);

/// Checks of the heater's effect.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Power {
    /// Time with power in the slice, in µs.
    active: u32,
    /// Slices above half power, less those below.
    busy:   u8,
    /// Lowest temperature since the start of the window, and its start.
    cold:   Option<Mark>,
    /// Counts of the heater pulses and of the flow meter in the last check.
    counts: Option<(u32, u32)>,
    /// Heat beyond the losses without an effect, in millijoules.
    excess: u32,
    /// Lowest temperature since the heat had an effect.
    floor:  Option<Temperature>,
    /// Heat since the start of the window in millijoules.
    heat:   u32,
    /// Temperature of the last good sample.
    known:  Option<Temperature>,
    /// Last check.
    last:   Millis,
    /// Last moment with power or flow.
    moved:  Millis,
    /// Whether the pump worked in the last check.
    pumped: bool,
    /// Lowest reading of a sensor that shows no steam, and the start of its
    /// time.
    sagged: Option<(Reading, Millis)>,
    /// Start of the slice.
    slice:  Millis,
    /// Temperature at the start of the window without power.
    still:  Option<Mark>,
}

impl Power {
    /// Check the pulses since the last check at the present `temperature`. A
    /// bad sample counts like the last good one, so that no heat is forgotten.
    pub fn check(&mut self, now: Millis, seen: &Evidence, temperature: Option<Temperature>) -> Option<Fault> {
        let counts = (seen.switched.heater, seen.flow);
        let (heater, flow) = self.counts.replace(counts).unwrap_or(counts);
        let pulses = seen.switched.heater.wrapping_sub(heater);
        let has_pumped = self.pumped || seen.switched.pump.is_some();
        self.pumped = seen.switched.pump.is_some();
        // Without the pump the pulses of the flow meter are noise.
        let has_flow = has_pumped && seen.flow != flow;
        if pulses > 0 || has_flow {
            self.moved = now;
            self.still = None;
        }
        let half_wave = seen.mains.half_wave.unwrap_or(HALF_WAVE);
        let watts = boiler_power(seen.mains.voltage.unwrap_or(VOLTAGE));
        let wave = u32::from(watts.get()).saturating_mul(half_wave.into()).wrapping_div(1_000);
        let delivered = pulses.saturating_mul(wave);
        let elapsed = now.since(self.last);
        self.last = now;
        self.heat = self.heat.saturating_add(delivered);
        self.active = self.active.saturating_add(pulses.saturating_mul(half_wave.into()));
        if has_flow {
            self.busy = 0;
            self.cold = None;
        }
        if self.is_overused(now) {
            return Some(Fault::HeaterTime);
        }
        self.known = temperature.or(self.known);
        let current = self.known?;
        if self.is_stuck(now, current) {
            return Some(Fault::HeaterStuck);
        }
        let count = if has_flow { seen.flow.wrapping_sub(flow).min(FASTEST) } else { 0 };
        self.excess = self.excess.saturating_sub(count.saturating_mul(share(seen.heat, current)));
        let leak = if matches!(seen.heat, Heat::Steam(_)) { LOSS_WITH_STEAM } else { LOSS };
        let is_wasted = self.is_wasted(elapsed, delivered, current, leak);
        let is_sagging = self.is_sagging(now, seen, current);
        (self.is_useless(now, current) || is_wasted || is_sagging).then_some(Fault::NoRise)
    }

    /// Whether the heater was above half power for too long without flow.
    const fn is_overused(&mut self, now: Millis) -> bool {
        let elapsed = now.since(self.slice);
        if elapsed >= SLICE {
            let half = elapsed.saturating_mul(500);
            let is_high = self.active > half;
            self.busy = if is_high { self.busy.saturating_add(1) } else { self.busy.saturating_sub(1) };
            self.active = 0;
            self.slice = now;
        }
        self.busy >= SLICES
    }

    /// Whether the sensor shows a temperature that makes no steam while there
    /// is some. It then hides a boiler that is too hot.
    fn is_sagging(&mut self, now: Millis, seen: &Evidence, current: Temperature) -> bool {
        if !matches!(seen.heat, Heat::Steam(_)) || seen.switched.pump.is_none() || current >= BOILING {
            self.sagged = None;
            return false;
        }
        let shown = Reading::at(current);
        let recent = self.sagged.filter(|&(lowest, _)| shown <= lowest.saturating_add(FLAT));
        let (lowest, since) = recent.unwrap_or((shown, now));
        self.sagged = Some((lowest.min(shown), since));
        now.since(since) >= SAGGING
    }

    /// Whether the boiler gets hotter although the heater is off.
    fn is_stuck(&mut self, now: Millis, current: Temperature) -> bool {
        if now.since(self.moved) < REST {
            return false;
        }
        let (before, since) = *self.still.get_or_insert((current, now));
        if now.since(since) < WINDOW {
            return false;
        }
        self.still = Some((current, now));
        current.above(before) >= STUCK
    }

    /// Whether the heat does not show.
    fn is_useless(&mut self, now: Millis, current: Temperature) -> bool {
        let window = self.cold.filter(|&(lowest, since)| current.above(lowest) < RISE && now.since(since) <= PATIENCE);
        let Some((lowest, since)) = window else {
            self.cold = Some((current, now));
            self.heat = 0;
            return false;
        };
        self.cold = Some((lowest.min(current), since));
        self.heat >= HEAT
    }

    /// Whether more heat than the losses of `leak` milliwatts per kelvin does
    /// not show, at any temperature and however slowly it comes.
    fn is_wasted(&mut self, elapsed: u32, delivered: u32, current: Temperature, leak: u32) -> bool {
        // Hundredths of a kelvin and milliseconds make 1e-5 of a millijoule.
        let warmth = current.above(ROOM).max(0_i32).unsigned_abs();
        let lost = warmth.saturating_mul(leak).wrapping_div(1_000).saturating_mul(elapsed).wrapping_div(100);
        self.excess = self.excess.saturating_add(delivered).saturating_sub(lost);
        let floor = self.floor.map_or(current, |lowest| lowest.min(current));
        let has_effect = current.above(floor) >= RISE;
        if has_effect {
            self.excess = 0;
        }
        self.floor = Some(if self.excess == 0 { current } else { floor });
        self.excess >= HEAT
    }
}

/// Get the heat in millijoules that a pulse of the flow meter takes from a
/// boiler at `current`. All water counts like that of a pump without a pause,
/// so that an error of the flow meter is no fault.
fn share(heat: Heat, current: Temperature) -> u32 {
    if heat.is_steam() {
        // The first water does not evaporate at once.
        return STEAM;
    }
    let above: u32 = current.above(INLET).max(0_i32).wrapping_div(100).saturating_cast();
    above.saturating_mul(pulse(Pattern::Full)).saturating_mul(WARMING).wrapping_div(100)
}

#[cfg(test)] mod tests;
