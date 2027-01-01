//! External flash, a W25Q128FV at OCTOSPI1, see `docs/display-pictures.md`.

use crate::checksum::Checker;
use core::hint;
use cortex_m::asm;
use ecam_display::checksum::Resume as _;
use embassy_stm32::pac::{
    GPIOB,
    GPIOD,
    GPIOE,
    OCTOSPI1,
    RCC,
    gpio::{
        Gpio,
        vals::{Moder, Ospeedr, Pupdr},
    },
    octospi::vals::{FunctionalMode, PhaseMode, SampleShift, SizeInBits},
};

/// Lines with their functions: chip select, clock and the four data lines.
const LINES: [(Gpio, usize, u8); 6] =
    [(GPIOB, 6, 10), (GPIOB, 2, 9), (GPIOD, 11, 9), (GPIOD, 12, 9), (GPIOE, 2, 9), (GPIOD, 13, 9)];

/// Answer of a W25Q128FV to the question for its type.
const TYPE: [u8; 3] = [0xEF, 0x40, 0x18];

/// Command: erase a sector.
const ERASE: u8 = 0x20;

/// Command: permit a change.
const PERMIT: u8 = 0x06;

/// Command: permit a change of a status that is lost without the supply.
const PERMIT_STATUS: u8 = 0x50;

/// Command: write up to 256 bytes.
const PROGRAM: u8 = 0x02;

/// Command: read on four lines.
const READ: u8 = 0xEB;

/// Command: both parts of a reset.
const RESET: [u8; 2] = [0x66, 0x99];

/// Command: get the first status.
const STATUS: u8 = 0x05;

/// Command: get the second status.
const STATUS_2: u8 = 0x35;

/// Command: get the type.
const ASK_TYPE: u8 = 0x9F;

/// Command: write the second status.
const WRITE_STATUS_2: u8 = 0x31;

/// Bit of the second status that opens all four data lines.
const QUAD: u8 = 2;

/// Bit of the first status during a change.
const BUSY: u32 = 1;

/// Size of the flash as a power of 2, less 1.
const SIZE: u8 = 23;

/// Clocks between two commands, less 1. The flash wants 50 ns.
const GAP: u8 = 3;

/// Empty clocks before the data of a [`READ`].
const EMPTY: u8 = 4;

/// Bytes that the FIFO gives or takes at once.
const WORD: usize = 4;

/// Words that are read at once for a check value.
const PART: usize = 64;

/// Bytes that the flash writes at once.
pub const PAGE: usize = 256;

/// Looks at a flag until the wait has failed, 10 ms at least. Each look takes
/// several clocks of the bus.
const LOOKS: u32 = 400_000;

/// Questions for the type after a reset, 1 ms at least.
const TRIES: u16 = 1_000;

/// Clocks between two looks at the status during a change.
const INTERVAL: u16 = 4_000;

/// Lines of the data of a command.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Data {
    /// Four, for a [`READ`].
    Four(usize),
    /// None.
    None,
    /// One.
    One(usize),
}

/// Flash that answers. It is open for commands.
#[derive(Debug)]
pub struct Flash(());

impl Flash {
    /// Begin to erase the sector at this `address`.
    #[inline]
    pub fn erase(&mut self, address: u32) -> Option<()> {
        order(PERMIT, None)?;
        order(ERASE, Some(address))
    }

    /// End the watch for a change that did not end in its time.
    #[inline]
    pub fn give_up(&mut self) {
        rest();
        OCTOSPI1.cr().modify(|control| control.set_abort(true));
    }

    /// Make the flash a part of the memory from `90000000` on, which the
    /// processor and the DMA read.
    #[inline]
    pub fn map(&mut self) -> Option<()> { begin(FunctionalMode::MemoryMapped, READ, None, Data::Four(WORD)) }

    /// Turn the interface on with a clock that is the one of the bus divided by
    /// `divider`, and reset the flash. `None` without a W25Q128FV.
    #[inline]
    #[must_use = "the flash is only opened"]
    pub fn open(divider: u8) -> Option<Self> {
        set_up(divider);
        let own = Self(());
        for part in RESET {
            order(part, None)?;
        }
        // It needs 30 µs then, and answers nothing until it is ready.
        let mut answers = (0..TRIES).map_while(|_| receive_word(ASK_TYPE));
        let has_type = answers.any(|word| word.starts_with(&TYPE));
        if !has_type {
            return None;
        }
        let [status, ..] = receive_word(STATUS_2)?;
        if status & QUAD == 0 {
            order(PERMIT_STATUS, None)?;
            begin(FunctionalMode::IndirectWrite, WRITE_STATUS_2, None, Data::One(1))?;
            send([status | QUAD; WORD])?;
            until(|| OCTOSPI1.sr().read().tcf())?;
        }
        let [opened, ..] = receive_word(STATUS_2)?;
        (opened & QUAD != 0).then_some(own)
    }

    /// Read whole words from `place` on.
    #[inline]
    pub fn read(&mut self, place: u32, words: &mut [[u8; WORD]]) -> Option<()> {
        let length = words.as_flattened().len();
        begin(FunctionalMode::IndirectRead, READ, Some(place), Data::Four(length))?;
        for word in words {
            *word = receive()?;
        }
        Some(())
    }

    /// Go on with the check value `sum` over words from `place` on.
    #[inline]
    pub fn sum(&mut self, place: u32, count: usize, sum: u32, checker: &mut Checker) -> Option<u32> {
        let mut part = [[0; WORD]; PART];
        let mut own = sum;
        for start in (0..count).step_by(PART) {
            let used = part.get_mut(..count.saturating_sub(start).min(PART))?;
            let address = start.saturating_mul(WORD).saturating_cast();
            self.read(place.checked_add(address)?, used)?;
            own = checker.resume(own, used.as_flattened());
        }
        Some(own)
    }

    /// End the use as memory.
    #[inline]
    pub fn unmap(&mut self) -> Option<()> {
        asm::dsb();
        OCTOSPI1.cr().modify(|control| control.set_abort(true));
        until(|| !OCTOSPI1.sr().read().busy())
    }

    /// Let the interface look for the end of a change, and tell it by its
    /// interrupt.
    #[inline]
    pub fn watch(&mut self) -> Option<()> {
        OCTOSPI1.psmkr().write(|mask| mask.set_mask(BUSY));
        OCTOSPI1.psmar().write(|wanted| wanted.set_match_(0));
        OCTOSPI1.pir().write(|pause| pause.set_interval(INTERVAL));
        OCTOSPI1.cr().modify(|control| {
            control.set_apms(true);
            control.set_fmode(FunctionalMode::AutoStatusPolling);
            control.set_smie(true);
        });
        // The manual starts this mode by the next register that is written.
        OCTOSPI1.ir().write(|register| register.set_instruction(STATUS.into()));
        begin(FunctionalMode::AutoStatusPolling, STATUS, None, Data::One(1))
    }

    /// Begin to write an erased page at this `address`.
    #[inline]
    pub fn write(&mut self, address: u32, page: &[u8; PAGE]) -> Option<()> {
        order(PERMIT, None)?;
        begin(FunctionalMode::IndirectWrite, PROGRAM, Some(address), Data::One(PAGE))?;
        for &word in page.as_chunks::<WORD>().0 {
            send(word)?;
        }
        until(|| OCTOSPI1.sr().read().tcf())
    }
}

/// Begin a command. The last register that it needs starts it.
fn begin(mode: FunctionalMode, code: u8, address: Option<u32>, data: Data) -> Option<()> {
    until(|| !OCTOSPI1.sr().read().busy())?;
    OCTOSPI1.fcr().write(|flags| {
        flags.set_csmf(true);
        flags.set_ctcf(true);
        flags.set_ctef(true);
    });
    OCTOSPI1.cr().modify(|control| control.set_fmode(mode));
    let (lines, length) = match data {
        Data::Four(length) => (PhaseMode::FourLines, length),
        Data::None => (PhaseMode::None, 0),
        Data::One(length) => (PhaseMode::OneLine, length),
    };
    OCTOSPI1.dlr().write(|count| count.set_dl(length.saturating_sub(1).saturating_cast()));
    OCTOSPI1.tcr().write(|timing| {
        timing.set_dcyc(if lines == PhaseMode::FourLines { EMPTY } else { 0 });
        timing.set_sshift(SampleShift::HalfCycle);
    });
    OCTOSPI1.ccr().write(|config| {
        config.set_imode(PhaseMode::OneLine);
        config.set_isize(SizeInBits::_8bit);
        config.set_adsize(SizeInBits::_24bit);
        config.set_dmode(lines);
        if lines == PhaseMode::FourLines {
            // The byte behind the address ends each other mode.
            config.set_abmode(PhaseMode::FourLines);
            config.set_absize(SizeInBits::_8bit);
            config.set_admode(PhaseMode::FourLines);
        } else if address.is_some() {
            config.set_admode(PhaseMode::OneLine);
        } else {
            config.set_admode(PhaseMode::None);
        }
    });
    OCTOSPI1.abr().write(|bytes| bytes.set_alternate(u8::MAX.into()));
    OCTOSPI1.ir().write(|register| register.set_instruction(code.into()));
    if let Some(place) = address {
        OCTOSPI1.ar().write(|register| register.set_address(place));
    }
    Some(())
}

/// Send a command without data.
fn order(code: u8, address: Option<u32>) -> Option<()> {
    begin(FunctionalMode::IndirectWrite, code, address, Data::None)?;
    until(|| OCTOSPI1.sr().read().tcf())
}

/// Turn the interface off, and reset it with its pins.
#[inline]
pub fn release() {
    for (port, pin, _) in LINES {
        port.moder().modify(|modes| modes.set_moder(pin, Moder::Analog));
        port.pupdr().modify(|lines| lines.set_pupdr(pin, Pupdr::Floating));
    }
    reset();
    RCC.ahb3enr().modify(|clocks| {
        clocks.set_octospi1en(false);
        clocks.set_octospimen(false);
    });
}

/// Get a word from the FIFO.
fn receive() -> Option<[u8; WORD]> {
    until(|| OCTOSPI1.sr().read().ftf())?;
    Some(OCTOSPI1.dr().read().data().to_le_bytes())
}

/// Get four bytes behind a command. A status is the same in each.
fn receive_word(code: u8) -> Option<[u8; WORD]> {
    begin(FunctionalMode::IndirectRead, code, None, Data::One(WORD))?;
    receive()
}

/// Reset the interface.
fn reset() {
    RCC.ahb3rstr().modify(|resets| {
        resets.set_octospi1rst(true);
        resets.set_octospimrst(true);
    });
    RCC.ahb3rstr().modify(|resets| {
        resets.set_octospi1rst(false);
        resets.set_octospimrst(false);
    });
}

/// Clear the interrupt for the end of a change.
#[inline]
pub fn rest() {
    OCTOSPI1.cr().modify(|control| control.set_smie(false));
    OCTOSPI1.fcr().write(|flags| flags.set_csmf(true));
}

/// Put a word into the FIFO, which drops what is behind the length.
fn send(word: [u8; WORD]) -> Option<()> {
    until(|| OCTOSPI1.sr().read().ftf())?;
    OCTOSPI1.dr().write(|register| register.set_data(u32::from_le_bytes(word)));
    Some(())
}

/// Reset the interface, and set it up with its pins. A flash that is not there
/// reads as `FF`.
fn set_up(divider: u8) {
    RCC.ahb3enr().modify(|clocks| {
        clocks.set_octospi1en(true);
        clocks.set_octospimen(true);
    });
    RCC.ahb4enr().modify(|clocks| {
        clocks.set_gpioben(true);
        clocks.set_gpioden(true);
        clocks.set_gpioeen(true);
    });
    let _enabled = RCC.ahb4enr().read();
    reset();
    OCTOSPI1.dcr1().write(|config| {
        config.set_csht(GAP);
        config.set_devsize(SIZE);
        config.set_dlybyp(true);
    });
    OCTOSPI1.cr().write(|control| {
        control.set_fthres(WORD.saturating_sub(1).saturating_cast());
        control.set_en(true);
    });
    OCTOSPI1.dcr2().write(|config| config.set_prescaler(divider.saturating_sub(1)));
    for (port, pin, function) in LINES {
        // nonzero: a constant.
        port.afr(pin.wrapping_div(8)).modify(|lines| lines.set_afr(pin.wrapping_rem(8), function));
        port.ospeedr().modify(|lines| lines.set_ospeedr(pin, Ospeedr::VeryHighSpeed));
        port.pupdr().modify(|lines| lines.set_pupdr(pin, Pupdr::PullUp));
        port.moder().modify(|lines| lines.set_moder(pin, Moder::Alternate));
    }
}

/// Wait until `is_ready`, `None` if it does not come. This has its own limit,
/// as it runs before the clock of the tasks.
fn until(mut is_ready: impl FnMut() -> bool) -> Option<()> {
    for _ in 0..LOOKS {
        if is_ready() {
            return Some(());
        }
        hint::spin_loop();
    }
    None
}
