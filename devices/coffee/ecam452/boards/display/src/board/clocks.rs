//! Clocks, see `docs/display-firmware.md`.

#[cfg(feature = "surface")]
use embassy_stm32::rcc::Sysclk;
use embassy_stm32::{
    Config,
    rcc::{APBPrescaler, LsConfig, Pll, PllDiv, PllMul, PllPreDiv, PllSource, SupplyConfig, VoltageScale, mux::Saisel},
};

/// Get the clocks with 272 MHz from PLL1. The HSI can be 1.5 %
/// too fast, and the chip takes at most 280 MHz.
#[cfg(feature = "surface")]
pub fn fast() -> Config {
    let mut config = steady();
    config.rcc.pll1 = Some(Pll { divp: Some(PllDiv::Div2), ..pll(PllPreDiv::Div8, PllMul::Mul68) });
    config.rcc.sys = Sysclk::Pll1P;
    config.rcc.voltage_scale = VoltageScale::Scale0;
    config
}

/// Get a PLL from the HSI without an output.
const fn pll(prediv: PllPreDiv, mul: PllMul) -> Pll {
    Pll { source: PllSource::Hsi, prediv, mul, divp: None, divq: None, divr: None, fracn: None }
}

/// Get the clocks with 64 MHz from the HSI, half of it for the peripherals, and
/// 11 MHz for the points of the display.
pub fn steady() -> Config {
    let mut config = Config::default();
    let rcc = &mut config.rcc;
    rcc.apb1_pre = APBPrescaler::Div2;
    rcc.apb2_pre = APBPrescaler::Div2;
    rcc.apb3_pre = APBPrescaler::Div2;
    // The sensor for the temperature of the chip takes up to 127 MHz.
    rcc.apb4_pre = APBPrescaler::Div4;
    rcc.hsi48 = None;
    rcc.ls = LsConfig::off();
    // SPI2 has the HSI.
    rcc.mux.spi123sel = Saisel::Per;
    rcc.pll3 = Some(Pll { divr: Some(PllDiv::Div16), ..pll(PllPreDiv::Div32, PllMul::Mul88) });
    // The register takes only one write until the supply is lost.
    rcc.supply_config = SupplyConfig::LDO;
    rcc.voltage_scale = VoltageScale::Scale1;
    config
}
