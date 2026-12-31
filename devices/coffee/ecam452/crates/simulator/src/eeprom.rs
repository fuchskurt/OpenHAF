//! EEPROM pages, verification and delays across resets.

use ecam_model::{checksum::Software, settings::Storage, time::Millis};
use ecam_settings::{
    image::{decode, simulated},
    parameters::Parameters,
    writer::{Access, Step, Writer},
};

/// Time for a page or a read in ms.
const TRANSFER: u32 = 10;

/// EEPROM that keeps its bytes over a reset.
#[derive(Clone, Debug)]
pub struct Eeprom {
    /// Bytes retained when power fails.
    bytes:  [u8; 4096],
    /// Earliest next transfer.
    due:    Millis,
    /// Last outcome reported to the program.
    status: Storage,
    /// Volatile plans.
    writer: Writer,
}

impl Eeprom {
    /// Create an EEPROM that has `parameters`.
    pub fn new(parameters: &Parameters) -> Self {
        let bytes = simulated(parameters);
        let (_, map) = decode(&bytes);
        Self { bytes, due: Millis::START, status: Storage::Stored, writer: Writer::new(Millis::START, map) }
    }

    /// Read the retained bytes with the firmware decoder.
    pub fn read(&self) -> Parameters { decode(&self.bytes).0 }

    /// Drop volatile plans on loss of supply.
    pub fn reset(&mut self) {
        let (_, map) = decode(&self.bytes);
        self.writer = Writer::new(Millis::START, map);
        self.due = Millis::START;
        self.status = Storage::Stored;
    }

    /// Get the last outcome.
    pub const fn status(&self) -> Storage { self.status }

    /// Make at most one transfer and report a change of state.
    pub fn step(&mut self, now: Millis, access: Access, parameters: &mut Parameters, failed: bool) -> bool {
        let before = self.status;
        if now < self.due && !parameters.has_changes() {
            return false;
        }
        if now >= self.due {
            self.due = now.after(TRANSFER);
            match self.writer.step(now, access, parameters, &mut Software) {
                Step::Read(section) => {
                    let start = usize::from(section.address);
                    let end = start.saturating_add(section.length.into());
                    self.writer.receive(self.bytes.get(start..end));
                },
                Step::Write(page) => {
                    if !failed {
                        for (into, byte) in self.bytes.iter_mut().skip(page.address().into()).zip(page.bytes()) {
                            *into = *byte;
                        }
                    }
                    self.writer.finish(!failed);
                },
                Step::Wait(_) => {},
            }
        }
        self.status = self.writer.status(parameters);
        self.status != before
    }
}
