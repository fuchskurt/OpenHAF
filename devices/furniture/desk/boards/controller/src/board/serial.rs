//! Serial port of the remote control.

use deskshift_protocol::BAUD;
use embassy_stm32::{
    dma::RingBufferTableSlot,
    mode::Async,
    pac,
    usart::{Config, Error, OutputConfig, RingBufferedUartRx, Uart, UartTx},
};
use embedded_io_async::{ErrorType, Read};

/// Bytes that arrive while a frame is handled.
const ROOM: usize = 256;

/// Index of the DMA channel of the receiver.
const CHANNEL: usize = 2;

/// Memory of the receiver.
pub struct Memory {
    /// Bytes.
    bytes: [u8; ROOM],
    /// Table of the DMA.
    slot:  RingBufferTableSlot,
}

impl Memory {
    /// Create an empty memory.
    #[must_use = "the value is only made"]
    pub const fn new() -> Self { Self { bytes: [0; ROOM], slot: RingBufferTableSlot::new() } }
}

impl Default for Memory {
    fn default() -> Self { Self::new() }
}

/// Receiver.
pub struct Receiver(RingBufferedUartRx<'static>);

impl ErrorType for Receiver {
    type Error = Error;
}

#[expect(clippy::missing_trait_methods, reason = "the default of the trait is right")]
impl Read for Receiver {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Error> {
        let result = self.0.read(buf).await;
        if result.is_err() {
            // The channel is off now, and has to begin with the first place.
            self.0.stop();
            pac::DMA1.ch(CHANNEL).ndtr().write(|left| left.set_ndt(ROOM.saturating_cast()));
            // Otherwise the next read gives the bytes of the last round again,
            // with commands that the desk has already carried out.
            let _past = self.0.clear();
        }
        result
    }
}

/// Transmitter.
pub type Sender = UartTx<'static, Async>;

/// Get the configuration of the port.
#[must_use = "the value is only made"]
pub fn config() -> Config {
    let mut config = Config::default();
    config.baudrate = BAUD;
    // The resistor on the board gives the high level.
    config.tx_config = OutputConfig::OpenDrain;
    config
}

/// Receive into `memory` all the time.
pub fn split(port: Uart<'static, Async>, memory: &'static mut Memory) -> (Receiver, Sender) {
    let (sender, receiver) = port.split();
    let mut ring = receiver.into_ring_buffered(&mut memory.bytes, &mut memory.slot);
    // The answer to the first message may come before the first read.
    ring.start();
    (Receiver(ring), sender)
}
