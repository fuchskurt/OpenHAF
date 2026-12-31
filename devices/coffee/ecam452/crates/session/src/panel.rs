//! Inputs with memory: the power key, the idle time and the mains.

use crate::input::Events;
use ecam_model::{
    observation::{Accessory, Observation},
    settings::Settings,
    time::Millis,
};

/// Time in ms after a press of the power key in which another one has no
/// effect.
const LOCK: u32 = 500;
/// Time in ms without mains after which the machine goes to standby.
const OUTAGE: u32 = 330;
/// Milliseconds of a minute.
const MINUTE: u32 = 60_000;

/// Accessory, tank and grounds container.
type Fittings = (Accessory, bool, bool);

/// Inputs with memory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Panel {
    /// Time in ms until the machine turns itself off.
    auto_off: u32,
    /// Last change of the accessory.
    changed:  Option<Millis> = None,
    /// Last press of the power key that had an effect.
    clicked:  Option<Millis> = None,
    /// Last fittings.
    fittings: Fittings,
    /// Last use.
    last_use: Millis = Millis::START,
    /// Last time with mains.
    powered:  Millis = Millis::START,
    /// Start of the present press of the power key.
    pressed:  Option<Millis> = None,
}

impl Panel {
    /// Take the time from changed `settings`.
    pub fn configure(&mut self, settings: &Settings) { self.auto_off = auto_off(settings); }

    /// Whether the mains are gone for good.
    pub const fn has_outage(&self, now: Millis) -> bool { now.since(self.powered) >= OUTAGE }

    /// Whether the accessory has changed at `now`.
    pub fn is_changed(&self, now: Millis) -> bool { self.changed == Some(now) }

    /// Whether nobody has used the machine for the time in the settings.
    pub const fn is_idle(&self, now: Millis) -> bool { now.since(self.last_use) >= self.auto_off }

    /// Create with the time from `settings`.
    pub fn new(settings: &Settings) -> Self { Self { auto_off: auto_off(settings), fittings: Fittings::default(), .. } }

    /// Begin the time without a user anew.
    pub const fn touch(&mut self, now: Millis) { self.last_use = now; }

    /// Get the seconds until the machine turns itself off.
    pub const fn until_off(&self, now: Millis) -> u16 {
        // nonzero: a constant.
        self.auto_off.saturating_sub(now.since(self.last_use)).wrapping_div(1_000).saturating_cast()
    }

    /// Update with new inputs. Returns whether the power key was pressed and
    /// released.
    pub fn update(&mut self, now: Millis, observation: &Observation, events: &Events, is_used: bool) -> bool {
        let inputs = &observation.inputs;
        if observation.mains.half_wave.is_some() {
            self.powered = now;
        }
        let fittings = (inputs.accessory, inputs.tank, inputs.container);
        if is_used || events.command.is_some() || inputs.key || fittings != self.fittings {
            self.last_use = now;
        }
        if inputs.accessory != self.fittings.0 {
            self.changed = Some(now);
        }
        self.fittings = fittings;
        self.pressed = inputs.key.then(|| self.pressed.unwrap_or(now));
        let is_locked = self.clicked.is_some_and(|last| now.since(last) < LOCK);
        let is_clicked = inputs.is_clicked && !is_locked;
        if is_clicked {
            self.clicked = Some(now);
        }
        is_clicked
    }
}

/// Get the time in ms until the machine turns itself off.
fn auto_off(settings: &Settings) -> u32 { u32::from(settings.auto_off).saturating_mul(MINUTE) }

#[cfg(test)]
mod tests {
    use super::Panel;
    use crate::input::Events;
    use ecam_model::{
        observation::{Accessory, Inputs, Observation},
        settings::Settings,
        time::Millis,
    };

    /// Update `panel` with a released power key and the accessory.
    fn update(panel: &mut Panel, now: u32, is_clicked: bool, accessory: Accessory) -> bool {
        let inputs = Inputs { accessory, is_clicked, ..Inputs::default() };
        let seen = Observation { inputs, ..Observation::default() };
        panel.update(Millis::new(now.into()), &seen, &Events::default(), false)
    }

    #[test]
    fn changed_settings_act_at_once() {
        let mut panel = Panel::new(&Settings::default());
        panel.configure(&Settings { auto_off: 29, ..Settings::default() });
        assert!(!panel.is_idle(Millis::new(1_739_999)), "not yet");
        assert!(panel.is_idle(Millis::new(1_740_000)), "after 29 minutes");
        assert_eq!(panel.until_off(Millis::new(740_000)), 1_000, "seconds");
    }

    #[test]
    fn the_key_acts_once_for_each_release() {
        let mut panel = Panel::new(&Settings::default());
        assert!(update(&mut panel, 2_000, true, Accessory::None), "released");
        for now in (2_010..2_050).step_by(10) {
            assert!(!update(&mut panel, now, true, Accessory::None), "the same sample of the key");
        }
        assert!(!update(&mut panel, 2_499, true, Accessory::None), "too early");
        assert!(update(&mut panel, 2_500, true, Accessory::None), "pressed again");
    }

    #[test]
    fn a_new_accessory_restarts_the_idle_time() {
        let mut panel = Panel::new(&Settings::default());
        update(&mut panel, 60_000, false, Accessory::Spout);
        assert!(!panel.is_idle(Millis::new(899_999)), "used");
        update(&mut panel, 61_000, false, Accessory::Spout);
        assert!(panel.is_idle(Millis::new(900_000)), "the same accessory is no use");
    }
}
