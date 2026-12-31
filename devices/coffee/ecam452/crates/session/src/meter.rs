//! Meter of the energy and the time in which the machine is on.

use crate::ledger::{Ledger, parameter};
use ecam_model::{time::Millis, units::Watts};

/// Milliwatt seconds of a watt hour.
const WATT_HOUR: u32 = 3_600_000;
/// Milliseconds of a minute.
const MINUTE: u32 = 60_000;
/// Longest time in milliseconds between two steps that counts.
const GAP: u32 = 1_000;

/// Whether the machine is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    /// Standby, or before it.
    Off,
    /// Ready, or in a program.
    On,
}

/// Parts of the units that the counters do not have yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Meter {
    /// Energy in milliwatt seconds.
    energy: u32,
    /// Whether the machine was on in the last step, and its time.
    last:   Option<(Use, Millis)>,
    /// Time in milliseconds in which the machine was on.
    time:   u32,
}

impl Meter {
    /// Count the time since the last step, in which the boiler had this
    /// `power`.
    pub fn step(&mut self, now: Millis, state: Use, power: Watts, ledger: &mut Ledger) {
        let Some((before, since)) = self.last.replace((state, now)) else { return };
        let passed = now.since(since).min(GAP);
        self.energy = self.energy.saturating_add(passed.saturating_mul(power.get().into()));
        if let Some(rest) = self.energy.checked_sub(WATT_HOUR) {
            self.energy = rest;
            ledger.add(parameter::ENERGY, 1);
        }
        match (before, state) {
            (Use::Off, Use::On) => ledger.add(parameter::STARTS, 1),
            (Use::On, Use::On) => self.time = self.time.saturating_add(passed),
            (_, Use::Off) => {},
        }
        if let Some(rest) = self.time.checked_sub(MINUTE) {
            self.time = rest;
            ledger.add(parameter::MINUTES, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Meter, Use, Watts};
    use crate::ledger::{Ledger, parameter};
    use alloc::vec::Vec;
    use core::iter;
    use ecam_model::{
        record::{Parameter, Record},
        settings::Settings,
        time::Millis,
    };

    #[test]
    fn energy_time_and_starts_are_counted() {
        let mut ledger = Ledger::new(&Settings::default());
        let mut meter = Meter::default();
        let mut now = Millis::START;
        let mut run = |state, watts, seconds: u32| {
            for _ in 0..seconds.strict_mul(100) {
                now = now.after(10);
                meter.step(now, state, Watts::new(watts), &mut ledger);
            }
        };
        run(Use::Off, 0, 100);
        run(Use::On, 1_400, 60);
        run(Use::On, 50, 361);
        run(Use::Off, 0, 100);
        run(Use::On, 0, 1);
        let mut list: Vec<Record> = iter::from_fn(|| ledger.take()).collect();
        let add = |counter: Parameter, count| Record::Add(counter, count);
        list.sort_by_key(|record| if let &Record::Add(counter, _) = record { counter.get() } else { 0 });
        let expected = [add(parameter::ENERGY, 28), add(parameter::MINUTES, 7), add(parameter::STARTS, 2)];
        assert_eq!(list, expected, "23.3 and 5 Wh, 7 minutes, twice");
    }
}
