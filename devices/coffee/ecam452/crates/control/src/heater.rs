//! Control of the boiler temperature. An observer calculates the boiler behind
//! its slow sensor for water, and another one for steam.
//!
//! [`Heater::step`] is all that the actuators use of it.

mod estimate;
mod gauge;
mod heat_up;
mod observer;
mod steam;

use crate::{mains::boiler_power, rhythm::Rhythm, units::scaled};
use core::ops::RangeInclusive;
use ecam_model::{
    demand::Heat,
    observation::Mains,
    report::{Boiler, Evaporation},
    thermistor::{Reading, temperature},
    time::Millis,
    units::{Level, Temperature, Volts, Watts},
};
use estimate::Estimate;
use gauge::Gauge;
use heat_up::Plan;
use observer::{Input, Observer};
use steam::SteamObserver;

/// Counts below the target from which the boiler is ready.
const NEAR: u16 = 38;
/// Highest temperature with heat for steam, 4 K below the limit of the guard.
/// As far the calculated temperature of the original may be from the sensor.
const HOTTEST: Temperature = Temperature::from_degrees(156);
/// Most by which the sensor is behind a boiler that a coffee has cooled, in
/// 0.01 K.
const BEHIND: i32 = -800;
/// Voltages at which the heater works, those of the guard. Outside of them a
/// heat-up pauses.
const VOLTAGES: RangeInclusive<Volts> = Volts::new(200)..=Volts::new(265);
/// Reading at 0 °C, below which the guard permits no heat and a heat-up pauses.
const FROZEN: Reading = Reading::new(30);
/// Temperature in 0.01 °C from which there is no heat for water, below the
/// limit of the guard by less than a count.
const TOO_HOT: Temperature = Temperature::new(13_590);

/// Power for each kelvin between target and boiler in watts.
const GAIN: i32 = 100;
/// Most power in watts beyond what flowing water should take. A sensor that
/// shows too little cannot ask for more.
const MOST: i32 = 180;
/// Longest time in milliseconds without a pulse of the flow meter in which
/// steam gets heat.
const DRY: u32 = 2_000;
/// Temperature of the water in the tank.
const INLET: Temperature = Temperature::from_degrees(23);

/// What the controller sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seen {
    /// Mean of the boiler sensor.
    pub boiler:      Option<Reading>,
    /// Water of the boiler that evaporated.
    pub evaporation: Evaporation,
    /// Whether water flows.
    pub is_flowing:  bool,
    /// Mains.
    pub mains:       Mains,
    /// Pulses of the water through the boiler since the last step.
    pub pulses:      u32,
    /// Filtered pulses of the flow meter in 10 s.
    pub rate:        u16,
    /// Rhythm of the pump, `None` while it is off.
    pub rhythm:      Option<Rhythm>,
}

/// Measurements that allow heat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Measured {
    /// Full power.
    full:        Watts,
    /// Mean of the boiler sensor.
    reading:     Reading,
    /// Its temperature.
    temperature: Temperature,
}

/// Law for the present use of the boiler.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
enum Law {
    /// Water that flows.
    Flow,
    /// Full power for a time.
    HeatUp(Plan),
    /// Still water.
    Hold,
    /// Off, or a heat-up that is finished.
    #[default]
    Off,
    /// Steam with its start and the last pulse of the flow meter.
    Steam(Millis, Millis),
}

/// Controller of the boiler temperature.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Heater {
    /// Calculated temperature.
    estimate: Estimate,
    /// Flow of the pump.
    gauge:    Gauge,
    /// Present use of the boiler.
    heat:     Heat,
    /// Whether the boiler has the demanded temperature.
    is_ready: bool,
    /// Present law.
    law:      Law,
    /// Level of the power.
    level:    Level,
    /// Temperature of the boiler behind its sensor.
    observer: Observer,
    /// Higher target of the last heat-up for steam.
    raised:   Option<Reading>,
    /// Temperature of the boiler while it makes steam.
    steam:    SteamObserver,
}

impl Heater {
    /// Get the power in watts that brings the boiler to `target` and keeps it
    /// there while `flow` in tenths of a millilitre per second takes heat.
    fn balance(&mut self, now: Millis, shown: Temperature, target: Temperature, flow: u8) -> i32 {
        let body = self.observer.body(shown);
        self.estimate.set(now, body);
        let wanted = target.saturating_add(lead(flow));
        // 4.19 J for 1 ml and 1 K.
        let taken = scaled(wanted.above(INLET).max(0_i32).saturating_mul(flow.into()), 419, 100_000);
        let missing = scaled(wanted.above(body), GAIN, 100).saturating_sub(self.observer.extra());
        taken.saturating_add(if flow > 0 { missing.min(MOST) } else { missing })
    }

    /// Get the law for a new use of the boiler.
    fn begin(&mut self, now: Millis, heat: Heat, seen: &Seen, measured: Measured) -> Law {
        self.is_ready = false;
        self.level = Level::OFF;
        match heat {
            Heat::Flow(_) => {
                self.gauge.clear();
                Law::Flow
            },
            Heat::HeatUp(target) => {
                self.raised = None;
                let start = self.observer.body(measured.temperature);
                Law::HeatUp(Plan::water(start, target.temperature(), measured.full))
            },
            Heat::Hold(_) | Heat::Wet(_) => Law::Hold,
            Heat::Off => Law::Off,
            Heat::Steam(_) => {
                if !self.heat.is_steam() {
                    self.steam.start(now, self.observer.body(measured.temperature), measured.temperature);
                }
                Law::Steam(now, now)
            },
            Heat::SteamUp(target) => {
                // Pulses that are noise let the model cool too far.
                let least = measured.temperature.saturating_add(BEHIND);
                let start = self.observer.body(measured.temperature).max(least);
                self.steam.start(now, start, measured.temperature);
                let (plan, raised) = Plan::steam(start, target, seen.evaporation, measured.full);
                self.raised = raised;
                Law::HeatUp(plan)
            },
        }
    }

    /// Follow the present law and get its level.
    fn follow(&mut self, now: Millis, seen: &Seen, measured: Measured) -> Level {
        let Measured { full, reading, temperature: shown } = measured;
        let target = self.heat.target().unwrap_or_default();
        match self.law {
            Law::Flow => {
                let flow = self.gauge.flow(now, seen.rhythm, seen.rate);
                let power = self.balance(now, shown, target.temperature(), flow);
                let is_off =
                    self.gauge.drop_first() || flow == 0 || target.temperature().above(INLET) < 100 || shown >= TOO_HOT;
                if is_off || !seen.is_flowing { Level::OFF } else { level(power, full) }
            },
            Law::HeatUp(ref mut plan) => {
                // Only the time with power counts.
                if self.level > Level::OFF {
                    plan.advance(self.estimate.past(now));
                }
                // The measured temperature ends the heat-up, too.
                let is_below = if self.heat.is_steam() {
                    self.steam.body().max(shown) < plan.end()
                } else {
                    shown < plan.end().min(TOO_HOT)
                };
                if let Some(present) = plan.at().filter(|_| is_below) {
                    let passed = self.estimate.past(now);
                    self.estimate.set(now, present);
                    return if plan.waits(shown, full, passed) { Level::OFF } else { Level::FULL };
                }
                // The sensor is late, so that steam has its temperature
                // already.
                let end = if self.heat.is_steam() { Some(plan.end()) } else { plan.reached() };
                if let Some(known) = end {
                    self.estimate.correct(known);
                }
                self.law = Law::Off;
                self.is_ready = true;
                Level::OFF
            },
            Law::Hold => {
                self.is_ready = reading > target.saturating_sub(NEAR);
                let power = self.balance(now, shown, target.temperature(), 0);
                if shown >= TOO_HOT { Level::OFF } else { level(power, full) }
            },
            Law::Off => Level::OFF,
            Law::Steam(start, ref mut wet) => {
                if seen.pulses > 0 {
                    *wet = now;
                }
                self.estimate.set(now, self.steam.body());
                if shown > HOTTEST || now.since(*wet) > DRY {
                    return Level::OFF;
                }
                level(self.steam.power(target.temperature(), now.since(start)), full)
            },
        }
    }

    /// Whether the heat-up is finished, or the boiler holds its temperature.
    pub const fn is_ready(&self) -> bool { self.is_ready }

    /// Get the state.
    pub fn report(&self, seen: &Seen) -> Boiler {
        let full = seen.mains.voltage.map_or_default(boiler_power);
        let power = scaled(full.get().into(), self.level.get().into(), 100);
        Boiler {
            evaporation: seen.evaporation,
            flow:        if matches!(self.law, Law::Flow) { self.gauge.last() } else { 0 },
            heating:     if let Law::HeatUp(plan) = self.law { plan.rest() } else { 0 },
            level:       self.level,
            power:       Watts::new(power.saturating_cast()),
            raised:      self.raised,
            reading:     seen.boiler,
        }
    }

    /// Get the level of the power for `heat`. Without a valid reading of
    /// sensor and mains the heater is off, and the present use goes on
    /// afterwards.
    pub fn step(&mut self, now: Millis, heat: Heat, seen: &Seen) -> Level {
        let Some(measured) = measure(seen) else {
            self.level = Level::OFF;
            if self.heat != heat {
                self.heat = Heat::Off;
                self.is_ready = false;
                self.law = Law::Off;
            }
            return Level::OFF;
        };
        self.estimate.age(now);
        let power = scaled(measured.full.get().into(), self.level.get().into(), 100);
        let volume = seen.rhythm.map_or(0_i32, |rhythm| rhythm.microlitres(seen.pulses));
        if self.heat.is_steam() {
            self.steam.step(now, &steam::Input { is_flowing: seen.is_flowing, power, shown: measured.temperature });
            self.observer.start(now, self.steam.body(), measured.temperature);
        }
        self.observer.step(now, &Input {
            is_flowing: seen.is_flowing,
            power,
            shown: measured.temperature,
            water: volume,
        });
        let is_retargeted = matches!((self.heat, heat), (Heat::Steam(_), Heat::Steam(_)));
        if self.heat != heat && !is_retargeted {
            self.law = self.begin(now, heat, seen, measured);
        }
        self.heat = heat;
        self.level = self.follow(now, seen, measured);
        self.level
    }

    /// Get the calculated temperature, or that of the sensor.
    pub fn temperature(&self, now: Millis, boiler: Option<Reading>) -> Option<Temperature> {
        self.estimate.get(now).or_else(|| boiler.map(Reading::temperature))
    }
}

/// Get how much hotter than its target the boiler has to be while `flow` in
/// tenths of a millilitre per second passes it. The original reaches this with
/// its usual water and mains.
fn lead(flow: u8) -> i32 {
    let above = i32::from(flow).saturating_mul(22).saturating_sub(275).max(0_i32).saturating_mul(100).wrapping_shr(7);
    let share = i32::from(flow).saturating_mul(42).saturating_add(3_200);
    scaled(above, 3_200, share)
}

/// Get the level for `power` in watts of a heater with `full` power, off
/// without mains.
fn level(power: i32, full: Watts) -> Level {
    let percent = scaled(power, 100, full.get().into());
    Level::new(percent.max(0_i32).saturating_cast())
}

/// Get the measurements, `None` if one of them allows no heat.
fn measure(seen: &Seen) -> Option<Measured> {
    let reading = seen.boiler.filter(|&shown| shown >= FROZEN)?;
    seen.mains.half_wave?;
    let full = boiler_power(seen.mains.voltage.filter(|volts| VOLTAGES.contains(volts))?);
    Some(Measured { full, reading, temperature: temperature(reading).ok()? })
}

#[cfg(test)] mod tests;
