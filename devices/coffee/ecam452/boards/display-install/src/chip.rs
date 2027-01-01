//! Steps of the installation.
#![expect(unsafe_code, reason = "a handler of a fault is unsafe")]

use crate::flash::{Fault, Flash, ROOM, Shield, check, options, shields, verify};
use core::{ops::Range, panic::PanicInfo};
use cortex_m::{Peripherals, asm};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam_display::{flash::Flash as _, place::Look, update::Standing};
use ecam452_display_chip::{parts::Parts, watchdog::Watchdog};
use rtt_target::{ChannelMode, rprintln, rtt_init_print};

/// Image of the loader, empty in a build without one.
const LOADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/loader.bin"));

/// Addresses of the stack of the loader, the end included.
const STACK: Range<u32> = 0x2000_0008..0x2002_0001;

/// Addresses of the entry of the loader.
const CODE: Range<u32> = 0x0800_0008..0x0800_8000;

/// Get the German text for a fault.
const fn describe(fault: Fault) -> &'static str {
    match fault {
        Fault::Boot => "die Startadresse ist nicht 0x08000000",
        Fault::Chip => "das ist kein STM32H7B0",
        Fault::Content => "der Inhalt stimmt nicht",
        Fault::Error => "der Flash meldet einen Fehler",
        Fault::Locked => "der Flash bleibt gesperrt",
        Fault::Options => "die Option Bytes sind nicht wie erwartet",
        Fault::Protected => "der Leseschutz ist nicht auf Stufe 0",
        Fault::Silent => "der Flash wird nicht fertig",
    }
}

/// Do all steps.
fn install(flash: &mut Flash, watchdog: &mut Watchdog) -> Result<(), Fault> {
    watchdog.feed();
    step("[1] Chip, Leseschutz, Startadresse und Option Bytes", check())?;
    watchdog.feed();
    step("[2] Schreibschutz der Sektoren 0 bis 3 aufheben", flash.shield(Shield::Off))?;
    watchdog.feed();
    step("[3] Sektoren 0 bis 3 loeschen", flash.erase())?;
    watchdog.feed();
    step("[4] Loader schreiben", flash.program(LOADER))?;
    watchdog.feed();
    step("[5] Loader vergleichen", verify(LOADER))?;
    watchdog.feed();
    step("[6] Sektoren 0 bis 3 wieder schuetzen", flash.shield(Shield::On))?;
    watchdog.feed();
    step("[7] Alles noch einmal pruefen", check().and_then(|()| verify(LOADER)))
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

/// Read the external flash, and tell what is in its place.
fn look(parts: &mut Parts) {
    let mut look = Look::new();
    let result = parts.flash.open().and_then(|()| {
        loop {
            parts.watchdog.feed();
            if let Some(state) = look.step(&mut parts.flash, &mut parts.checker)? {
                return Ok(state);
            }
        }
    });
    let Ok(state) = result else {
        rprintln!("[8] Externer Flash: FEHLER, er antwortet nicht");
        return;
    };
    let text = match state.into() {
        Standing::Confirmed => "bestaetigt",
        Standing::Empty => "leer",
        Standing::Fresh => "neu",
        Standing::Spent => "ohne Start",
    };
    rprintln!("[8] Externer Flash: OK, Firmware: {}", text);
}

/// Install the loader, and tell the result.
#[entry]
fn main() -> ! {
    rtt_init_print!(ChannelMode::NoBlockSkip, 4096);
    rprintln!("=== OpenHAF: Loader fuer das Display installieren ===");
    let Some(core) = Peripherals::take() else { stop() };
    let mut parts = Parts::new(core);
    parts.watchdog.feed();
    tell_options();
    if is_loader(LOADER) {
        rprintln!("    Loader mit {} Bytes", LOADER.len());
        let result = install(&mut Flash::new(parts.clock), &mut parts.watchdog);
        tell_options();
        parts.watchdog.feed();
        if result.is_ok() {
            look(&mut parts);
            rprintln!("=== FERTIG: der Loader ist installiert und geschuetzt ===");
            rprintln!("    Strg+C, Sonde ab, Strom aus und wieder an: dann laufen die vier Lichter der Tasten");
        } else {
            rprintln!("=== FEHLER: der Loader ist NICHT richtig installiert ===");
            rprintln!("    Die Sonde verbunden lassen und noch einmal starten");
        }
    } else {
        rprintln!("=== FEHLER: dieses Programm hat keinen Loader, nichts wurde geaendert ===");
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
            rprintln!("{}: FEHLER, {}", name, describe(fault));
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
    rprintln!("    Option Bytes {:08X}, Schreibschutz {:08X}, Startadressen {:08X}", state, shields(), boot);
}

/// Handle a fault of the processor.
#[exception]
unsafe fn HardFault(frame: &ExceptionFrame) -> ! {
    rprintln!("=== FEHLER: Absturz bei {:08X}, noch einmal starten ===", frame.pc());
    stop()
}

/// Handle a panic.
#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    rprintln!("=== FEHLER: {} ===", info);
    stop()
}
