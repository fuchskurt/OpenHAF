//! Flash of the processor, and the write protection of its sectors.
#![expect(unsafe_code, reason = "it programs the flash")]

use core::{
    ptr::{with_exposed_provenance, with_exposed_provenance_mut},
    time::Duration,
};
use cortex_m::asm;
use ecam452_display_chip::clock::Timer;
use embassy_stm32::pac::{DBGMCU, FLASH, flash::vals::Rdp};

/// Address of the flash.
const MEMORY: usize = 0x0800_0000;

/// Bytes of the flash.
const SIZE: usize = 0x2_0000;

/// Bytes of the sectors of the loader.
pub const ROOM: usize = 0x8000;

/// Bytes that are programmed at once.
pub const WORD: usize = 16;

/// Sectors of the flash.
const SECTORS: u8 = 16;

/// Bits of the write protection, each for four sectors and 0 while it is on.
const GROUPS: usize = 4;

/// Bit for the sectors of the loader.
const OWN_GROUP: usize = 0;

/// Identification of the STM32H7B0.
const CHIP: u16 = 0x480;

/// Boot address, in 64 KiB.
const BOOT: u16 = 0x0800;

/// Keys that open the control of the flash.
const KEYS: [u32; 2] = [0x4567_0123, 0xCDEF_89AB];

/// Keys that open the option bytes.
const OPTION_KEYS: [u32; 2] = [0x0819_2A3B, 0x4C5D_6E7F];

/// Longest time of a change, an erase of a sector takes 2 ms.
const LIMIT: Duration = Duration::from_millis(1_000);

/// Bits of the state of the option bytes that are no options.
const STATE: u32 = 0x4000_0001;

/// Bits of the registers of [`options`] that the chip documents. The others can
/// differ between the present and the next options.
const KNOWN: [u32; 5] = [0xA03F_FFDC, 0x8FFF_0FFF, 0x8FFF_0FFF, u32::MAX, 0xFFFF];

/// Why a step failed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// The chip starts somewhere else.
    Boot,
    /// It is another chip.
    Chip,
    /// The flash has another content than the loader.
    Content,
    /// The flash tells an error.
    Error,
    /// The control of the flash stays locked.
    Locked,
    /// The option bytes are not as they should be.
    Options,
    /// The read protection is on.
    Protected,
    /// The flash does not end a change.
    Silent,
}

/// Write protection of the flash.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shield {
    /// The sectors of the loader cannot change, and all others can.
    Loader,
    /// All sectors can change.
    Off,
}

/// Flash with its control.
pub struct Flash {
    /// Timer for the timeouts.
    timer: Timer,
}

impl Flash {
    /// Erase all sectors, the one with the seal of a firmware first.
    ///
    /// # Errors
    ///
    /// A [`Fault`] of the flash.
    pub fn erase(&self) -> Result<(), Fault> {
        self.open()?;
        for sector in (0..SECTORS).rev() {
            FLASH.bank(0).cr().modify(|control| {
                control.set_per(true);
                control.set_pnb(sector);
            });
            FLASH.bank(0).cr().modify(|control| control.set_strt(true));
            let is_done = self.settle();
            FLASH.bank(0).cr().modify(|control| {
                control.set_per(false);
                control.set_pnb(0);
            });
            is_done?;
        }
        close();
        Ok(())
    }

    /// Get the control of the flash.
    pub const fn new(timer: Timer) -> Self { Self { timer } }

    /// Open the control and clear the errors of the last change.
    fn open(&self) -> Result<(), Fault> {
        self.settle_before()?;
        if FLASH.bank(0).cr().read().lock() {
            for key in KEYS {
                FLASH.bank(0).keyr().write_value(key);
            }
        }
        if FLASH.bank(0).cr().read().lock() { Err(Fault::Locked) } else { Ok(()) }
    }

    /// Write the loader into the erased sectors, its first bytes last.
    ///
    /// # Errors
    ///
    /// A [`Fault`] of the flash.
    pub fn program(&self, image: &[u8]) -> Result<(), Fault> {
        self.open()?;
        let places = (MEMORY..MEMORY.saturating_add(ROOM)).step_by(WORD);
        for (address, part) in places.zip(image.chunks(WORD)).rev() {
            let mut bytes = [0xFF; WORD];
            for (into, from) in bytes.iter_mut().zip(part) {
                *into = *from;
            }
            FLASH.bank(0).cr().modify(|control| control.set_pg(true));
            for (place, word) in (address..).step_by(4).zip(bytes.as_chunks::<4>().0) {
                let target = with_exposed_provenance_mut::<u32>(place);
                // SAFETY: the address is in the sectors of the loader, and
                // this program runs in the RAM.
                unsafe { target.write_volatile(u32::from_le_bytes(*word)) }
            }
            asm::dsb();
            let is_done = self.settle();
            FLASH.bank(0).cr().modify(|control| control.set_pg(false));
            is_done?;
        }
        close();
        Ok(())
    }

    /// Wait for the end of a change, and check it.
    fn settle(&self) -> Result<(), Fault> {
        let is_ready = self.timer.wait(LIMIT, || {
            let state = FLASH.bank(0).sr().read();
            !state.bsy() && !state.qw() && !state.wbne()
        });
        let state = FLASH.bank(0).sr().read();
        if !is_ready {
            return Err(Fault::Silent);
        }
        let has_failed = state.wrperr() || state.pgserr() || state.strberr() || state.incerr();
        if has_failed { Err(Fault::Error) } else { Ok(()) }
    }

    /// Wait for a change of another program, and clear its errors.
    fn settle_before(&self) -> Result<(), Fault> {
        if self.settle() == Err(Fault::Silent) {
            return Err(Fault::Silent);
        }
        FLASH.bank(0).ccr().write(|clear| {
            clear.set_clr_eop(true);
            clear.set_clr_wrperr(true);
            clear.set_clr_pgserr(true);
            clear.set_clr_strberr(true);
            clear.set_clr_incerr(true);
        });
        Ok(())
    }

    /// Change the write protection, and check that all other options stay.
    ///
    /// # Errors
    ///
    /// A [`Fault`] of the flash, or [`Fault::Options`].
    pub fn shield(&self, shield: Shield) -> Result<(), Fault> {
        let before = options();
        let groups = FLASH.bank(0).wpsn_cur().read();
        let mut wanted = groups;
        for group in 0..GROUPS {
            wanted.set_wrps(group, shield == Shield::Off || group != OWN_GROUP);
        }
        if groups != wanted {
            self.settle_before()?;
            if has_other_changes() {
                return Err(Fault::Options);
            }
            if FLASH.optcr().read().optlock() {
                for key in OPTION_KEYS {
                    FLASH.optkeyr().write_value(key);
                }
            }
            if FLASH.optcr().read().optlock() {
                return Err(Fault::Locked);
            }
            FLASH.optccr().write(|clear| clear.set_clr_optchangeerr(true));
            FLASH.bank(0).wpsn_prg().write_value(wanted);
            asm::dsb();
            FLASH.optcr().modify(|control| control.set_optstrt(true));
            let is_ready = self.timer.wait(LIMIT, || !FLASH.optsr_cur().read().opt_busy());
            FLASH.optcr().modify(|control| control.set_optlock(true));
            if !is_ready {
                return Err(Fault::Silent);
            }
        }
        let is_right = FLASH.bank(0).wpsn_cur().read() == wanted && options() == before;
        if is_right { Ok(()) } else { Err(Fault::Options) }
    }
}

/// Check that this is the right chip with the right options.
///
/// # Errors
///
/// The [`Fault`] that is found.
pub fn check() -> Result<(), Fault> {
    if DBGMCU.idcode().read().dev_id() != CHIP {
        return Err(Fault::Chip);
    }
    if FLASH.optsr_cur().read().rdp() != Rdp::Level0 {
        return Err(Fault::Protected);
    }
    if FLASH.boot_cur().read().boot_add0() != BOOT {
        return Err(Fault::Boot);
    }
    if has_other_changes() { Err(Fault::Options) } else { Ok(()) }
}

/// Lock the control of the flash.
fn close() { FLASH.bank(0).cr().modify(|control| control.set_lock(true)); }

/// Whether a change of an option other than the write protection waits.
fn has_other_changes() -> bool {
    let bank = FLASH.bank(0);
    let waiting = [
        FLASH.optsr_prg().read().0,
        bank.prar_prg().read().0,
        bank.scar_prg().read().0,
        FLASH.boot_prg().read().0,
        FLASH.otpblr_prg().read().0,
    ];
    waiting.into_iter().zip(options()).zip(KNOWN).any(|((next, present), known)| (next ^ present) & known != 0)
}

/// Get all options but the write protection.
pub fn options() -> [u32; 5] {
    let bank = FLASH.bank(0);
    [
        FLASH.optsr_cur().read().0 & !STATE,
        bank.prar_cur().read().0,
        bank.scar_cur().read().0,
        FLASH.boot_cur().read().0,
        FLASH.otpblr_cur().read().0,
    ]
}

/// Get the write protection of all sectors.
pub fn shields() -> u32 { FLASH.bank(0).wpsn_cur().read().0 }

/// Compare the flash: the loader, and behind it nothing.
///
/// # Errors
///
/// [`Fault::Content`] for another content.
pub fn verify(image: &[u8]) -> Result<(), Fault> {
    let wanted = image.iter().copied().chain([0xFF; WORD].into_iter().cycle());
    let is_same = (MEMORY..MEMORY.saturating_add(SIZE)).zip(wanted).all(|(address, byte)| {
        // SAFETY: the address is in the flash.
        let stored = unsafe { with_exposed_provenance::<u8>(address).read_volatile() };
        stored == byte
    });
    if is_same { Ok(()) } else { Err(Fault::Content) }
}
