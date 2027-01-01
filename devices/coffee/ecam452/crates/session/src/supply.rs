//! Auxiliary supply of the flow meter, the encoder and the accessory.

use ecam_model::{demand::Auxiliary, observation::Observation, time::Millis};

/// Time in ms without a reason after which the supply turns off.
const REST: u32 = 10_000;

/// Auxiliary supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Supply {
    /// Edges of the encoder and pulses of the flow meter at the last step.
    counts: (u32, u32),
    /// State.
    state:  Auxiliary,
    /// Last moment with a reason.
    used:   Millis,
}

impl Supply {
    /// Get the state.
    pub const fn state(&self) -> Auxiliary { self.state }

    /// Turn the supply on while it `is_needed`, and off when nothing has moved
    /// or flowed for a while.
    pub fn update(&mut self, now: Millis, observation: &Observation, is_needed: bool) {
        let counts = (observation.encoder, observation.flow.pulses);
        if is_needed || counts != self.counts {
            self.used = now;
            if self.state == Auxiliary::Off {
                self.state = Auxiliary::On(now);
            }
        } else if now.since(self.used) >= REST {
            self.state = Auxiliary::Off;
        } else {
            // It may be needed again soon.
        }
        self.counts = counts;
    }
}
