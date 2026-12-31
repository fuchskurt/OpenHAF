//! Clocks of the chip.

use embassy_stm32::{
    Config,
    rcc::{Pll, PllMul, PllPreDiv, PllRDiv, PllSource, Sysclk},
};

/// Clock of the processor and of the timers in MHz.
pub const MEGAHERTZ: u16 = 64;

/// Get the clocks: 64 MHz from the internal oscillator.
#[must_use = "the clocks are only described"]
pub fn config() -> Config {
    let mut config = Config::default();
    config.rcc.pll = Some(Pll {
        source: PllSource::Hsi,
        prediv: PllPreDiv::Div1,
        mul:    PllMul::Mul8,
        divp:   None,
        divq:   None,
        divr:   Some(PllRDiv::Div2),
    });
    config.rcc.sys = Sysclk::Pll1R;
    config
}
