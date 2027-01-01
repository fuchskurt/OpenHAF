//! Drivers for the hardware of the board.

pub mod checksum;
mod chip;
pub mod lamps;
pub mod link;
pub mod memory;
pub mod painter;
pub mod panel;
pub mod touch;

use embassy_stm32::{bind_interrupts, dma, exti, i2c, ltdc, peripherals};

bind_interrupts!(
    /// Interrupts of the drivers.
    pub struct Irqs {
        DMA1_STREAM0 => dma::InterruptHandler<peripherals::DMA1_CH0>;
        DMA1_STREAM1 => dma::InterruptHandler<peripherals::DMA1_CH1>;
        EXTI1 => exti::InterruptHandler<peripherals::EXTI1>;
        I2C3_ER => i2c::ErrorInterruptHandler<peripherals::I2C3>;
        I2C3_EV => i2c::EventInterruptHandler<peripherals::I2C3>;
        LTDC => ltdc::InterruptHandler<peripherals::LTDC>;
    }
);
