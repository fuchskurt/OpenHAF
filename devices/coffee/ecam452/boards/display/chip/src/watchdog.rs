//! Watchdog, which resets the chip.

use embassy_stm32::pac::{
    IWDG1,
    iwdg::vals::{Key, Pr},
};

/// Reload: 4096 counts of 1 ms.
const RELOAD: u16 = 0xFFF;

/// Independent watchdog. Nothing stops it once it runs.
#[derive(Debug)]
pub struct Watchdog(());

impl Watchdog {
    /// Begin its time anew.
    #[inline]
    pub fn feed(&mut self) { IWDG1.kr().write(|register| register.set_key(Key::Reset)); }

    /// Get the watchdog, which may run already.
    pub(crate) const fn new() -> Self { Self(()) }

    /// Start it with 4 s.
    #[inline]
    pub fn start(&mut self) {
        for key in [Key::Start, Key::Enable] {
            IWDG1.kr().write(|register| register.set_key(key));
        }
        IWDG1.pr().write(|divider| divider.set_pr(Pr::DivideBy32));
        IWDG1.rlr().write(|count| count.set_rl(RELOAD));
        self.feed();
    }
}
