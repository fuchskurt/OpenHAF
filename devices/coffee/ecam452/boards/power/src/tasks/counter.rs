//! Counts the pulses of flow meter and encoder.

use crate::{
    tasks::now,
    wires::{Reader, Writer},
};
use ecam_control::pulses::{Encoder, Meter};
use ecam_model::{demand::Auxiliary, observation::FlowMeter};
use embassy_stm32::{exti::ExtiInput, mode::Async};

/// Channels of the flow meter.
pub struct FlowPorts {
    /// Pulses and rate.
    pub state:    Writer<FlowMeter>,
    /// Auxiliary supply.
    pub supplied: Reader<Auxiliary>,
}

/// Channels of the encoder.
pub struct Ports {
    /// Counted edges.
    pub count:    Writer<u32>,
    /// Auxiliary supply.
    pub supplied: Reader<Auxiliary>,
}

/// Follow the flow meter on `line`. Without its supply no edge counts.
#[embassy_executor::task]
pub async fn measure(mut line: ExtiInput<'static, Async>, mut meter: Meter, ports: FlowPorts) -> ! {
    loop {
        line.wait_for_any_edge().await;
        let now = now();
        if ports.supplied.get().is_steady(now) {
            meter.edge(now, line.is_high());
            ports.state.set(meter.state());
        }
    }
}

/// Count the edges of the encoder on `line`. Without its supply none counts.
#[embassy_executor::task]
pub async fn run(mut line: ExtiInput<'static, Async>, mut counter: Encoder, ports: Ports) -> ! {
    loop {
        line.wait_for_any_edge().await;
        let now = now();
        if ports.supplied.get().is_steady(now) {
            counter.edge(now, line.is_high());
            ports.count.set(counter.count());
        }
    }
}
