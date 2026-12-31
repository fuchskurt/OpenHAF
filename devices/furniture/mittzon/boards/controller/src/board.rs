//! Drivers for the hardware of the board.

pub mod checker;
pub mod chip;
pub mod clock;
pub mod clocks;
pub mod converter;
pub mod lift;
pub mod motors;
pub mod serial;
pub mod surge;
pub mod watchdog;

use embassy_stm32::{adc, bind_interrupts, dma, flash, peripherals, usart};

bind_interrupts!(
    /// Interrupts of the drivers.
    pub struct Irqs {
        ADC1 => adc::InterruptHandler<peripherals::ADC1>;
        DMA1_CHANNEL1 => dma::InterruptHandler<peripherals::DMA1_CH1>;
        DMA1_CHANNEL2_3 => dma::InterruptHandler<peripherals::DMA1_CH2>, dma::InterruptHandler<peripherals::DMA1_CH3>;
        FLASH => flash::InterruptHandler;
        USART1 => usart::InterruptHandler<peripherals::USART1>;
    }
);
