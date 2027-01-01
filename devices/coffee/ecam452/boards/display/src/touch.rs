//! Touch panel: a maXTouch at an I2C bus that the program drives itself. It is
//! only read.

use core::time::Duration;
use ecam452_display_chip::{
    clock::Timer,
    pins::{Level, Pin, Pull},
};
use embassy_stm32::pac::{GPIOA, GPIOC, GPIOE};

/// Clock of the bus.
const SCL: Pin = Pin::new(GPIOA, 8);

/// Data of the bus.
const SDA: Pin = Pin::new(GPIOC, 9);

/// Low while a message waits.
const MESSAGE: Pin = Pin::new(GPIOE, 1);

/// Address of the controller.
const CONTROLLER: u8 = 0x4A;

/// Half of a clock.
const HALF: Duration = Duration::from_micros(5);

/// Longest time that the controller holds the clock.
const STRETCH: Duration = Duration::from_micros(500);

/// Time after the lines are released.
const SETTLE: Duration = Duration::from_millis(5);

/// Times that a read is tried.
const ATTEMPTS: usize = 3;

/// Bytes of the head of the controller, which ends with the count of objects.
const HEAD: usize = 7;

/// Bytes of an entry for an object.
const ENTRY: usize = 6;

/// Most objects that a controller has.
const OBJECTS: u8 = 80;

/// Object with the messages.
const MESSAGES: u8 = 5;

/// Object with the keys.
const KEYS: u8 = 15;

/// Bytes of a message that tell about a key.
const LENGTH: usize = 3;

/// Bit of a state while a key is touched.
const IS_TOUCHED: u8 = 0x80;

/// The controller does not answer.
struct Silent;

/// Message about the keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// No known key is touched.
    Released,
    /// This one is.
    Touched(Key),
}

/// Key beside the display.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Cold drinks.
    Cold,
    /// Favourites.
    Favourites,
    /// Hot drinks.
    Hot,
    /// Drinks to go.
    ToGo,
}

impl Key {
    /// Get the first one of the keys in the bits of a message.
    const fn read(keys: u8) -> Option<Self> {
        match keys {
            _ if keys & 0x04 != 0 => Some(Self::ToGo),
            _ if keys & 0x01 != 0 => Some(Self::Cold),
            _ if keys & 0x02 != 0 => Some(Self::Hot),
            _ if keys & 0x80 != 0 => Some(Self::Favourites),
            _ => None,
        }
    }
}

/// Touch panel.
pub struct Touch {
    /// Report of the keys.
    keys:     u8,
    /// Address of the messages.
    messages: u16,
    /// Timer for the bus.
    timer:    Timer,
}

impl Touch {
    /// Look for the controller, `None` without one.
    pub fn new(timer: Timer) -> Option<Self> {
        for pin in [SCL, SDA] {
            pin.drive_open();
        }
        MESSAGE.listen(Pull::Up);
        let bus = Bus(timer);
        bus.0.pause(SETTLE);
        let mut head = [0; HEAD];
        bus.fetch(0, &mut head).ok()?;
        let [.., count] = head;
        if count > OBJECTS {
            return None;
        }
        let (mut messages, mut keys) = (None, None);
        let mut report = 1_u8;
        for number in 0..u16::from(count) {
            let mut entry = [0; ENTRY];
            let place = number.saturating_mul(ENTRY.saturating_cast()).saturating_add(HEAD.saturating_cast());
            bus.fetch(place, &mut entry).ok()?;
            let [kind, low, high, _size, instances, reports] = entry;
            match kind {
                MESSAGES => messages = Some(u16::from_le_bytes([low, high])),
                KEYS => keys = Some(report),
                _ => {},
            }
            report = report.wrapping_add(reports.wrapping_mul(instances.wrapping_add(1)));
        }
        Some(Self { keys: keys?, messages: messages?, timer })
    }

    /// Read a message about the keys, `None` without one.
    pub fn read(&mut self) -> Option<Event> {
        if MESSAGE.level() == Level::High {
            return None;
        }
        let mut message = [0; LENGTH];
        Bus(self.timer).fetch(self.messages, &mut message).ok()?;
        let [report, state, keys] = message;
        let key = if state & IS_TOUCHED == 0 { None } else { Key::read(keys) };
        (report == self.keys).then(|| key.map_or(Event::Released, Event::Touched))
    }
}

/// Bus.
struct Bus(Timer);

impl Bus {
    /// Move a bit in both directions.
    fn bit(&self, level: Level) -> Level {
        SDA.set(level);
        self.half();
        SCL.set(Level::High);
        // A clock that stays low spoils the byte, and the read is tried again.
        let _is_high = self.0.wait(STRETCH, || SCL.level() == Level::High);
        self.half();
        let answer = SDA.level();
        SCL.set(Level::Low);
        self.half();
        answer
    }

    /// Read `bytes` from an address of the controller.
    fn fetch(&self, address: u16, bytes: &mut [u8]) -> Result<(), Silent> {
        for _ in 0..ATTEMPTS {
            let is_done = self.try_fetch(address, bytes);
            self.stop();
            if is_done.is_ok() {
                return Ok(());
            }
            self.0.pause(Duration::from_millis(2));
        }
        Err(Silent)
    }

    /// Wait for half of a clock.
    fn half(&self) { self.0.pause(HALF); }

    /// Receive a byte, and tell whether it is the last one.
    fn receive(&self, answer: Level) -> u8 {
        let byte =
            (0..8_u8).fold(0_u8, |rest, _| rest.wrapping_shl(1) | u8::from(self.bit(Level::High) == Level::High));
        let _own = self.bit(answer);
        byte
    }

    /// Send a byte.
    fn send(&self, byte: u8) -> Result<(), Silent> {
        for shift in (0..8_u32).rev() {
            let _own = self.bit(if byte.wrapping_shr(shift) & 1 == 0 { Level::Low } else { Level::High });
        }
        if self.bit(Level::High) == Level::Low { Ok(()) } else { Err(Silent) }
    }

    /// Begin a transfer.
    fn start(&self) {
        for (pin, level) in [(SDA, Level::High), (SCL, Level::High), (SDA, Level::Low), (SCL, Level::Low)] {
            pin.set(level);
            self.half();
        }
    }

    /// End a transfer.
    fn stop(&self) {
        for (pin, level) in [(SDA, Level::Low), (SCL, Level::High), (SDA, Level::High)] {
            pin.set(level);
            self.half();
        }
    }

    /// Read once.
    fn try_fetch(&self, address: u16, bytes: &mut [u8]) -> Result<(), Silent> {
        self.start();
        self.send(CONTROLLER.wrapping_shl(1))?;
        for part in address.to_le_bytes() {
            self.send(part)?;
        }
        self.stop();
        self.0.pause(Duration::from_micros(50));
        self.start();
        self.send(CONTROLLER.wrapping_shl(1) | 1)?;
        let Some((last, others)) = bytes.split_last_mut() else { return Ok(()) };
        for byte in others {
            *byte = self.receive(Level::Low);
        }
        *last = self.receive(Level::High);
        Ok(())
    }
}
