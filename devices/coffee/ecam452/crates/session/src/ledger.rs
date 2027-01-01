//! Counters that outlast a restart, and the queue of their changes.

pub mod parameter;

use ecam_model::{
    record::{Parameter, Record},
    settings::Settings,
};

/// Most changes that wait. Changes of one value share a place.
const CAPACITY: usize = 48;
/// Counter of the water filter at its end.
const FILTER_END: u32 = 100_000;
/// Counters of the water at which the machine needs descaling, for each
/// hardness.
const SCALE_ENDS: [u32; 4] = [5_000_000, 2_600_000, 1_400_000, 800_000];
/// Limescale of a pulse without a filter.
const HARD: u32 = 10;
/// Limescale of a pulse behind a filter.
const SOFT: u32 = 4;
/// Limescale of a pulse that evaporates, as a multiple.
const STEAM: u32 = 12;

/// Bit of the switches for a water filter.
const FILTER_BIT: u32 = 0x80;
/// Mark of a hardness that was changed.
const HARDNESS_MARK: u32 = 0x10;

/// What a pulse of water counts as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tariff {
    /// Nothing, for descaling and tests.
    Free,
    /// Water that leaves no limescale.
    Plain,
    /// Hot water.
    Scale,
    /// Steam.
    Steam,
}

/// Live counters and the queue of the changes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ledger {
    /// Pulses through the water filter.
    filter:     u32,
    /// Last settings: counter of the filter, limescale and whether there is a
    /// filter.
    given:      (u32, u32, bool),
    /// Hardness of the last settings.
    hardness:   u8,
    /// Whether a water filter is in use.
    has_filter: bool,
    /// Whether water was counted since the last shares.
    is_changed: bool,
    /// Changes, oldest first, without gaps.
    queue:      [Option<Record>; CAPACITY],
    /// Limescale since the last descaling.
    scale:      u32,
}

impl Ledger {
    /// Add `count` to a counter.
    pub fn add(&mut self, parameter: Parameter, count: u32) {
        if count == 0 {
            return;
        }
        if let Some(&mut (Record::Add(_, ref mut total) | Record::Set(_, ref mut total))) = self.find(parameter) {
            *total = total.saturating_add(count);
        } else {
            self.push(Record::Add(parameter, count));
        }
    }

    /// Take changed `settings`. A counter that nobody has changed keeps its
    /// value.
    pub fn configure(&mut self, settings: &Settings) {
        let (filter, scale, has_filter) = self.given;
        if settings.filter != filter {
            self.filter = settings.filter;
        }
        if settings.scale != scale {
            self.scale = settings.scale;
        }
        if settings.hardness != self.hardness {
            self.set(parameter::HARDNESS, HARDNESS_MARK | u32::from(settings.hardness));
        }
        if settings.has_filter != has_filter {
            self.has_filter = settings.has_filter;
        }
        self.given = (settings.filter, settings.scale, settings.has_filter);
        self.hardness = settings.hardness;
    }

    /// Count `pulses` of the flow meter.
    pub fn count(&mut self, tariff: Tariff, pulses: u32) {
        if tariff == Tariff::Free || pulses == 0 {
            return;
        }
        let is_soft = self.has_filter && !self.is_filter_used();
        let rate = if is_soft { SOFT } else { HARD };
        let scale = pulses.saturating_mul(match tariff {
            Tariff::Free | Tariff::Plain => 0,
            Tariff::Scale => rate,
            Tariff::Steam => rate.saturating_mul(STEAM),
        });
        self.scale = self.scale.saturating_add(scale);
        self.add(parameter::SCALE, scale);
        if self.has_filter {
            self.filter = self.filter.saturating_add(pulses);
            self.add(parameter::FILTER, pulses);
        }
        self.add(parameter::WATER, pulses);
        self.is_changed = true;
    }

    /// Reset the counters after a complete descaling.
    pub fn descale(&mut self) {
        self.add(parameter::DESCALINGS, 1);
        for counter in [parameter::DESCALING, parameter::SCALE, parameter::SCALE_SHARE] {
            self.set(counter, 0);
        }
        self.scale = 0;
    }

    /// End the use of the water filter.
    pub fn drop_filter(&mut self) {
        self.has_filter = false;
        self.push(Record::ClearBits(parameter::SWITCHES, FILTER_BIT));
    }

    /// Get the last waiting change of the value of `parameter`.
    fn find(&mut self, parameter: Parameter) -> Option<&mut Record> {
        self.queue
            .iter_mut()
            .rev()
            .flatten()
            .find(|record| matches!(record, Record::Add(known, _) | Record::Set(known, _) if *known == parameter))
    }

    /// Begin the use of a water filter.
    pub fn fit_filter(&mut self) {
        self.has_filter = true;
        self.push(Record::SetBits(parameter::SWITCHES, FILTER_BIT));
    }

    /// Whether all changes were taken.
    pub const fn is_empty(&self) -> bool {
        let [first, ..] = self.queue;
        first.is_none()
    }

    /// Whether there is a water filter that is used up.
    pub const fn is_filter_used(&self) -> bool { self.has_filter && self.filter > FILTER_END }

    /// Whether the machine needs descaling.
    pub fn is_scaled(&self) -> bool { self.scale > self.limit() }

    /// Get the limescale at which the machine needs descaling.
    fn limit(&self) -> u32 {
        SCALE_ENDS.get(usize::from(self.hardness)).or(SCALE_ENDS.last()).copied().unwrap_or(u32::MAX)
    }

    /// Create with the counters of `settings`.
    pub const fn new(settings: &Settings) -> Self {
        Self {
            filter:     settings.filter,
            given:      (settings.filter, settings.scale, settings.has_filter),
            hardness:   settings.hardness,
            has_filter: settings.has_filter,
            is_changed: false,
            queue:      [None; CAPACITY],
            scale:      settings.scale,
        }
    }

    /// Append a change. A full queue drops it.
    pub fn push(&mut self, record: Record) {
        if let Some(place) = self.queue.iter_mut().find(|place| place.is_none()) {
            *place = Some(record);
        }
    }

    /// Count a new water filter.
    pub fn renew_filter(&mut self) {
        self.filter = 0;
        self.set(parameter::FILTER, 0);
        self.set(parameter::FILTER_SHARE, 0);
        self.add(parameter::FILTERS, 1);
    }

    /// Queue the factory reset only if its record can reach the writer.
    pub fn restore(&mut self) -> Option<()> {
        let [.., last] = self.queue;
        if last.is_some() {
            return None;
        }
        self.push(Record::Restore);
        Some(())
    }

    /// End a descaling with too little solution. The reminder stays.
    pub fn rinse(&mut self) { self.set(parameter::DESCALING, 0); }

    /// Set a value.
    pub fn set(&mut self, parameter: Parameter, number: u32) {
        let record = Record::Set(parameter, number);
        if let Some(known) = self.find(parameter) {
            *known = record;
        } else {
            self.push(record);
        }
    }

    /// Write the shares of the limits if water was counted.
    pub fn share(&mut self) {
        if !self.is_changed {
            return;
        }
        self.is_changed = false;
        self.set(parameter::SCALE_SHARE, percent(self.scale, self.limit()));
        self.set(parameter::FILTER_SHARE, percent(self.filter, FILTER_END));
    }

    /// Take the oldest change.
    pub fn take(&mut self) -> Option<Record> {
        let record = self.queue.first_mut().and_then(Option::take)?;
        self.queue.rotate_left(1);
        Some(record)
    }
}

/// Get the share of `limit` in percent.
fn percent(count: u32, limit: u32) -> u32 {
    let share = u64::from(count).saturating_mul(100).checked_div(limit.into());
    share.unwrap_or(0).saturating_cast()
}

#[cfg(test)]
mod tests {
    use super::{CAPACITY, Ledger, Tariff, parameter};
    use alloc::vec::Vec;
    use core::iter;
    use ecam_model::{record::Record, settings::Settings};

    #[test]
    fn a_full_queue_cannot_acknowledge_a_reset() {
        let mut ledger = Ledger::new(&Settings::default());
        for _ in 0..CAPACITY {
            ledger.push(Record::ClearBits(parameter::NEW, 1));
        }
        assert_eq!(ledger.restore(), None);
        assert!(ledger.take().is_some());
        assert_eq!(ledger.restore(), Some(()));
        assert_eq!(drain(&mut ledger).last(), Some(&Record::Restore));
    }

    /// Take all changes.
    fn drain(ledger: &mut Ledger) -> Vec<Record> { iter::from_fn(|| ledger.take()).collect() }

    #[test]
    fn hot_water_counts_ten_times_and_steam_twelve_times_that() {
        let mut ledger = Ledger::new(&Settings::default());
        ledger.count(Tariff::Scale, 7);
        ledger.count(Tariff::Steam, 1);
        ledger.count(Tariff::Plain, 5);
        ledger.count(Tariff::Free, 99);
        assert_eq!(drain(&mut ledger), [Record::Add(parameter::SCALE, 190), Record::Add(parameter::WATER, 13),]);
    }

    #[test]
    fn a_filter_saves_limescale_until_it_is_used_up() {
        let mut ledger = Ledger::new(&Settings { filter: 100_000, has_filter: true, ..Settings::default() });
        ledger.count(Tariff::Scale, 1);
        assert!(ledger.is_filter_used(), "used up");
        assert!(drain(&mut ledger).contains(&Record::Add(parameter::SCALE, 4)), "soft water");
        ledger.count(Tariff::Scale, 1);
        assert!(drain(&mut ledger).contains(&Record::Add(parameter::SCALE, 10)), "hard water");
        ledger.configure(&Settings { filter: 0, has_filter: false, ..Settings::default() });
        assert!(!ledger.is_filter_used(), "the user has taken it out");
    }

    #[test]
    fn descaling_resets_the_counters() {
        let mut ledger = Ledger::new(&Settings { scale: 800_500, ..Settings::default() });
        assert!(ledger.is_scaled(), "due");
        ledger.descale();
        assert!(!ledger.is_scaled(), "done");
        let records = drain(&mut ledger);
        for record in [
            Record::Add(parameter::DESCALINGS, 1),
            Record::Set(parameter::SCALE, 0),
            Record::Set(parameter::DESCALING, 0),
        ] {
            assert!(records.contains(&record), "{record:?}");
        }
    }

    #[test]
    fn settings_that_nobody_changed_keep_the_counters() {
        let settings = Settings { scale: 5, ..Settings::default() };
        let mut ledger = Ledger::new(&settings);
        ledger.count(Tariff::Scale, 100_000);
        ledger.configure(&settings);
        assert!(ledger.is_scaled(), "the count stays");
        ledger.configure(&Settings { scale: 0, ..settings });
        assert!(!ledger.is_scaled(), "somebody reset it");
    }
}
