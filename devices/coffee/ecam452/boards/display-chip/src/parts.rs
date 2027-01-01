//! Parts of the chip, each with one owner.

use crate::{checksum::Checker, clock::Clock, flash::Storage, link::Link, pins, watchdog::Watchdog};
use cortex_m::{Peripherals, asm};
use ecam_display::loader::Cause;
use embassy_stm32::pac::RCC;

/// Parts that both programs use.
pub struct Parts {
    /// CRC unit.
    pub checker:  Checker,
    /// Clock.
    pub clock:    Clock,
    /// Core.
    pub core:     Peripherals,
    /// External flash.
    pub flash:    Storage,
    /// Link to the power board.
    pub link:     Link,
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
        let clock = Clock::new();
        Self {
            checker: Checker::new(),
            clock,
            core,
            flash: Storage::new(clock),
            link: Link::new(clock),
            watchdog: Watchdog::new(),
        }
    }
}

/// Get why the chip starts. The flags stay for the firmware, which clears them.
#[inline]
#[must_use = "the cause is only read"]
pub fn cause() -> Cause {
    let flags = RCC.rsr().read();
    if flags.porrstf() || flags.borrstf() { Cause::Supply } else { Cause::Reset }
}

/// Reset these parts, the clock and the pins. Only the watchdog is not as
/// after a reset of the chip then.
#[inline]
pub fn release((_checker, _flash, _link): (Checker, Storage, Link)) {
    RCC.apb1lrstr().modify(|resets| {
        resets.set_spi2rst(true);
        resets.set_tim5rst(true);
    });
    RCC.ahb1rstr().modify(|resets| resets.set_crcrst(true));
    RCC.ahb3rstr().modify(|resets| {
        resets.set_octospi1rst(true);
        resets.set_octospimrst(true);
    });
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
    RCC.ahb3rstr().write(|_none| {});
    RCC.ahb4rstr().write(|_none| {});
    RCC.apb1lenr().modify(|clocks| {
        clocks.set_spi2en(false);
        clocks.set_tim5en(false);
    });
    RCC.ahb1enr().modify(|clocks| clocks.set_crcen(false));
    RCC.ahb3enr().modify(|clocks| {
        clocks.set_octospi1en(false);
        clocks.set_octospimen(false);
    });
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

/// Clear the causes of the last start, so that the next one tells its own.
#[inline]
pub fn forget_cause() { RCC.rsr().modify(|flags| flags.set_rmvf(true)); }
