//! Steps of the installation.
#![expect(unsafe_code, reason = "a handler of a fault is unsafe")]

use crate::flash::{Fault, Flash, ROOM, Shield, check, options, shields, verify};
use core::{ops::Range, panic::PanicInfo};
use cortex_m::{Peripherals, asm};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam452_display_chip::{parts::Parts, watchdog::Watchdog};
use rtt_target::{ChannelMode, rprintln, rtt_init_print};

/// Image of the loader, empty in a build without one.
const LOADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/loader.bin"));

/// Addresses of the stack of the loader, the end included.
const STACK: Range<u32> = 0x2000_0008..0x2002_0001;

/// Addresses of the entry of the loader.
const CODE: Range<u32> = 0x0800_0008..0x0800_8000;

/// Get the text for a fault.
const fn describe(fault: Fault) -> &'static str {
    match fault {
        Fault::Boot => "the boot address is not 0x08000000",
        Fault::Chip => "this is no STM32H7B0",
        Fault::Content => "the content is wrong",
        Fault::Error => "the flash reports an error",
        Fault::Locked => "the flash stays locked",
        Fault::Options => "the option bytes are not as expected",
        Fault::Protected => "the read protection is not at level 0",
        Fault::Silent => "the flash does not get ready",
    }
}

/// Do all steps.
fn install(flash: &Flash, watchdog: &mut Watchdog) -> Result<(), Fault> {
    watchdog.feed();
    step("[1] Chip, read protection, boot address and option bytes", check())?;
    watchdog.feed();
    step("[2] Remove the write protection of all sectors", flash.shield(Shield::Off))?;
    watchdog.feed();
    step("[3] Erase all sectors", flash.erase())?;
    watchdog.feed();
    step("[4] Write the loader", flash.program(LOADER))?;
    watchdog.feed();
    step("[5] Compare the flash", verify(LOADER))?;
    watchdog.feed();
    step("[6] Protect only the sectors 0 to 3", flash.shield(Shield::Loader))?;
    watchdog.feed();
    step("[7] Check everything again", check().and_then(|()| verify(LOADER)))
}

/// Whether this build has a loader that can start.
fn is_loader(image: &[u8]) -> bool {
    let Some(&[stack, entry]) = image.as_chunks::<4>().0.first_chunk() else { return false };
    let [top, reset] = [stack, entry].map(u32::from_le_bytes);
    image.len() <= ROOM
        && STACK.contains(&top)
        && top.is_multiple_of(8)
        && CODE.contains(&reset)
        && !reset.is_multiple_of(2)
}

/// Install the loader, and tell the result.
#[entry]
fn main() -> ! {
    rtt_init_print!(ChannelMode::NoBlockSkip, 4096);
    rprintln!("=== OpenHAF: install the loader of the display ===");
    let Some(core) = Peripherals::take() else { stop() };
    let mut parts = Parts::new(core);
    parts.watchdog.feed();
    tell_options();
    if is_loader(LOADER) {
        rprintln!("    Loader of {} bytes", LOADER.len());
        let result = install(&Flash::new(parts.timer), &mut parts.watchdog);
        tell_options();
        parts.watchdog.feed();
        if result.is_ok() {
            rprintln!("=== DONE: the loader is installed and protected ===");
            rprintln!(
                "    Press Ctrl+C, remove the probe and turn the supply off and on: the lights of the four keys blink"
            );
        } else {
            rprintln!("=== FAILED: the loader is NOT installed ===");
            rprintln!("    Leave the probe connected and start again");
        }
    } else {
        rprintln!("=== FAILED: this program has no loader, nothing was changed ===");
    }
    loop {
        parts.watchdog.feed();
    }
}

/// Tell the result of a step.
fn step(name: &str, result: Result<(), Fault>) -> Result<(), Fault> {
    match result {
        Ok(()) => {
            rprintln!("{}: OK", name);
        },
        Err(fault) => {
            rprintln!("{}: FAILED, {}", name, describe(fault));
        },
    }
    result
}

/// Wait for the probe.
fn stop() -> ! {
    loop {
        asm::nop();
    }
}

/// Tell the option bytes.
fn tell_options() {
    let [state, _, _, boot, _] = options();
    rprintln!("    Option bytes {:08X}, write protection {:08X}, boot addresses {:08X}", state, shields(), boot);
}

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    rprintln!("=== FAILED: crash at {:08X}, start again ===", frame.pc());
    stop()
}

/// Handle a panic.
#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    rprintln!("=== FAILED: {} ===", info);
    stop()
}
