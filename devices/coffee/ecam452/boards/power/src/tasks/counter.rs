//! Counts the pulses of flow meter and encoder.

use crate::{tasks::now, wires::Writer};
use ecam_control::pulses::{Encoder, Meter};
use ecam_model::observation::FlowMeter;
use embassy_stm32::{exti::ExtiInput, mode::Async};

/// Channels of the flow meter.
pub struct FlowPorts {
    /// Pulses and rate.
    pub state: Writer<FlowMeter>,
}

/// Channels of the encoder.
pub struct Ports {
    /// Counted edges.
    pub count: Writer<u32>,
}

/// Follow the flow meter on `line`.
#[embassy_executor::task]
pub async fn measure(mut line: ExtiInput<'static, Async>, mut meter: Meter, ports: FlowPorts) -> ! {
    loop {
        line.wait_for_any_edge().await;
        meter.edge(now(), line.is_high());
        ports.state.set(meter.state());
    }
}

/// Count the edges of the encoder on `line`.
#[embassy_executor::task]
pub async fn run(mut line: ExtiInput<'static, Async>, mut counter: Encoder, ports: Ports) -> ! {
    loop {
        line.wait_for_any_edge().await;
        counter.edge(now(), line.is_high());
        ports.count.set(counter.count());
    }
}
