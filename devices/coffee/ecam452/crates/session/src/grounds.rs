//! Fill level of the grounds container.

use crate::ledger::{Ledger, parameter};
use ecam_model::{observation::Inputs, settings::Settings, time::Millis};

/// Content of a full container in encoder edges of thickness.
const FULL: u16 = 562;
/// Content of a container that counts as full.
const FORCED: u16 = 563;
/// Thickness that is not counted, the play of the brew unit.
const PLAY: u16 = 3;
/// Thickness of a brew unit that is full.
const JAMMED: u16 = 91;
/// Content in percent that counts as full if the tank is refilled anyway.
const NEARLY_FULL: u32 = 81;
/// Thickness of a coffee for the number of coffees that still fit.
const COFFEE: u32 = 59;
/// Longest time in ms with grounds in the container, 72 h.
const STALE: u32 = 259_200_000;
/// Time in ms after which a missing container counts as emptied.
const EMPTYING: u32 = 8_000;

/// Content of the grounds container.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grounds {
    /// Encoder edges of thickness.
    content: u16,
    /// Last moment without grounds.
    empty:   Millis,
    /// Start of the absence of the container.
    missing: Option<Millis>,
}

impl Grounds {
    /// Add a brewing of `thickness`.
    pub fn add(&mut self, thickness: u16, ledger: &mut Ledger) {
        match thickness {
            ..=PLAY => {},
            JAMMED.. => self.fill(ledger),
            _ => {
                self.content = self.content.saturating_add(thickness);
                self.write(ledger);
            },
        }
    }

    /// Treat a container that is nearly full as full, so that the user empties
    /// it with the refill of the tank.
    /// Returns whether it is nearly full.
    pub fn combine(&mut self, ledger: &mut Ledger) -> bool {
        let is_nearly_full = self.percent() >= NEARLY_FULL;
        if is_nearly_full && self.content != FORCED {
            self.content = FORCED;
            ledger.set(parameter::GROUNDS, FORCED.into());
        }
        is_nearly_full
    }

    /// Take the `content` that a telegram has set.
    pub const fn correct(&mut self, content: u16) { self.content = content; }

    /// Treat the container as full.
    pub fn fill(&mut self, ledger: &mut Ledger) {
        self.content = FORCED;
        self.write(ledger);
    }

    /// Whether the user has to empty the container.
    pub const fn is_due(&self, now: Millis) -> bool { self.is_full() || now.since(self.empty) >= STALE }

    /// Whether the container is full.
    pub const fn is_full(&self) -> bool { self.content >= FULL }

    /// Create with the content from `settings`.
    pub const fn new(settings: &Settings) -> Self {
        Self { content: settings.grounds, empty: Millis::START, missing: None }
    }

    /// Get the content in percent of a full container.
    fn percent(&self) -> u32 { u32::from(self.content).saturating_mul(100).checked_div(FULL.into()).unwrap_or(0) }

    /// Reset the content when the container was away for long enough.
    pub fn update(&mut self, now: Millis, inputs: &Inputs, ledger: &mut Ledger) {
        if self.content == 0 {
            self.empty = now;
        }
        if inputs.container {
            self.missing = None;
        } else if now.since(*self.missing.get_or_insert(now)) >= EMPTYING {
            if self.content > 0 {
                self.content = 0;
                self.write(ledger);
            }
        } else {
            // Not long enough yet.
        }
    }

    /// Write the content as the original firmware does.
    fn write(&self, ledger: &mut Ledger) {
        let rest = u32::from(FULL.saturating_sub(self.content));
        let left = if rest == 0 { 0 } else { rest.checked_div(COFFEE).unwrap_or(0).saturating_add(1) };
        ledger.set(parameter::GROUNDS, self.content.into());
        ledger.set(parameter::GROUNDS_SHARE, if self.content == FORCED { 100 } else { self.percent() });
        ledger.set(parameter::GROUNDS_LEFT, left);
    }
}

#[cfg(test)]
mod tests {
    use super::{EMPTYING, FULL, Grounds, STALE};
    use crate::ledger::{Ledger, parameter};
    use ecam_model::{observation::Inputs, record::Record, settings::Settings, time::Millis};

    #[test]
    fn only_a_long_absence_empties_the_container() {
        let mut ledger = Ledger::new(&Settings::default());
        let mut grounds = Grounds::new(&Settings { grounds: FULL, ..Settings::default() });
        let away = Inputs::default();
        let back = Inputs { container: true, ..away };
        grounds.update(Millis::new(0), &away, &mut ledger);
        grounds.update(Millis::new(EMPTYING.strict_sub(1).into()), &away, &mut ledger);
        assert!(grounds.is_full(), "too short");
        grounds.update(Millis::new(EMPTYING.into()), &back, &mut ledger);
        grounds.update(Millis::new(EMPTYING.strict_add(10).into()), &away, &mut ledger);
        assert!(grounds.is_full(), "the time starts again");
        grounds.update(Millis::new(EMPTYING.strict_mul(3).into()), &away, &mut ledger);
        assert_eq!(grounds.content, 0, "emptied");
    }

    #[test]
    fn the_play_of_the_brew_unit_does_not_count() {
        let mut ledger = Ledger::new(&Settings::default());
        let mut grounds = Grounds::new(&Settings::default());
        grounds.add(3, &mut ledger);
        assert_eq!(grounds.content, 0, "play");
        grounds.add(44, &mut ledger);
        assert_eq!(grounds.content, 44, "a coffee");
        grounds.add(90, &mut ledger);
        assert_eq!(grounds.content, 134, "a large one");
        grounds.add(91, &mut ledger);
        assert_eq!((grounds.is_full(), grounds.content), (true, 563), "a full brew unit");
    }

    #[test]
    fn the_control_board_learns_the_rest() {
        let mut ledger = Ledger::new(&Settings::default());
        let mut grounds = Grounds::new(&Settings::default());
        for _ in 0_u8..5 {
            grounds.add(90, &mut ledger);
        }
        assert!(!grounds.combine(&mut ledger) && !grounds.is_full(), "80 % are not enough");
        grounds.add(10, &mut ledger);
        assert!(grounds.combine(&mut ledger) && grounds.is_full(), "nearly full");
        assert_eq!(ledger.take(), Some(Record::Set(parameter::GROUNDS, 563)), "the mark of the original");
        assert_eq!(ledger.take(), Some(Record::Set(parameter::GROUNDS_SHARE, 81)), "percent");
        assert_eq!(ledger.take(), Some(Record::Set(parameter::GROUNDS_LEFT, 2)), "coffees");
    }

    #[test]
    fn old_grounds_are_due() {
        let mut ledger = Ledger::new(&Settings::default());
        let mut grounds = Grounds::new(&Settings::default());
        let closed = Inputs { container: true, ..Inputs::default() };
        grounds.update(Millis::new(STALE.into()), &closed, &mut ledger);
        assert!(!grounds.is_due(Millis::new(STALE.into())), "empty");
        grounds.add(44, &mut ledger);
        assert!(!grounds.is_due(Millis::new(STALE.into())), "fresh");
        assert!(grounds.is_due(Millis::new(STALE.into()).after(STALE)), "after three days");
    }
}
