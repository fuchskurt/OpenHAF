//! Keeps the parameters in the EEPROM, the only task that uses it.

use crate::{
    board::{checksum::Checker, eeprom::Eeprom, loads::HAS_MECHANICS},
    tasks::{now, office::Office, until},
    wires::{Event, Reader, Records, Sign, Snapshot},
};
use core::cell::RefCell;
use ecam_settings::{
    image::{Reader as Image, SECTION_LENGTH},
    page::{Map, PAGE_LENGTH},
    writer::{Access, Step, Writer},
};
use embassy_futures::select::{Either3, select, select3};
use embassy_stm32::i2c::Error;
use embassy_time::{Duration, Timer};

/// Time in which most EEPROMs store a page, and pause between two attempts.
const BUSY: Duration = Duration::from_millis(10);

/// Attempts to read a section at the start, together about 50 ms for a slow
/// EEPROM.
const ATTEMPTS: u8 = 5;

/// Channels of the task.
pub struct Ports {
    /// Change of a parameter by a telegram.
    pub changed:  &'static Event,
    /// Changes by the program and the mechanics.
    pub records:  &'static Records,
    /// End of a step in which nothing may be written.
    pub settled:  &'static Event,
    /// State of the machine.
    pub snapshot: Reader<Snapshot>,
}

/// Read `bytes` from `place` on, and get whether it worked. An EEPROM that does
/// not acknowledge gets more attempts, a bus that hangs does not. Each attempt
/// counts with `sign`.
async fn fetch(eeprom: &mut Eeprom, place: u16, bytes: &mut [u8], sign: &Sign) -> bool {
    for _ in 0..ATTEMPTS {
        sign.count();
        let result = eeprom.read(place, bytes).await;
        if result.is_ok() {
            return true;
        }
        eeprom.free().await;
        if result == Err(Error::Timeout) {
            return false;
        }
        Timer::after(BUSY).await;
    }
    false
}

/// Read the EEPROM into `image`, and count each section with `sign`.
pub async fn read(image: &mut Image, eeprom: &mut Eeprom, checker: &mut Checker, sign: &Sign) {
    let mut buffer = [0; SECTION_LENGTH];
    // A reset may have interrupted a write, during which it does not answer.
    Timer::after(BUSY).await;
    eeprom.free().await;
    while let Some(section) = image.section() {
        let bytes = buffer.get_mut(..section.length.into()).unwrap_or_default();
        let is_read = fetch(eeprom, section.address, bytes, sign).await;
        image.receive(if is_read { bytes } else { &[] }, checker);
    }
}

/// Free the bus after an error. The STOP can start the write of an incomplete
/// page, during which the EEPROM does not answer.
async fn recover(eeprom: &mut Eeprom) {
    eeprom.free().await;
    Timer::after(BUSY).await;
}

/// Write the changes. A build without loads leaves the EEPROM as it is.
#[embassy_executor::task]
pub async fn run(mut eeprom: Eeprom, map: &'static Map, office: &'static RefCell<Office>, ports: Ports) -> ! {
    while !HAS_MECHANICS {
        let record = ports.records.receive().await;
        office.borrow_mut().record(record);
    }
    let mut writer = Writer::new(now(), map.clone());
    let mut buffer = [0; PAGE_LENGTH];
    loop {
        while let Ok(record) = ports.records.try_receive() {
            office.borrow_mut().record(record);
        }
        let Snapshot { demand: _, observation: _, report, view } = ports.snapshot.get();
        let step = office.borrow_mut().store(&mut writer, Access::new(&report, &view));
        match step {
            Step::Read(section) => {
                let bytes = buffer.get_mut(..section.length.into()).unwrap_or_default();
                let is_read = eeprom.read(section.address, bytes).await.is_ok();
                writer.receive(is_read.then_some(bytes));
                if !is_read {
                    recover(&mut eeprom).await;
                }
            },
            Step::Wait(due) => {
                let wake = select(ports.changed.wait(), ports.settled.wait());
                if let Either3::First(record) = select3(ports.records.receive(), wake, until(due)).await {
                    office.borrow_mut().record(record);
                }
            },
            Step::Write(page) => {
                let is_written = eeprom.write(&page).await.is_ok();
                writer.finish(is_written);
                if !is_written {
                    recover(&mut eeprom).await;
                }
            },
        }
    }
}
