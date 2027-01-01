//! Samples and filters the slow inputs.

use crate::{
    board::switches::Switches,
    tasks::now,
    wires::{Event, Reader, Sign, Writer},
};
use ecam_control::{fresh::Fresh, inputs::Filters};
use ecam_model::{demand::Auxiliary, observation::Inputs};
use embassy_time::{Duration, Timer};

/// Shortest interval of the samples that the filters need.
const STEP: Duration = Duration::from_millis(1);

/// Channels of the task.
pub struct Ports {
    /// Change of a switch of the brew unit.
    pub arrival:  &'static Event,
    /// Filtered inputs.
    pub inputs:   Writer<Fresh<Inputs>>,
    /// Sign of life.
    pub sign:     Sign,
    /// Auxiliary supply.
    pub supplied: Reader<Auxiliary>,
}

/// Sample the inputs.
#[embassy_executor::task]
pub async fn run(switches: Switches, ports: Ports) -> ! {
    let mut filters = Filters::default();
    let mut before = (false, false);
    loop {
        // A ticker would take one moment for many samples after a delay.
        Timer::after(STEP).await;
        let now = now();
        let inputs = filters.sample(now, &switches.levels(now, ports.supplied.get()));
        ports.inputs.set(Fresh::new(now, inputs));
        let ends = (inputs.home, inputs.pressed);
        if ends != before {
            before = ends;
            ports.arrival.signal(());
        }
        ports.sign.count();
    }
}
