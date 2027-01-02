//! Link to the power board at SPI2, as the master without a chip select.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::board::{Irqs, memory::Blocks};
use ecam_display::exchange::Block;
use embassy_stm32::{
    Peri,
    gpio::{Pull, Speed},
    mode::Async,
    peripherals::{DMA1_CH0, DMA1_CH1, PB13, PB14, PB15, SPI2},
    spi::{Config, MODE_3, Spi, mode::Master},
    time::Hertz,
};
use embassy_time::{Duration, with_timeout};

/// Clock.
const CLOCK: Hertz = Hertz::mhz(2);

/// Longest time of an exchange, which takes 0.8 ms.
const LIMIT: Duration = Duration::from_millis(3);

/// Parts of the chip for the link.
pub struct Parts {
    /// Channels for the blocks that go out and that come in.
    pub channels: (Peri<'static, DMA1_CH0>, Peri<'static, DMA1_CH1>),
    /// Clock, answers and requests.
    pub pins:     (Peri<'static, PB13>, Peri<'static, PB14>, Peri<'static, PB15>),
    /// Peripheral.
    pub spi:      Peri<'static, SPI2>,
}

/// Link.
pub struct Link {
    /// Memory for the DMA.
    blocks: &'static mut Blocks,
    /// Driver.
    spi:    Spi<'static, Async, Master>,
}

impl Link {
    /// Send a block and receive one at the same time, `None` if the SPI hangs.
    pub async fn exchange(&mut self, block: &Block) -> Option<&Block> {
        self.blocks.sent = *block;
        let transfer = self.spi.transfer(&mut self.blocks.received, &self.blocks.sent);
        with_timeout(LIMIT, transfer).await.ok()?.ok()?;
        Some(&self.blocks.received)
    }

    /// Set the link up.
    pub fn new(parts: Parts, blocks: &'static mut Blocks) -> Self {
        let Parts { channels: (out, into), pins: (clock, answers, requests), spi } = parts;
        let mut config = Config::default();
        config.frequency = CLOCK;
        config.gpio_speed = Speed::High;
        // A power board without supply reads as `FF`.
        config.input_pull = Pull::Up;
        config.mode = MODE_3;
        Self { blocks, spi: Spi::new(spi, clock, requests, answers, out, into, Irqs, config) }
    }
}
