//! DMA2D.
#![expect(unsafe_code, reason = "its interrupt has to be enabled")]

use core::sync::atomic::{Ordering, fence};
use embassy_stm32::{
    Peri,
    interrupt,
    interrupt::InterruptExt as _,
    pac::{self, dma2d::vals::Mode},
    peripherals::DMA2D,
    rcc,
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, with_timeout};

/// Longest time of a transfer. The whole display takes a few ms.
const LIMIT: Duration = Duration::from_millis(50);

/// End of a transfer.
static ENDED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Unit whose formats of the points never change.
pub struct Unit {
    /// Peripheral.
    _own:    Peri<'static, DMA2D>,
    /// Sets the formats after a reset.
    formats: fn(),
}

impl Unit {
    /// Turn the unit on with its `formats`.
    pub fn new(unit: Peri<'static, DMA2D>, formats: fn()) -> Self {
        let own = Self { _own: unit, formats };
        own.reset();
        // SAFETY: the handler only clears the flags and sets a signal.
        unsafe { interrupt::DMA2D.enable() }
        own
    }

    /// Reset the unit.
    fn reset(&self) {
        rcc::enable_and_reset::<DMA2D>();
        (self.formats)();
    }

    /// Run the transfer that was set.
    pub async fn run(&self, mode: Mode) {
        ENDED.reset();
        // The unit sees what the program has written before.
        fence(Ordering::SeqCst);
        pac::DMA2D.cr().write(|control| {
            control.set_ceie(true);
            control.set_mode(mode);
            control.set_start(true);
            control.set_tcie(true);
            control.set_teie(true);
        });
        if with_timeout(LIMIT, ENDED.wait()).await.is_err() {
            self.reset();
        }
    }
}

/// Handle the end of a transfer.
#[interrupt]
fn DMA2D() {
    pac::DMA2D.ifcr().write(|flags| {
        flags.set_cceif(true);
        flags.set_ctcif(true);
        flags.set_cteif(true);
    });
    ENDED.signal(());
}
