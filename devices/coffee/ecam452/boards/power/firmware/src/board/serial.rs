//! Serial port of the radio module, 2000000 baud.

use ecam_protocol::packet::BAUD;
use embassy_stm32::{
    dma::RingBufferTableSlot,
    gpio::Pull,
    mode::Async,
    usart::{Config, RingBufferedUartRx, Uart, UartTx},
};

/// Bytes that arrive while a message is handled.
const ROOM: usize = 1_024;

/// Memory of the receiver.
pub struct Memory {
    /// Buffer.
    bytes: [u8; ROOM],
    /// Table of the DMA.
    slot:  RingBufferTableSlot,
}

impl Memory {
    /// Create an empty buffer.
    pub const fn new() -> Self { Self { bytes: [0; ROOM], slot: RingBufferTableSlot::new() } }
}

/// Both directions of a port.
pub struct Serial<'port> {
    /// Receiver.
    pub receiver:    RingBufferedUartRx<'port>,
    /// Transmitter.
    pub transmitter: UartTx<'port, Async>,
}

impl<'port> Serial<'port> {
    /// Receive into `memory` all the time.
    pub fn new(port: Uart<'port, Async>, memory: &'port mut Memory) -> Self {
        let (transmitter, receiver) = port.split();
        Self { receiver: receiver.into_ring_buffered(&mut memory.bytes, &mut memory.slot), transmitter }
    }
}

/// Get the configuration of the port.
pub fn config() -> Config {
    let mut config = Config::default();
    config.baudrate = BAUD;
    config.rx_pull = Pull::Up;
    config
}
