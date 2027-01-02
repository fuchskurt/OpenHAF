//! Registers of the chip, and the start.
#![expect(unsafe_code, reason = "it programs the flash and starts the firmware")]

use core::{
    hint,
    ops::RangeInclusive,
    panic::PanicInfo,
    ptr::{with_exposed_provenance, with_exposed_provenance_mut},
    slice,
    sync::atomic::{AtomicBool, Ordering},
};
use cortex_m::{
    Peripherals,
    asm,
    peripheral::{SYST, syst::SystClkSource},
};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam_loader::{BAUD, Cause, FIRMWARE, Loader, MEMORY, PAGE, PAGES, Port, ROOM, Room, checksum::Checksum};
use embassy_stm32::pac::{
    CRC,
    FLASH,
    GPIOA,
    GPIOB,
    GPIOC,
    GPIOD,
    IWDG,
    RCC,
    USART3,
    crc::vals::{RevIn, RevOut},
    gpio::{
        Gpio,
        vals::{Moder, Pupdr},
    },
    iwdg::vals::{Key, Pr},
};

/// Whether a read of the flash had a double error.
static IS_SPOILT: AtomicBool = AtomicBool::new(false);

/// Keys that open the control of the flash.
const KEYS: [u32; 2] = [0x4567_0123, 0xCDEF_89AB];

/// Pages before the firmware.
const FIRST: usize = FIRMWARE.strict_div(PAGE);

/// First double word of the firmware, as the flash counts them for an error.
const OWN: usize = FIRMWARE.strict_div(8);

/// Address of the firmware.
const TABLE: usize = MEMORY.strict_add(FIRMWARE);

/// First address of the entry of the firmware, behind its first two words.
const CODE: usize = TABLE.strict_add(8);

/// Address of the RAM, see `memory.x`.
const RAM: usize = 0x2000_0000;

/// Addresses that the stack of the firmware starts at, the end of the 36 KiB
/// of the RAM included.
const STACK: RangeInclusive<usize> = RAM.strict_add(8)..=RAM.strict_add(0x9000);

/// Clock after a reset in Hz.
const HERTZ: u32 = 16_000_000;

/// Loops of the processor for a millisecond, less 1.
const MILLISECOND: u32 = HERTZ.strict_div(1_000).strict_sub(1);

/// Divider of the serial port, which is at least 16.
const DIVIDER: u32 = HERTZ.strict_div(BAUD);

const _: () = {
    assert!(HERTZ.is_multiple_of(BAUD), "the clock gives the baud rate exactly");
    assert!(DIVIDER >= 16, "the serial port takes 16 samples of a bit");
};

/// Reload of the watchdog: 4096 counts of 500 µs are 2.048 s.
const RELOAD: u16 = 0xFFF;

/// Loads, the auxiliary supply and unused outputs, all on at a high level, and
/// PC13, whose low level turns the radio module on.
const OFF: [(Gpio, &[usize]); 4] =
    [(GPIOA, &[11, 12, 15]), (GPIOB, &[3, 4, 5, 15]), (GPIOC, &[13, 14, 15]), (GPIOD, &[0, 1, 2, 3])];

/// Transmitter and receiver of the radio module at port B.
const LINES: [usize; 2] = [8, 9];

/// Function of both lines that connects them to the serial port.
const SERIAL: u8 = 4;

/// CRC unit, which takes whole words.
struct Unit;

impl Checksum for Unit {
    fn begin(&mut self) {
        CRC.cr().write(|control| {
            control.set_rev_in(RevIn::Word);
            control.set_rev_out(RevOut::Reversed);
            control.set_reset(true);
        });
    }

    fn end(&mut self) -> u32 { !CRC.dr32().read() }

    fn feed(&mut self, bytes: &[u8]) {
        for word in bytes.as_chunks::<4>().0 {
            CRC.dr32().write_value(u32::from_le_bytes(*word));
        }
    }
}

/// Serial port with the clock of the processor.
struct Line<'core> {
    /// Clock.
    clock:  &'core mut SYST,
    /// Milliseconds.
    millis: u32,
}

impl Port for Line<'_> {
    fn now(&mut self) -> u32 {
        feed();
        self.millis = self.millis.wrapping_add(self.clock.has_wrapped().into());
        self.millis
    }

    fn receive(&mut self, until: u32) -> Option<u8> {
        loop {
            if USART3.isr().read().rxne() {
                return Some(USART3.rdr().read().dr().wrapping_cast());
            }
            // A lost byte spoils the checksum.
            USART3.icr().write(|clear| {
                clear.set_ore(true);
                clear.set_ne(true);
                clear.set_fe(true);
            });
            if !until.wrapping_sub(self.now()).cast_signed().is_positive() {
                return None;
            }
        }
    }

    fn send(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            wait(|| USART3.isr().read().txe());
            USART3.tdr().write(|data| data.set_dr(byte.into()));
        }
        wait(|| USART3.isr().read().tc());
    }
}

/// Pages of the flash for the firmware.
struct Pages;

impl Pages {
    /// Lock the control of the flash after a change.
    fn close() {
        ready();
        FLASH.cr().modify(|control| control.set_lock(true));
    }

    /// Unlock the control of the flash and clear the errors of the last change,
    /// `false` if it stays locked.
    fn open() -> bool {
        if FLASH.cr().read().lock() {
            for key in KEYS {
                FLASH.keyr().write_value(key);
            }
        }
        ready();
        FLASH.sr().modify(|_state| {});
        !FLASH.cr().read().lock()
    }
}

impl Room for Pages {
    fn content(&self) -> &[u8] {
        let start = with_exposed_provenance::<u8>(TABLE);
        // SAFETY: the pages are always there, and they change only with `&mut
        // self`, while there is no such slice.
        unsafe { slice::from_raw_parts(hint::black_box(start), ROOM) }
    }

    fn erase(&mut self, page: usize) {
        if page >= PAGES || !Self::open() {
            return;
        }
        FLASH.cr().modify(|control| {
            control.set_per(true);
            control.set_pnb(page.wrapping_add(FIRST).saturating_cast());
        });
        FLASH.cr().modify(|control| control.set_strt(true));
        ready();
        FLASH.cr().modify(|control| control.set_per(false));
        Self::close();
    }

    fn is_sound(&mut self) -> bool {
        asm::dsb();
        let is_spoilt = IS_SPOILT.load(Ordering::Relaxed);
        IS_SPOILT.store(false, Ordering::Relaxed);
        // A corrected error would hide each later one. The flags are cleared by
        // writing them back.
        FLASH.eccr().modify(|_errors| {});
        !is_spoilt
    }

    fn is_startable(&self, length: usize) -> bool {
        let [Some(stack), Some(entry)] = [0, 4].map(|place| {
            let bytes = self.content().get(place..)?.first_chunk()?;
            usize::try_from(u32::from_le_bytes(*bytes)).ok()
        }) else {
            return false;
        };
        let code = CODE..TABLE.saturating_add(length);
        STACK.contains(&stack) && stack.is_multiple_of(8) && code.contains(&entry) && !entry.is_multiple_of(2)
    }

    fn program(&mut self, offset: usize, bytes: [u8; 8]) {
        if offset >= ROOM || !offset.is_multiple_of(8) || !Self::open() {
            return;
        }
        FLASH.cr().modify(|control| control.set_pg(true));
        let base = TABLE.wrapping_add(offset);
        for (word, part) in bytes.as_chunks::<4>().0.iter().zip([base, base.wrapping_add(4)]) {
            let place = with_exposed_provenance_mut::<u32>(part);
            // SAFETY: the double word is in the pages of the firmware, which
            // nothing executes now.
            unsafe { place.write_volatile(u32::from_le_bytes(*word)) }
        }
        ready();
        FLASH.cr().modify(|control| control.set_pg(false));
        Self::close();
    }
}

/// Restart the timeout of the watchdog.
fn feed() { IWDG.kr().write(|register| register.set_key(Key::Reset)); }

/// Hold all loads off. They stay so until the firmware takes them over.
fn hold() {
    RCC.gpioenr().modify(|clocks| {
        clocks.set_gpioaen(true);
        clocks.set_gpioben(true);
        clocks.set_gpiocen(true);
        clocks.set_gpioden(true);
    });
    let _enabled = RCC.gpioenr().read();
    for (port, pins) in OFF {
        for &pin in pins {
            // The level comes first, so that no pin gets high for a moment.
            port.bsrr().write(|lines| lines.set_br(pin, true));
            port.moder().modify(|lines| lines.set_moder(pin, Moder::Output));
        }
    }
}

/// Start the firmware. The serial port and the CRC unit are reset, the watchdog
/// runs, and the pins stay as they are.
fn jump(core: &Peripherals) -> ! {
    RCC.apbrstr1().modify(|resets| resets.set_usart3rst(true));
    RCC.apbrstr1().modify(|resets| resets.set_usart3rst(false));
    RCC.ahbrstr().modify(|resets| resets.set_crcrst(true));
    RCC.ahbrstr().modify(|resets| resets.set_crcrst(false));
    feed();
    // SAFETY: the first word of the firmware is the start of its table.
    unsafe { core.SCB.vtor.write(TABLE.saturating_cast()) }
    asm::dsb();
    asm::isb();
    // SAFETY: the checksum of the firmware is right, its first word is in the
    // RAM, and its second one is an entry in its checked bytes.
    unsafe { asm::bootload(with_exposed_provenance(TABLE)) }
}

/// Check the firmware, and start it unless the radio module has another one.
#[entry]
fn main() -> ! {
    hold();
    // 2 s at 32 kHz, also for the firmware until its first feed.
    for key in [Key::Start, Key::Enable] {
        IWDG.kr().write(|register| register.set_key(key));
    }
    IWDG.pr().write(|divider| divider.set_pr(Pr::DivideBy16));
    IWDG.rlr().write(|count| count.set_rl(RELOAD));
    let Some(mut core) = Peripherals::take() else { stop() };
    core.SYST.set_clock_source(SystClkSource::Core);
    core.SYST.set_reload(MILLISECOND);
    core.SYST.clear_current();
    core.SYST.enable_counter();
    RCC.ahbenr().modify(|clocks| clocks.set_crcen(true));
    open_port();
    let mut loader = Loader { checksum: Unit, port: Line { clock: &mut core.SYST, millis: 0 }, room: Pages };
    // The firmware clears the causes.
    let cause = if RCC.csr().read().pwrrstf() { Cause::Supply } else { Cause::Reset };
    loader.run(cause);
    core.SYST.disable_counter();
    jump(&core)
}

/// Set the serial port up.
fn open_port() {
    RCC.apbenr1().modify(|clocks| clocks.set_usart3en(true));
    let _enabled = RCC.apbenr1().read();
    let [_transmitter, receiver] = LINES;
    GPIOB.pupdr().modify(|lines| lines.set_pupdr(receiver, Pupdr::PullUp));
    for pin in LINES {
        GPIOB.afr(1).modify(|lines| lines.set_afr(pin.wrapping_sub(8), SERIAL));
        GPIOB.moder().modify(|lines| lines.set_moder(pin, Moder::Alternate));
    }
    USART3.brr().write(|divider| divider.set_brr(DIVIDER));
    USART3.cr1().write(|control| {
        control.set_re(true);
        control.set_te(true);
        control.set_ue(true);
    });
}

/// Wait until the flash is ready.
fn ready() { wait(|| !FLASH.sr().read().bsy1() && !FLASH.sr().read().cfgbsy()); }

/// Wait for the watchdog, which resets the chip.
fn stop() -> ! {
    loop {
        asm::nop();
    }
}

/// Wait for a peripheral. The watchdog ends a wait without an end.
fn wait<F>(is_ready: F)
where
    F: Fn() -> bool,
{
    while !is_ready() {
        hint::spin_loop();
    }
}

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(_frame: &ExceptionFrame) -> ! { stop() }

/// Handle a double error of the flash. A double word that lost its supply while
/// it was written can have one. One in the loader itself stops it.
#[exception]
unsafe fn NonMaskableInt() {
    let errors = FLASH.eccr().read();
    // With a corrected error the address is that of the first of both.
    let is_own = !errors.eccc() && (errors.sysf_ecc() || usize::from(errors.addr_ecc()) < OWN);
    if !errors.eccd() || is_own {
        stop();
    }
    FLASH.eccr().modify(|flags| flags.set_eccd(true));
    IS_SPOILT.store(true, Ordering::Relaxed);
}

/// Handle a panic.
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { stop() }
