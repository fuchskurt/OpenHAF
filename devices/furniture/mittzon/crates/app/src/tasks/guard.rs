//! Independent guard of the motors, for an executor of high priority.

use crate::channels::{
    liveness::Sign,
    port::{Reader, Writer},
};
use deskshift_control::{
    guard::{Evidence, Guard, permit::Permit},
    profile::Profile,
    stage::Output,
};
use deskshift_model::fault::Fault;
use embassy_time::{Duration, with_timeout};

/// Longest time between two frames while the motors are on.
const SILENCE: Duration = Duration::from_millis(5);

/// Channels of the guard task.
#[derive(Debug)]
pub struct Ports {
    /// Number of acknowledged faults.
    pub acknowledged: Reader<u32>,
    /// Outputs and measurement of a frame.
    pub evidence:     Reader<Option<Evidence>>,
    /// Latched fault.
    pub fault:        Writer<Option<Fault>>,
    /// Permission for the motors.
    pub permit:       Writer<Permit>,
    /// Liveness counter.
    pub sign:         Sign<'static>,
}

/// Judge each frame, and renew the permission while the desk is safe.
#[inline]
pub async fn run(profile: &'static Profile, mut ports: Ports) -> ! {
    let mut guard = Guard::default();
    let mut is_moving = false;
    loop {
        let seen = if is_moving {
            with_timeout(SILENCE, ports.evidence.changed()).await
        } else {
            // At rest frames may stay away, as during an erase of the flash.
            ports.sign.rest();
            Ok(ports.evidence.changed().await)
        };
        if ports.acknowledged.fresh().is_some() {
            guard.acknowledge();
        }
        match seen {
            Ok(Some(evidence)) => {
                // After a lost frame a resting desk has cleared its outputs,
                // too.
                is_moving = matches!(evidence.output, Output::Drive(..));
                ports.permit.set(guard.check(profile, &evidence));
            },
            Ok(None) => is_moving = false,
            Err(_) => guard.fail(Fault::Converter),
        }
        ports.fault.set(guard.fault());
        ports.sign.count();
    }
}

#[cfg(test)]
mod tests {
    use super::run;
    use crate::channels::wiring::{Wires, connect};
    use alloc::boxed::Box;
    use controller::PROFILE;
    use core::{
        pin::pin,
        task::{Context, Waker},
    };
    use deskshift_control::{guard::Evidence, stage::Output};
    use deskshift_model::{command::Direction, fault::Fault, legs::Legs, units::Duty};
    use embassy_time::{Duration, MockDriver};

    #[test]
    fn only_high_enable_lines_need_a_frame_within_5_ms() {
        let on = Output::Drive(Direction::Up, Legs::both(Duty::OFF));
        for (output, fault) in [(Output::Rest, None), (Output::Clear, None), (on, Some(Fault::Converter))] {
            let wired = connect(Box::leak(Box::new(Wires::new())));
            assert!(wired.is_some(), "all ports are there");
            let Some(ports) = wired else { return };
            let mut context = Context::from_waker(Waker::noop());
            let mut guard = pin!(run(&PROFILE, ports.guard));
            ports.lift.evidence.set(Some(Evidence { output, ..Evidence::default() }));
            assert!(guard.as_mut().poll(&mut context).is_pending(), "it waits");
            MockDriver::get().advance(Duration::from_millis(22));
            assert!(guard.as_mut().poll(&mut context).is_pending(), "it goes on");
            assert_eq!(ports.lift.fault.latest(), fault, "{output:?}");
        }
    }
}
