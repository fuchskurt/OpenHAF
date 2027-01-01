//! Parts of the chip, each with one owner.

use crate::{
    checksum::Checker,
    clock::{Clock, Timer},
    link::Link,
    pins,
    watchdog::Watchdog,
};
use cortex_m::{Peripherals, asm};
use embassy_stm32::pac::RCC;

/// Parts that both programs use.
pub struct Parts {
    /// CRC unit.
    pub checker:  Checker,
    /// Clock.
    pub clock:    Clock,
    /// Core.
    pub core:     Peripherals,
    /// Link to the power board.
    pub link:     Link,
    /// Timer for short waits.
    pub timer:    Timer,
    /// Watchdog.
    pub watchdog: Watchdog,
}

impl Parts {
    /// Set the parts up, with the lights and the display off. There is one
    /// `core`.
    #[inline]
    #[must_use = "the parts are only set up"]
    pub fn new(core: Peripherals) -> Self {
        RCC.ahb4enr().modify(|clocks| {
            clocks.set_gpioaen(true);
            clocks.set_gpioben(true);
            clocks.set_gpiocen(true);
            clocks.set_gpioden(true);
            clocks.set_gpioeen(true);
        });
        let _enabled = RCC.ahb4enr().read();
        pins::hold();
        let timer = Timer::new();
        Self {
            checker: Checker::new(),
            clock: Clock::new(timer),
            core,
            link: Link::new(timer),
            timer,
            watchdog: Watchdog::new(),
        }
    }
}

/// Reset these parts, the clock and the pins. Only the watchdog is not as
/// after a reset of the chip then.
#[inline]
pub fn release(_link: Link) {
    RCC.apb1lrstr().modify(|resets| {
        resets.set_spi2rst(true);
        resets.set_tim5rst(true);
    });
    RCC.ahb1rstr().modify(|resets| resets.set_crcrst(true));
    RCC.ahb4rstr().modify(|resets| {
        resets.set_gpioarst(true);
        resets.set_gpiobrst(true);
        resets.set_gpiocrst(true);
        resets.set_gpiodrst(true);
        resets.set_gpioerst(true);
    });
    let _reset = RCC.ahb4rstr().read();
    RCC.apb1lrstr().write(|_none| {});
    RCC.ahb1rstr().write(|_none| {});
    RCC.ahb4rstr().write(|_none| {});
    RCC.apb1lenr().modify(|clocks| {
        clocks.set_spi2en(false);
        clocks.set_tim5en(false);
    });
    RCC.ahb1enr().modify(|clocks| clocks.set_crcen(false));
    RCC.ahb4enr().modify(|clocks| {
        clocks.set_gpioaen(false);
        clocks.set_gpioben(false);
        clocks.set_gpiocen(false);
        clocks.set_gpioden(false);
        clocks.set_gpioeen(false);
    });
    RCC.d2ccip1r().write(|_none| {});
    asm::dsb();
}
