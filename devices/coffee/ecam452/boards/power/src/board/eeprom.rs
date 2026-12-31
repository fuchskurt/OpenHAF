//! EEPROM with the settings.

use crate::board::Irqs;
use ecam_settings::page::{PAGE_LENGTH, Page};
use embassy_stm32::{
    Peri,
    gpio::{Level, OutputOpenDrain, Speed},
    i2c::{Config, Error, I2c, Master},
    mode::Async,
    peripherals::{I2C1, PB6, PB7},
};
use embassy_time::{Duration, Timer};

/// I2C address.
const ADDRESS: u8 = 0x50;

/// Clock pulses that complete an interrupted byte and its acknowledgement.
const CLOCKS: u8 = 9;

/// Half a clock period while the bus is freed.
const HALF_CLOCK: Duration = Duration::from_micros(5);

/// Time limit of a transfer, which the original gives each page.
const LIMIT: Duration = Duration::from_millis(50);

/// Interval between two questions whether a write is over.
const POLL: Duration = Duration::from_millis(1);

/// Number of questions, together at least the 50 ms that the original gives
/// each page. The maker of the 24C32 is unknown. Most need at most 10 ms for a
/// write.
const POLLS: u8 = 50;

/// Number of bytes of an address.
const PLACE_LENGTH: usize = 2;

/// Number of bytes of the longest message.
const MESSAGE_LENGTH: usize = PLACE_LENGTH.saturating_add(PAGE_LENGTH);

/// EEPROM.
pub struct Eeprom {
    /// Controller.
    pub controller: Peri<'static, I2C1>,
    /// SCL.
    pub scl:        Peri<'static, PB6>,
    /// SDA.
    pub sda:        Peri<'static, PB7>,
}

impl Eeprom {
    /// Free the bus from a read that a reset interrupted.
    pub async fn free(&mut self) {
        let mut scl = OutputOpenDrain::new(self.scl.reborrow(), Level::High, Speed::Low);
        let mut sda = OutputOpenDrain::new(self.sda.reborrow(), Level::High, Speed::Low);
        for _ in 0..CLOCKS {
            scl.set_low();
            Timer::after(HALF_CLOCK).await;
            scl.set_high();
            Timer::after(HALF_CLOCK).await;
        }
        // STOP: SDA rises while SCL is high.
        scl.set_low();
        sda.set_low();
        Timer::after(HALF_CLOCK).await;
        scl.set_high();
        Timer::after(HALF_CLOCK).await;
        sda.set_high();
        Timer::after(HALF_CLOCK).await;
    }

    /// Get the controller, ready for a transfer.
    fn open(&mut self) -> I2c<'_, Async, Master> {
        let mut config = Config::default();
        config.timeout = LIMIT;
        config.scl_pullup = true;
        config.sda_pullup = true;
        I2c::new_no_dma(self.controller.reborrow(), self.scl.reborrow(), self.sda.reborrow(), Irqs, config)
    }

    /// Read `bytes` from `place` on.
    pub async fn read(&mut self, place: u16, bytes: &mut [u8]) -> Result<(), Error> {
        self.open().write_read(ADDRESS, &place.to_be_bytes(), bytes).await
    }

    /// Write `page`, and wait until the EEPROM has stored it. The caller has to
    /// read it back.
    pub async fn write(&mut self, page: &Page) -> Result<(), Error> {
        let place = page.address().to_be_bytes();
        let mut message = [0; MESSAGE_LENGTH];
        for (into, byte) in message.iter_mut().zip(place.iter().chain(page.bytes())) {
            *into = *byte;
        }
        let length = place.len().saturating_add(page.bytes().len());
        let mut bus = self.open();
        bus.write(ADDRESS, message.get(..length).unwrap_or_default()).await?;
        // It does not answer while it stores the bytes. An address alone writes
        // nothing.
        for _ in 0..POLLS {
            Timer::after(POLL).await;
            if bus.write(ADDRESS, &place).await.is_ok() {
                return Ok(());
            }
        }
        Err(Error::Timeout)
    }
}
