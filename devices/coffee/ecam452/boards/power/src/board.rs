//! Drivers for the hardware of the board.

pub mod checksum;
pub mod chip;
pub mod control_board;
pub mod converter;
pub mod eeprom;
mod gate;
pub mod keep;
pub mod loads;
mod motors;
pub mod serial;
pub mod switches;

use embassy_stm32::{bind_interrupts, dma, exti, i2c, peripherals, usart};

bind_interrupts!(
    /// Interrupts of the drivers.
    pub struct Irqs {
        DMA1_CHANNEL1 => dma::InterruptHandler<peripherals::DMA1_CH1>;
        DMA1_CH4_7_DMAMUX1_OVR => dma::InterruptHandler<peripherals::DMA1_CH4>, dma::InterruptHandler<peripherals::DMA1_CH5>;
        EXTI0_1 => exti::InterruptHandler<peripherals::EXTI0>;
        EXTI2_3 => exti::InterruptHandler<peripherals::EXTI2>, exti::InterruptHandler<peripherals::EXTI3>;
        I2C1 => i2c::ErrorInterruptHandler<peripherals::I2C1>, i2c::EventInterruptHandler<peripherals::I2C1>;
        USART3_4 => usart::InterruptHandler<peripherals::USART3>;
    }
);
