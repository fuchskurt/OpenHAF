//! Drivers for the hardware of the board.

pub mod areas;
mod chip;
pub mod clocks;
pub mod flash;
#[cfg(feature = "surface")] pub mod heat;
pub mod lamps;
pub mod link;
pub mod memory;
#[cfg_attr(feature = "surface", path = "board/painter/rich.rs")]
#[cfg_attr(not(feature = "surface"), path = "board/painter/plain.rs")]
pub mod painter;
pub mod panel;
#[cfg_attr(feature = "surface", path = "board/shelf/open.rs")]
#[cfg_attr(not(feature = "surface"), path = "board/shelf/bare.rs")]
pub mod shelf;
#[cfg(feature = "surface")] pub mod tones;
pub mod touch;
#[cfg(feature = "surface")] pub mod transfer;
pub mod unit;

#[cfg(feature = "surface")]
use embassy_stm32::dts;
use embassy_stm32::{bind_interrupts, dma, exti, i2c, ltdc, peripherals};

bind_interrupts!(
    /// Interrupts of the drivers.
    pub struct Irqs {
        DMA1_STREAM0 => dma::InterruptHandler<peripherals::DMA1_CH0>;
        DMA1_STREAM1 => dma::InterruptHandler<peripherals::DMA1_CH1>;
        #[cfg(feature = "surface")]
        DMA1_STREAM2 => dma::InterruptHandler<peripherals::DMA1_CH2>;
        #[cfg(feature = "surface")]
        DMA1_STREAM3 => dma::InterruptHandler<peripherals::DMA1_CH3>;
        #[cfg(feature = "surface")]
        DTS => dts::InterruptHandler;
        EXTI1 => exti::InterruptHandler<peripherals::EXTI1>;
        I2C3_ER => i2c::ErrorInterruptHandler<peripherals::I2C3>;
        I2C3_EV => i2c::EventInterruptHandler<peripherals::I2C3>;
        LTDC => ltdc::InterruptHandler<peripherals::LTDC>;
    }
);
