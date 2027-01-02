//! Watch over the motor currents by the converter itself.

use crate::board::motors;
use embassy_stm32::{adc::AnalogWatchdog, mode::Async, peripherals::ADC1};
use embassy_time::{Duration, Timer};

/// Time between two looks, more than two scans.
const STEP: Duration = Duration::from_micros(200);

/// Looks in a row that show too much current.
const LOOKS: u8 = 3;

/// Watch over the currents.
pub struct Surge(AnalogWatchdog<ADC1, Async>);

impl Surge {
    /// Create the watch.
    pub const fn new(watchdog: AnalogWatchdog<ADC1, Async>) -> Self { Self(watchdog) }

    /// Wait until a current has been too high for 0.6 ms.
    async fn wait(&mut self) {
        loop {
            self.0.wait().await;
            let mut looks = 0_u8;
            while looks < LOOKS {
                let _past: bool = self.0.is_triggered();
                Timer::after(STEP).await;
                if !self.0.is_triggered() {
                    break;
                }
                looks = looks.saturating_add(1);
            }
            if looks >= LOOKS {
                return;
            }
        }
    }
}

/// Turn the motors off when a current is too high.
pub async fn run(mut watch: Surge) -> ! {
    loop {
        watch.wait().await;
        motors::surge();
    }
}
