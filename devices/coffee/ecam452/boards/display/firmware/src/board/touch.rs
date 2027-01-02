//! Touch panel: a maXTouch at I2C3. It is only read.

use crate::board::Irqs;
use ecam_screen::input::touch::{ENTRY, Event, HEAD, MESSAGE, OBJECTS, Objects};
use embassy_stm32::{
    Peri,
    exti::ExtiInput,
    gpio::{Level, OutputOpenDrain, Speed},
    i2c::{Config, I2c, Master},
    mode::Async,
    peripherals::{I2C3, PA8, PC9},
};
use embassy_time::{Duration, Timer, with_timeout};

/// Address of the controller.
const CONTROLLER: u8 = 0x4A;

/// Clock pulses that complete an interrupted byte and its acknowledgement.
const CLOCKS: u8 = 9;

/// Half a clock period while the bus is freed.
const HALF_CLOCK: Duration = Duration::from_micros(5);

/// Time limit of a transfer.
const LIMIT: Duration = Duration::from_millis(20);

/// Transfers in a row that fail until the controller counts as silent. A
/// sleeping one does not answer to the first.
const TRIES: u8 = 5;

/// Pause after a message that tells nothing, and after a failed transfer.
const PAUSE: Duration = Duration::from_millis(5);

/// What the panel has told.
pub enum Heard {
    /// Nothing in this time.
    Nothing,
    /// A touch.
    Touch(Event),
}

/// Parts of the chip for the touch panel.
pub struct Parts {
    /// Controller of the bus.
    pub bus:     Peri<'static, I2C3>,
    /// Low while a message waits.
    pub message: ExtiInput<'static, Async>,
    /// SCL.
    pub scl:     Peri<'static, PA8>,
    /// SDA.
    pub sda:     Peri<'static, PC9>,
}

/// Touch panel whose objects are known.
pub struct Panel<'parts> {
    /// Bus.
    bus:      I2c<'parts, Async, Master>,
    /// Low while a message waits.
    message:  &'parts mut ExtiInput<'static, Async>,
    /// Address of the messages.
    messages: u16,
    /// Objects.
    objects:  Objects,
}

impl<'parts> Panel<'parts> {
    /// Whether the controller answers.
    pub async fn answers(&mut self) -> bool {
        for _ in 0..TRIES {
            if fetch(&mut self.bus, 0, &mut [0; HEAD]).await.is_some() {
                return true;
            }
            Timer::after(PAUSE).await;
        }
        false
    }

    /// Free the bus and look for the controller, which then tells its objects.
    pub async fn find(parts: &'parts mut Parts) -> Option<Self> {
        free(parts).await;
        let mut config = Config::default();
        config.scl_pullup = true;
        config.sda_pullup = true;
        config.timeout = LIMIT;
        let Parts { ref mut bus, ref mut message, ref mut scl, ref mut sda } = *parts;
        let mut master = I2c::new_no_dma(bus.reborrow(), scl.reborrow(), sda.reborrow(), Irqs, config);
        let (objects, messages) = find(&mut master).await?;
        Some(Self { bus: master, message, messages, objects })
    }

    /// Wait for a touch, at most this long. `None` after several failed
    /// transfers. A transfer is never broken off.
    pub async fn next(&mut self, longest: Duration) -> Option<Heard> {
        let mut tries = TRIES;
        while tries > 0 {
            if with_timeout(longest, self.message.wait_for_low()).await.is_err() {
                return Some(Heard::Nothing);
            }
            let mut message = [0; MESSAGE];
            if fetch(&mut self.bus, self.messages, &mut message).await.is_none() {
                tries = tries.saturating_sub(1);
            } else if let Some(event) = self.objects.read(message) {
                return Some(Heard::Touch(event));
            } else {
                tries = TRIES;
            }
            Timer::after(PAUSE).await;
        }
        None
    }
}

/// Read `bytes` from an address of the controller, which wants a stop between
/// both directions. A failed transfer leaves nothing in the peripheral.
async fn fetch(bus: &mut I2c<'_, Async, Master>, address: u16, bytes: &mut [u8]) -> Option<()> {
    if bus.write(CONTROLLER, &address.to_le_bytes()).await.is_ok() && bus.read(CONTROLLER, bytes).await.is_ok() {
        return Some(());
    }
    bus.soft_reset();
    None
}

/// Read the table of the controller, `None` without one.
async fn find(bus: &mut I2c<'_, Async, Master>) -> Option<(Objects, u16)> {
    let mut head = [0; HEAD];
    fetch(bus, 0, &mut head).await?;
    let [.., count] = head;
    if count > OBJECTS {
        return None;
    }
    let mut objects = Objects::new();
    for number in 0..u16::from(count) {
        let mut entry = [0; ENTRY];
        let place = number.saturating_mul(ENTRY.saturating_cast()).saturating_add(HEAD.saturating_cast());
        fetch(bus, place, &mut entry).await?;
        objects.add(entry);
    }
    objects.messages().map(|messages| (objects, messages))
}

/// Free the bus from a read that a reset interrupted.
async fn free(parts: &mut Parts) {
    let mut scl = OutputOpenDrain::new(parts.scl.reborrow(), Level::High, Speed::Low);
    let mut sda = OutputOpenDrain::new(parts.sda.reborrow(), Level::High, Speed::Low);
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
