//! DMA2D.
#![expect(unsafe_code, reason = "its interrupt has to be enabled")]

use core::sync::atomic::{AtomicBool, Ordering, fence};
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
    /// Whether a transfer runs.
    is_busy: AtomicBool,
}

impl Unit {
    /// Wait for the end of the transfer, if one runs. Returns whether the unit
    /// had to be reset, which takes its colours away.
    pub async fn end(&self) -> bool {
        let is_late = self.is_busy.swap(false, Ordering::Relaxed) && with_timeout(LIMIT, ENDED.wait()).await.is_err();
        if is_late {
            self.reset();
        }
        is_late
    }

    /// Whether no transfer runs.
    #[cfg(feature = "surface")]
    pub fn is_idle(&self) -> bool {
        if self.is_busy.load(Ordering::Relaxed) && ENDED.try_take().is_some() {
            self.is_busy.store(false, Ordering::Relaxed);
        }
        !self.is_busy.load(Ordering::Relaxed)
    }

    /// Turn the unit on with its `formats`.
    pub fn new(unit: Peri<'static, DMA2D>, formats: fn()) -> Self {
        let own = Self { _own: unit, formats, is_busy: AtomicBool::new(false) };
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

    /// Start the transfer that was set while no other one runs.
    pub fn start(&self, mode: Mode) {
        ENDED.reset();
        self.is_busy.store(true, Ordering::Relaxed);
        // The unit sees what the program has written before.
        fence(Ordering::SeqCst);
        pac::DMA2D.cr().write(|control| {
            control.set_ceie(true);
            control.set_mode(mode);
            control.set_start(true);
            control.set_tcie(true);
            control.set_teie(true);
        });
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
