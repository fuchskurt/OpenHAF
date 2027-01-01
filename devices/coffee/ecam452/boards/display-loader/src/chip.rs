//! Program for the chip: the flash of the processor, and the start.
#![expect(unsafe_code, reason = "it programs the flash and starts the firmware")]

use core::{
    hint,
    panic::PanicInfo,
    ptr::{with_exposed_provenance, with_exposed_provenance_mut},
    sync::atomic::{AtomicU32, AtomicUsize, Ordering},
};
use cortex_m::{
    asm,
    peripheral::{Peripherals, SCB},
};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam_display::{
    exchange::Block,
    loader::{Light, Loader, Next, Port, Room},
    seal::{FIRMWARE, OWN_SECTORS, SEAL, SECTORS, WORD, WORD_U32, Word},
};
use ecam_model::time::Millis;
use ecam452_display_chip::{
    clock::Clock,
    link::Link,
    parts::{Parts, release},
    pins::Pin,
    watchdog::Watchdog,
};
use embassy_stm32::pac::FLASH;

/// Address that the handler of the NMI reads.
static PLACE: AtomicUsize = AtomicUsize::new(TABLE);

/// Word that it has read.
static CONTENT: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

/// Address of the firmware.
const TABLE: usize = FIRMWARE.saturating_cast();

/// Keys that open the control of the flash.
const KEYS: [u32; 2] = [0x4567_0123, 0xCDEF_89AB];

/// Bit that lets the handler of the NMI read a damaged word without a fault.
const IGNORE: u32 = 0x100;

/// Bit that calls the handler of the NMI.
const CALL: u32 = 0x8000_0000;

/// Faults of the bus, which are cleared by writing them back.
const FAULTS: u32 = 0xFF00;

const _: () = assert!(size_of_val(&CONTENT) == WORD, "the handler reads a whole word");

/// Link, clock, light and watchdog.
struct Front {
    /// Clock.
    clock:    Clock,
    /// Link.
    link:     Link,
    /// Watchdog.
    watchdog: Watchdog,
}

impl Port for Front {
    fn exchange(&mut self, block: &Block) -> Option<Block> {
        self.watchdog.feed();
        self.link.exchange(block)
    }

    fn now(&mut self) -> Millis { self.clock.now() }

    fn show(&mut self, light: Light) { Pin::HOT.set(light.into()); }
}

/// Sectors of the firmware. No other sector changes.
struct Sectors<'core>(&'core mut SCB);

impl Sectors<'_> {
    /// Lock the control of the flash after a change.
    fn close() {
        ready();
        FLASH.bank(0).cr().write(|control| control.set_lock(true));
    }

    /// Unlock the control of the flash and clear the errors of the last change.
    fn open() {
        ready();
        if FLASH.bank(0).cr().read().lock() {
            for key in KEYS {
                FLASH.bank(0).keyr().write_value(key);
            }
        }
        clear();
    }
}

impl Room for Sectors<'_> {
    fn erase(&mut self, sector: u32) {
        if sector >= SECTORS {
            return;
        }
        let number = sector.saturating_add(OWN_SECTORS);
        Self::open();
        FLASH.bank(0).cr().modify(|control| {
            control.set_per(true);
            control.set_pnb(number.saturating_cast());
        });
        FLASH.bank(0).cr().modify(|control| control.set_strt(true));
        asm::dsb();
        Self::close();
    }

    fn program(&mut self, place: u32, word: Word) {
        if place > SEAL || !place.is_multiple_of(WORD_U32) {
            return;
        }
        Self::open();
        FLASH.bank(0).cr().modify(|control| control.set_pg(true));
        asm::dsb();
        asm::isb();
        let start = TABLE.saturating_add(place.saturating_cast());
        for (address, part) in (start..).step_by(4).zip(word.as_chunks::<4>().0) {
            let target = with_exposed_provenance_mut::<u32>(address);
            // SAFETY: the address is in the sectors of the firmware, which
            // nothing executes now.
            unsafe { target.write_volatile(u32::from_le_bytes(*part)) }
            asm::dsb();
        }
        Self::close();
    }

    fn read(&mut self, place: u32) -> Option<Word> {
        if place > SEAL || !place.is_multiple_of(WORD_U32) {
            return None;
        }
        clear();
        PLACE.store(TABLE.saturating_add(place.saturating_cast()), Ordering::Relaxed);
        asm::dsb();
        // SAFETY: the handler only reads the flash.
        unsafe { self.0.icsr.write(CALL) }
        asm::dsb();
        asm::isb();
        let faults = self.0.cfsr.read() & FAULTS;
        // SAFETY: this only clears the faults that were read.
        unsafe { self.0.cfsr.write(faults) }
        if faults != 0 || FLASH.bank(0).sr().read().dbeccerr() {
            return None;
        }
        let mut word = [0; WORD];
        for (into, from) in word.as_chunks_mut::<4>().0.iter_mut().zip(&CONTENT) {
            *into = from.load(Ordering::Relaxed).to_le_bytes();
        }
        Some(word)
    }
}

/// Clear the errors of the flash.
fn clear() {
    FLASH.bank(0).ccr().write(|errors| {
        errors.set_clr_dbeccerr(true);
        errors.set_clr_eop(true);
        errors.set_clr_incerr(true);
        errors.set_clr_pgserr(true);
        errors.set_clr_strberr(true);
        errors.set_clr_wrperr(true);
    });
}

/// Start the firmware.
fn jump(scb: &SCB) -> ! {
    // SAFETY: the firmware begins with its table.
    unsafe { scb.vtor.write(FIRMWARE) }
    asm::dsb();
    asm::isb();
    // SAFETY: the check value of the firmware is right, its first word is the
    // end of a stack in a RAM, and its second one an entry in its bytes.
    unsafe { asm::bootload(with_exposed_provenance(TABLE)) }
}

/// Serve the power board until a firmware starts.
#[entry]
fn main() -> ! {
    let Some(peripherals) = Peripherals::take() else { stop() };
    let Parts { checker, clock, mut core, link, timer: _, mut watchdog } = Parts::new(peripherals);
    watchdog.start();
    // SAFETY: only the handler of the NMI reads without a fault.
    unsafe { core.SCB.ccr.modify(|control| control | IGNORE) }
    let mut loader = Loader::new(Front { clock, link, watchdog }, Sectors(&mut core.SCB), checker);
    while loader.pass() == Next::Again {}
    let mut front = loader.release();
    front.watchdog.feed();
    release(front.link);
    // SAFETY: this is the state after a reset.
    unsafe { core.SCB.ccr.modify(|control| control & !IGNORE) }
    jump(&core.SCB)
}

/// Wait until the flash is ready. The watchdog ends a wait without an end.
fn ready() {
    loop {
        let state = FLASH.bank(0).sr().read();
        if !state.bsy() && !state.qw() && !state.wbne() {
            return;
        }
        hint::spin_loop();
    }
}

/// Wait for the watchdog, which resets the chip.
fn stop() -> ! {
    loop {
        asm::nop();
    }
}

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(_frame: &ExceptionFrame) -> ! { stop() }

/// Read a word of the flash, in which a damaged one is no fault.
#[exception]
unsafe fn NonMaskableInt() {
    let start = PLACE.load(Ordering::Relaxed);
    for (address, word) in (start..).step_by(4).zip(&CONTENT) {
        let source = with_exposed_provenance::<u32>(address);
        // SAFETY: the address is in the flash.
        word.store(unsafe { source.read_volatile() }, Ordering::Relaxed);
    }
    asm::dsb();
}

/// Handle a panic.
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { stop() }
