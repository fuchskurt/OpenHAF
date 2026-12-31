//! Independent guard of all loads.

use crate::{
    board::keep::Keeper,
    tasks::now,
    wires::{Asked, Measured, Reader, Sign, Writer},
};
use ecam_control::{
    fresh::Fresh,
    guard::{Evidence, Guard, Sample, Switched, permit::Permit},
};
use ecam_model::{
    fault::Fault,
    observation::{FlowMeter, Inputs, Mains},
};
use embassy_time::{Duration, Ticker};

/// Interval between two checks.
const STEP: Duration = Duration::from_millis(50);

/// Channels of the task.
pub struct Ports {
    /// Number of acknowledged faults.
    pub acknowledged: Reader<u8>,
    /// What the control asks of the loads.
    pub asked:        Reader<Fresh<Asked>>,
    /// Last conversion of the boiler sensor.
    pub boiler:       Reader<Option<Sample>>,
    /// Latched fault.
    pub fault:        Writer<Option<Fault>>,
    /// Flow meter.
    pub flow:         Reader<FlowMeter>,
    /// Length of the last half wave.
    pub half_wave:    Reader<Option<u16>>,
    /// Filtered inputs.
    pub inputs:       Reader<Fresh<Inputs>>,
    /// Filtered readings.
    pub measured:     Reader<Fresh<Measured>>,
    /// Permission for the loads.
    pub permit:       Writer<Option<Permit>>,
    /// Sign of life.
    pub sign:         Sign,
    /// Loads that are on.
    pub switched:     Reader<Switched>,
}

/// Renew the permission while the machine is safe.
#[embassy_executor::task]
pub async fn run(ports: Ports, keeper: Keeper) -> ! {
    let mut guard = Guard::resumed(keeper.fault());
    let mut acknowledged = ports.acknowledged.get();
    let mut ticks = Ticker::every(STEP);
    loop {
        ticks.next().await;
        let count = ports.acknowledged.get();
        if count != acknowledged {
            acknowledged = count;
            guard.acknowledge();
        }
        let now = now();
        let Asked { heat, outputs } = ports.asked.get().get(now);
        let evidence = Evidence {
            boiler: ports.boiler.get(),
            flow: ports.flow.get().pulses,
            heat,
            inputs: ports.inputs.get().get(now),
            level: outputs.heater,
            mains: Mains { half_wave: ports.half_wave.get(), voltage: ports.measured.get().get(now).voltage },
            switched: ports.switched.get(),
        };
        ports.permit.set(Some(guard.check(now, &evidence)));
        let fault = guard.fault();
        if let Some(known) = fault {
            keeper.keep(known);
        }
        ports.fault.set(fault);
        ports.sign.count();
    }
}
