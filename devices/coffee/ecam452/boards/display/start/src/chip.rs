//! Program for the chip.
#![expect(unsafe_code, reason = "both programs have a fixed place in the RAM")]

use core::{
    panic::PanicInfo,
    ptr::{with_exposed_provenance, with_exposed_provenance_mut},
    slice,
};
use cortex_m::{
    asm,
    peripheral::{Peripherals, SCB},
};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam_display::{
    checksum::{Resume as _, START},
    trial::{Program, Trial},
    unpack::{Chances, unpack},
};
use ecam_pictures::{
    index::{Format, Index, ROOM},
    part::Part,
};
use ecam452_display_chip::{
    checksum::Checker,
    flash::{Flash, release},
    mark,
    supply,
    version,
};
use embassy_stm32::pac::RCC;
use static_cell::StaticCell;

/// Place of both programs, as in their `memory.x`.
const PLACE: usize = 0x240C_0000;

/// Longest program.
const LENGTH: usize = 0x4_0000;

/// Place of the index of the pictures.
const INDEX: usize = 0x240B_0000;

/// Ends of a stack in the DTCM.
const STACK: [u32; 2] = [0x2000_0008, 0x2002_0000];

/// Packed firmware.
const FIRMWARE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/firmware.packed"));

/// Memory to unpack the firmware.
static CHANCES: StaticCell<Chances> = StaticCell::new();

const _: () = assert!(INDEX.strict_add(ROOM) <= mark::PLACE, "the index ends before the mark");

/// Whether a program of this `length` begins with a stack in the DTCM, and with
/// an entry in itself.
fn is_startable(program: &[[u8; 4]], length: u32) -> bool {
    let &[stack, reset, ..] = program else { return false };
    let [top, first] = [stack, reset].map(u32::from_le_bytes);
    let ([low, high], start) = (STACK, PLACE.saturating_cast::<u32>());
    (low..=high).contains(&top)
        && top.is_multiple_of(8)
        && (start..start.saturating_add(length)).contains(&first)
        && !first.is_multiple_of(2)
}

/// Copy the surface, `None` without a whole one. It has to have the version of
/// the starter, so that each update of the display brings a program of its own.
fn copy(room: &mut [[u8; 4]], code: &mut [[u8; 4]], checker: &mut Checker) -> Option<()> {
    let mut flash = Flash::open(1)?;
    flash.read(0, room)?;
    let index = Index::read(room.as_flattened().as_array()?, checker)?;
    let entry = index.find(Part::PROGRAM).filter(|_| version::read() == Some(index.version()))?;
    let length = entry.length.saturating_cast::<usize>();
    let used = code.get_mut(..length.div_ceil(4)).filter(|_| entry.format == Format::Program)?;
    flash.read(entry.place, used)?;
    let sum = checker.resume(START, used.as_flattened().get(..length)?);
    (is_startable(used, entry.length) && sum == entry.sum).then_some(())
}

/// Get a part of the RAM in words.
///
/// # Safety
///
/// The place is in the AXI SRAM, and this is called once for it.
const unsafe fn words(place: usize, length: usize) -> &'static mut [[u8; 4]] {
    // SAFETY: the caller promises it, and bytes have each content.
    unsafe { slice::from_raw_parts_mut(with_exposed_provenance_mut(place), length.div_ceil(4)) }
}

/// Start the program that the last starts allow.
#[entry]
fn main() -> ! {
    let Some(mut core) = Peripherals::take() else { SCB::sys_reset() };
    core.SCB.enable_icache();
    // The RAM has to be written only with a right supply.
    let _is_full = supply::set_up();
    mark::take_supply();
    // SAFETY: nothing else uses these places.
    let room = unsafe { words(INDEX, ROOM) };
    // SAFETY: as before.
    let program = unsafe { words(PLACE, LENGTH) };
    let mut checker = Checker::new();
    let trial = Trial::begin(mark::read());
    // A copy that hangs ends by the watchdog, and the next start is simpler.
    mark::write(trial);
    let is_plain = trial.program() == Program::Plain;
    let has_surface = !is_plain && copy(room, program, &mut checker).is_some();
    release();
    if !has_surface && !is_plain {
        // Without a whole surface the next start looks for one again.
        mark::erase();
    }
    if !has_surface {
        let bytes = program.as_flattened_mut();
        let Some(length) = unpack(FIRMWARE, bytes, CHANCES.init_with(Chances::new), &mut checker).map(<[u8]>::len)
        else {
            stop()
        };
        if !is_startable(program, length.saturating_cast()) {
            stop();
        }
    }
    start(&mut core.SCB)
}

/// Start the program in the RAM with the chip as the loader left it.
fn start(scb: &mut SCB) -> ! {
    RCC.ahb1rstr().modify(|resets| resets.set_crcrst(true));
    RCC.ahb1rstr().modify(|resets| resets.set_crcrst(false));
    scb.disable_icache();
    // SAFETY: the program begins with its table.
    unsafe { scb.vtor.write(PLACE.saturating_cast()) }
    asm::dsb();
    asm::isb();
    // SAFETY: the check value of the program is right, and so are its stack and
    // its entry.
    unsafe { asm::bootload(with_exposed_provenance(PLACE)) }
}

/// Wait for the watchdog, which resets the chip.
fn stop() -> ! {
    loop {
        asm::nop();
    }
}

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(_frame: &ExceptionFrame) -> ! { SCB::sys_reset() }

/// Handle a panic.
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { SCB::sys_reset() }
