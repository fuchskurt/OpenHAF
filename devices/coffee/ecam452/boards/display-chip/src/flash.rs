//! External flash at OCTOSPI1, with one line in each direction.

use crate::{
    clock::Clock,
    pins::{Level, Pin, Pull, at_d},
};
use ecam_display::{
    flash::{Area, ERASED, Fault, Flash, is_chip},
    time::Span,
};
use embassy_stm32::pac::{
    GPIOB,
    GPIOE,
    OCTOSPI1,
    OCTOSPIM,
    RCC,
    octospi::vals::{FunctionalMode, PhaseMode, SizeInBits},
    octospim::vals::Iosrc,
};

/// Chip select, and its function.
const SELECT: (Pin, u8) = (Pin::new(GPIOB, 6), 10);

/// Clock.
const CLOCK: Pin = Pin::new(GPIOB, 2);

/// Data to the flash, and from it.
const DATA: [Pin; 2] = [at_d(11), at_d(12)];

/// Write protection and hold, both active low.
const HELD: [Pin; 2] = [Pin::new(GPIOE, 2), at_d(13)];

/// Function of all lines but the chip select.
const FUNCTION: u8 = 9;

/// Divider of the 64 MHz, less 1.
const DIVIDER: u8 = 3;

/// Size of the flash as a power of 2, less 1.
const SIZE: u8 = 23;

/// Clocks between two commands, less 1.
const GAP: u8 = 3;

/// Bytes that the FIFO has or takes at a time.
const WORD: usize = 4;

/// Longest time of a command, 1 KiB takes 0.5 ms.
const LIMIT: Span = Span::millis(5);

/// Longest time of a change that ran while the chip was reset.
const CHANGE: Span = Span::millis(2_200);

/// Time after a reset of the flash and after its deep sleep.
const WAKE: Span = Span::millis(1);

/// Bit of a change that runs.
const BUSY: u8 = 1;

/// Bit that permits a change.
const ENABLED: u8 = 2;

/// Bits that protect parts of the flash.
const PROTECTED: u8 = 0x7C;

/// End the continuous read, in which the flash takes an address at once.
const LEAVE_READ: Code = Code::Two([0xFF, 0xFF]);

/// End the mode with commands on four lines.
const LEAVE_FOUR: Code = Code::One(0xFF);

/// Wake the flash from its deep sleep.
const WAKE_UP: Code = Code::One(0xAB);

/// Both parts of a reset.
const RESET: [Code; 2] = [Code::One(0x66), Code::One(0x99)];

/// Permit a change of the status without its memory.
const ENABLE_STATUS: Code = Code::One(0x50);

/// Write the status without a protection.
const UNPROTECT: Code = Code::Two([0x01, 0x00]);

/// Permit a change.
const ENABLE: Code = Code::One(0x06);

/// Command.
#[derive(Clone, Copy, Debug)]
enum Code {
    /// One byte.
    One(u8),
    /// Two bytes, the first one goes first.
    Two([u8; 2]),
}

/// Lines that take a command.
#[derive(Clone, Copy, Debug)]
enum Lines {
    /// Four.
    Four,
    /// One.
    One,
}

/// Flash with its OCTOSPI.
#[derive(Debug)]
pub struct Storage {
    /// Clock for the timeouts.
    clock: Clock,
}

impl Storage {
    /// Begin a command.
    fn begin(
        &mut self,
        mode: FunctionalMode,
        (code, lines): (Code, Lines),
        address: Option<u32>,
        length: usize,
    ) -> Result<(), Fault> {
        self.wait(|| !OCTOSPI1.sr().read().busy())?;
        OCTOSPI1.fcr().write(|flags| {
            flags.set_ctcf(true);
            flags.set_ctef(true);
        });
        OCTOSPI1.cr().modify(|control| control.set_fmode(mode));
        if let Some(last) = length.checked_sub(1) {
            OCTOSPI1.dlr().write(|count| count.set_dl(last.saturating_cast()));
        }
        let (size, bytes) = match code {
            Code::One(byte) => (SizeInBits::_8bit, [0, byte]),
            Code::Two(bytes) => (SizeInBits::_16bit, bytes),
        };
        OCTOSPI1.ccr().write(|config| {
            config.set_imode(match lines {
                Lines::Four => PhaseMode::FourLines,
                Lines::One => PhaseMode::OneLine,
            });
            config.set_isize(size);
            if address.is_some() {
                config.set_admode(PhaseMode::OneLine);
                config.set_adsize(SizeInBits::_24bit);
            }
            if length > 0 {
                config.set_dmode(PhaseMode::OneLine);
            }
        });
        OCTOSPI1.ir().write(|register| register.set_instruction(u16::from_be_bytes(bytes).into()));
        // The last register that the command needs starts it.
        if let Some(place) = address {
            OCTOSPI1.ar().write(|register| register.set_address(place));
        }
        Ok(())
    }

    /// Permit a change, and check that the flash agrees.
    fn enable(&mut self) -> Result<(), Fault> {
        self.order(ENABLE, Lines::One)?;
        if self.status()? & ENABLED == 0 { Err(Fault) } else { Ok(()) }
    }

    /// Get the clock and the pins of the flash. It is used after an `open`.
    pub(crate) fn new(clock: Clock) -> Self {
        RCC.ahb3enr().modify(|clocks| {
            clocks.set_octospi1en(true);
            clocks.set_octospimen(true);
        });
        let _enabled = RCC.ahb3enr().read();
        Self { clock }
    }

    /// Send a command without an address and data.
    fn order(&mut self, code: Code, lines: Lines) -> Result<(), Fault> {
        self.begin(FunctionalMode::IndirectWrite, (code, lines), None, 0)?;
        self.wait(|| OCTOSPI1.sr().read().tcf())
    }

    /// Read `bytes` behind a command.
    fn receive(&mut self, code: u8, address: Option<u32>, bytes: &mut [u8]) -> Result<(), Fault> {
        // The FIFO is read by words, and what the flash sends more is left out.
        let length = bytes.len().checked_next_multiple_of(WORD).ok_or(Fault)?;
        self.begin(FunctionalMode::IndirectRead, (Code::One(code), Lines::One), address, length)?;
        for part in bytes.chunks_mut(WORD) {
            self.wait(|| OCTOSPI1.sr().read().ftf())?;
            let word = OCTOSPI1.dr().read().data().to_le_bytes();
            for (into, from) in part.iter_mut().zip(word) {
                *into = from;
            }
        }
        self.wait(|| OCTOSPI1.sr().read().tcf())
    }

    /// Reset the flash, in whatever mode it is.
    fn restart(&mut self) -> Result<(), Fault> {
        self.order(LEAVE_READ, Lines::One)?;
        self.order(WAKE_UP, Lines::One)?;
        self.clock.pause(WAKE);
        // A reset while a change runs would spoil more than it.
        let mut clock = self.clock;
        let mut answer = Ok(0);
        let _has_ended = clock.wait(CHANGE, || {
            answer = self.status();
            answer.is_err() || answer.is_ok_and(|status| status & BUSY == 0 || status == ERASED)
        });
        answer?;
        for pin in HELD {
            pin.connect(FUNCTION, Pull::Up);
        }
        self.order(WAKE_UP, Lines::Four)?;
        self.clock.pause(WAKE);
        for part in RESET {
            self.order(part, Lines::Four)?;
        }
        self.clock.pause(WAKE);
        self.order(LEAVE_FOUR, Lines::Four)?;
        // With one line the OCTOSPI would hold the write protection low.
        for pin in HELD {
            pin.drive(Level::High);
        }
        self.order(LEAVE_READ, Lines::One)?;
        for part in RESET {
            self.order(part, Lines::One)?;
        }
        self.clock.pause(WAKE);
        Ok(())
    }

    /// Get the first status register.
    fn status(&mut self) -> Result<u8, Fault> {
        let mut status = [0];
        self.receive(0x05, None, &mut status)?;
        let [value] = status;
        Ok(value)
    }

    /// Wait until `is_ready`.
    fn wait<F>(&mut self, is_ready: F) -> Result<(), Fault>
    where
        F: FnMut() -> bool,
    {
        if self.clock.wait(LIMIT, is_ready) { Ok(()) } else { Err(Fault) }
    }
}

impl Flash for Storage {
    #[inline]
    fn erase(&mut self, area: Area, address: u32) -> Result<(), Fault> {
        self.enable()?;
        let code = match area {
            Area::Block => 0xD8,
            Area::Sector => 0x20,
        };
        self.begin(FunctionalMode::IndirectWrite, (Code::One(code), Lines::One), Some(address), 0)?;
        self.wait(|| OCTOSPI1.sr().read().tcf())
    }

    #[inline]
    fn is_busy(&mut self) -> Result<bool, Fault> { Ok(self.status()? & BUSY != 0) }

    #[inline]
    fn open(&mut self) -> Result<(), Fault> {
        RCC.ahb3rstr().modify(|resets| {
            resets.set_octospi1rst(true);
            resets.set_octospimrst(true);
        });
        RCC.ahb3rstr().modify(|resets| {
            resets.set_octospi1rst(false);
            resets.set_octospimrst(false);
        });
        OCTOSPIM.pcr(0).write(|port| {
            port.set_clken(true);
            port.set_iolen(true);
            port.set_iolsrc(Iosrc::Octospi1IoLow);
            port.set_ncsen(true);
        });
        OCTOSPI1.dcr1().write(|config| {
            config.set_csht(GAP);
            config.set_devsize(SIZE);
            config.set_dlybyp(true);
        });
        OCTOSPI1.cr().write(|control| {
            control.set_fthres(WORD.saturating_sub(1).saturating_cast());
            control.set_en(true);
        });
        OCTOSPI1.dcr2().write(|config| config.set_prescaler(DIVIDER));
        for pin in HELD {
            pin.drive(Level::High);
        }
        // Without a flash the lines read as `FF`.
        for pin in DATA.into_iter().chain([CLOCK]) {
            pin.connect(FUNCTION, Pull::Up);
        }
        let (select, function) = SELECT;
        select.connect(function, Pull::Up);
        self.restart()?;
        let mut id = [0; 3];
        self.receive(0x9F, None, &mut id)?;
        let status = self.status()?;
        if !is_chip(id) || status == ERASED || status & BUSY != 0 {
            return Err(Fault);
        }
        if status & PROTECTED != 0 {
            self.order(ENABLE_STATUS, Lines::One)?;
            self.order(UNPROTECT, Lines::One)?;
            self.clock.pause(WAKE);
        }
        Ok(())
    }

    #[inline]
    fn program(&mut self, address: u32, bytes: &[u8]) -> Result<(), Fault> {
        // A byte with all bits changes nothing, so the last word is filled up.
        let length = bytes.len().checked_next_multiple_of(WORD).ok_or(Fault)?;
        self.enable()?;
        self.begin(FunctionalMode::IndirectWrite, (Code::One(0x02), Lines::One), Some(address), length)?;
        for part in bytes.chunks(WORD) {
            let mut word = [ERASED; WORD];
            for (into, from) in word.iter_mut().zip(part) {
                *into = *from;
            }
            self.wait(|| OCTOSPI1.sr().read().ftf())?;
            OCTOSPI1.dr().write(|register| register.set_data(u32::from_le_bytes(word)));
        }
        self.wait(|| OCTOSPI1.sr().read().tcf())
    }

    #[inline]
    fn read(&mut self, address: u32, bytes: &mut [u8]) -> Result<(), Fault> { self.receive(0x03, Some(address), bytes) }
}
