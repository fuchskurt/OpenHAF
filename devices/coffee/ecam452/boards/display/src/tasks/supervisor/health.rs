//! Proof that the surface works, and the temperature of the chip.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::heat::Sensor,
    wires::{Wires, now},
};
use cortex_m::peripheral::SCB;
use ecam_display::trial::{PROOF, Program, Trial};
use ecam_messages::state::Function;
use ecam_model::time::Millis;
use ecam_screen::client::Vitals;
use ecam452_display_chip::mark;

/// Temperature in °C from which on the chip gets a slower clock. It takes
/// 105 °C, and the sensor can show 7 °C too little.
const HOT: i16 = 90;

/// Time in ms between two looks at the temperature.
const PAUSE: u32 = 10_000;

/// State of the program.
pub struct Health {
    /// Time of the next look at the temperature.
    due:    Millis,
    /// Begin of the time without a break in which the power board answers.
    linked: Option<Millis>,
    /// Program that runs.
    own:    Program,
    /// Sensor.
    sensor: Sensor,
    /// Trial of this start, until it is proven.
    trial:  Option<Trial>,
}

impl Health {
    /// Look at all of it.
    pub async fn check(&mut self, wires: &Wires) {
        let time = now();
        if wires.client.borrow().is_linked(time) {
            let since = *self.linked.get_or_insert(time);
            if time >= since.after(PROOF)
                && let Some(trial) = self.trial.take()
            {
                mark::write(trial.proven());
            }
        } else {
            self.linked = None;
        }
        if time < self.due {
            return;
        }
        self.due = time.after(PAUSE);
        let heat = self.sensor.read().await;
        wires.vitals.update(|own| Vitals { heat: heat.and_then(|degrees| degrees.try_into().ok()), ..own });
        let function = wires.client.borrow().state().map(|state| state.function);
        let is_idle = matches!(function, None | Some(Function::Ready | Function::Standby));
        if self.own == Program::Fast && is_idle && heat.is_some_and(|own| own >= HOT) {
            // The clock is the only fault, so the next start keeps the surface.
            mark::write(Trial::cooler().proven());
            SCB::sys_reset();
        }
    }

    /// Begin with the `trial` of this start.
    pub const fn new(sensor: Sensor, trial: Trial) -> Self {
        Self { due: Millis::START, linked: None, own: trial.program(), sensor, trial: Some(trial) }
    }
}
