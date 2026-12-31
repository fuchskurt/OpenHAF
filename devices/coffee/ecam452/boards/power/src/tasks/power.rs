//! Switches the loads at the zero crossings of the mains.

use crate::{
    board::loads::Loads,
    tasks::{millis, now},
    wires::{Asked, Auxiliary, Reader, Sign, Writer},
};
use core::cell::RefCell;
use ecam_control::{
    brew::Drive,
    fresh::Fresh,
    guard::{Switched, permit::Permit},
    machinery::Outputs,
    mains::{Edge, HalfWaves, Supply},
    waves::{Gates, Waves},
};
use ecam_model::{demand::Valves, time::Millis, units::Level};
use embassy_futures::join::join;
use embassy_stm32::{exti::ExtiInput, mode::Async};
use embassy_time::{Duration, Instant, Ticker};

/// Interval of the checks that do not depend on the mains.
const STEP: Duration = Duration::from_millis(10);

/// Time in milliseconds after the supply of the other boards is on until loads
/// may be on.
const SETTLING: u32 = 100;

/// Channels of the task.
pub struct Ports {
    /// What the control asks of the loads.
    pub asked:     Reader<Fresh<Asked>>,
    /// Length of the last half wave.
    pub half_wave: Writer<Option<u16>>,
    /// Permission of the guard.
    pub permit:    Reader<Option<Permit>>,
    /// Sign of life.
    pub sign:      Sign,
    /// Supply of the other boards.
    pub supplied:  Reader<Auxiliary>,
    /// Loads that are on.
    pub switched:  Writer<Switched>,
}

/// Loads and the state of the mains.
struct Stage {
    /// Judge of the zero crossings.
    half_waves: HalfWaves,
    /// Time of the last edge.
    last:       Instant,
    /// Outputs.
    loads:      Loads,
    /// Channels.
    ports:      Ports,
    /// Since when the supply of the other boards is on.
    supplied:   Option<Millis>,
    /// Loads that are on.
    switched:   Switched,
    /// Patterns of the triacs.
    waves:      Waves,
}

impl Stage {
    /// Check mains and permission, with the clock and without the zero
    /// crossings.
    fn check(&mut self, now: Millis) {
        let auxiliary = self.ports.supplied.get();
        self.supplied = match auxiliary {
            Auxiliary::Off => None,
            Auxiliary::On => self.supplied.or(Some(now)),
        };
        self.loads.supply(auxiliary);
        let mut outputs = self.outputs(now);
        match self.half_waves.supply(now) {
            Supply::Good => {},
            Supply::Interrupted => {
                self.loads.withdraw(Gates::default());
                self.switched.brew = false;
                self.switched.grinder = false;
            },
            Supply::Lost => outputs = Outputs::default(),
        }
        let gates = Gates {
            brew:    matches!(outputs.brew, Drive::Motor(_)),
            grinder: outputs.grinder,
            heater:  outputs.heater != Level::OFF,
            pump:    outputs.pump.is_some(),
        };
        self.loads.withdraw(gates);
        self.switched.brew &= gates.brew;
        self.switched.grinder &= gates.grinder;
        self.switched.pump = self.switched.pump.filter(|_| gates.pump);
        self.switched.valves = self.loads.set_relays(outputs.brew, outputs.valves);
        self.publish(now);
    }

    /// Handle an edge of the zero crossing input.
    fn edge(&mut self, at: Instant, is_high: bool) {
        let interval = at.saturating_duration_since(self.last).as_micros().saturating_cast();
        self.last = at;
        let now = millis(at);
        if self.half_waves.judge(now, Edge { interval, is_high }).is_none() {
            return;
        }
        let outputs = self.outputs(now);
        let on = self.loads.half_wave(self.waves.next(&outputs));
        self.switched.brew = on.brew;
        self.switched.grinder = on.grinder;
        self.switched.heater = self.switched.heater.wrapping_add(on.heater.into());
        self.switched.pump = outputs.pump.map(|(pattern, _)| pattern);
        self.publish(now);
    }

    /// Get the outputs that the guard permits. Without a steady supply of the
    /// other boards and of the sensors there are none.
    fn outputs(&self, now: Millis) -> Outputs {
        if self.supplied.is_none_or(|since| now.since(since) < SETTLING) {
            return Outputs::default();
        }
        self.ports.asked.get().get(now).outputs.permitted(now, self.ports.permit.get().as_ref())
    }

    /// Publish the state of the mains and of the loads.
    fn publish(&self, now: Millis) {
        self.ports.half_wave.set(self.half_waves.half_wave(now));
        self.ports.switched.set(self.switched);
    }
}

/// Run the loads.
#[embassy_executor::task]
pub async fn run(mut zero: ExtiInput<'static, Async>, mut loads: Loads, ports: Ports) -> ! {
    loads.set_relays(Drive::Rest, Valves::default());
    let stage = RefCell::new(Stage {
        half_waves: HalfWaves::default(),
        last: Instant::now(),
        loads,
        ports,
        supplied: None,
        switched: Switched::default(),
        waves: Waves::default(),
    });
    let edges = async {
        loop {
            zero.wait_for_any_edge().await;
            stage.borrow_mut().edge(Instant::now(), zero.is_high());
        }
    };
    let checks = async {
        let mut ticks = Ticker::every(STEP);
        loop {
            ticks.next().await;
            let mut part = stage.borrow_mut();
            part.check(now());
            part.ports.sign.count();
        }
    };
    let (never, _): (!, !) = join(edges, checks).await;
    never
}
