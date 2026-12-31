//! Hardware of a desk.

use deskshift_control::{sensors::Frame, stage::Output};

/// Why the hardware has turned the motors off by itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lapse {
    /// The currents were too high.
    Current,
    /// The firmware was too late.
    Time,
}

/// Motors of the desk and its sensors.
///
/// The hardware must turn the motors off by itself when [`Lift::drive`] is not
/// called for some milliseconds, and keep them off during a reset.
#[expect(async_fn_in_trait, reason = "the board spawns the task, so its executor checks the future")]
pub trait Lift {
    /// Set the outputs, for each frame.
    ///
    /// # Errors
    /// If the hardware has turned the motors off already.
    fn drive(&mut self, output: Output) -> Result<(), Lapse>;

    /// Wait for the next frame, `None` if frames are lost.
    async fn frame(&mut self) -> Option<Frame>;

    /// Turn the sensors off. The motors are at rest.
    fn sleep(&mut self);

    /// Turn the sensors on and wait until they are ready.
    async fn wake(&mut self);
}

/// Reset of the chip.
pub trait System {
    /// Turn the motors off and reset the chip.
    fn reset() -> !;
}

/// Watchdog that resets the chip.
///
/// Its clock is independent of the core. The timeout must exceed the erase of a
/// flash page and 50 ms.
pub trait Watchdog {
    /// Restart the timeout.
    fn feed(&mut self);

    /// Start the watchdog.
    fn start(&mut self);
}
