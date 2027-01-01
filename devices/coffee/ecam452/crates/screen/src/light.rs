//! Light of the display, which goes out in the standby.

use crate::client::Client;
use ecam_messages::{setting::Brightness, state::Function};
use ecam_model::time::Millis;

/// Times in ms until the light goes out in the standby, which the user
/// chooses.
const STAYS: [u32; 4] = [30_000, 60_000, 300_000, 1_800_000];

/// Light of the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Light {
    /// What the machine did at the last look.
    function: Option<Function>,
    /// Last touch or change of the function.
    last:     Millis,
}

impl Light {
    /// Get the brightness in percent, 0 for a dark display.
    pub fn brightness(&self, now: Millis, client: &Client) -> u8 {
        if !client.is_linked(now) {
            return Brightness::MOST.get();
        }
        if self.is_dark(now, client) {
            return 0;
        }
        let own = client.store().choices().unwrap_or_default();
        if self.function == Some(Function::Standby) && !client.is_updating(now) {
            own.comfort.standby(own.brightness).get()
        } else {
            own.brightness.get()
        }
    }

    /// Follow what the machine does.
    pub fn follow(&mut self, now: Millis, client: &Client) {
        let function = client.state().map(|state| state.function);
        if function != self.function {
            self.function = function;
            self.last = now;
        }
    }

    /// Whether the display is dark.
    pub fn is_dark(&self, now: Millis, client: &Client) -> bool {
        let step = client.store().choices().unwrap_or_default().comfort.dark.get();
        let stay = STAYS.get(usize::from(step)).copied().unwrap_or_default();
        client.is_linked(now)
            && self.function == Some(Function::Standby)
            && !client.is_updating(now)
            && now >= self.last.after(stay)
    }

    /// Create a light that is on.
    pub const fn new(now: Millis) -> Self { Self { function: None, last: now } }

    /// Turn the light on for a touch. Returns whether it was out.
    pub fn touch(&mut self, now: Millis, client: &Client) -> bool {
        let was_dark = self.is_dark(now, client);
        self.last = now;
        was_dark
    }
}
