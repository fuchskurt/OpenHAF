//! Program for the chip: the RAM for the firmware, and its start.
#![expect(unsafe_code, reason = "it writes the RAM and starts the firmware")]

use core::{
    panic::PanicInfo,
    ptr::{with_exposed_provenance, with_exposed_provenance_mut},
    slice,
};
use cortex_m::{Peripherals, asm};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam_display::{
    exchange::Block,
    loader::{Board, Hardware, Lights, Loader, Memory, Next},
    place::{MEMORY, ROOM},
    time::{Clock, Moment},
};
use ecam452_display_chip::{
    clock,
    link::Link,
    parts::{Parts, cause, release},
    pins,
};
use embassy_stm32 as _;

/// Address of the RAM for the firmware.
const TABLE: usize = MEMORY.saturating_cast();

/// Link, clock, lights and watchdog.
struct Front {
    /// Clock.
    clock: clock::Clock,
    /// Link.
    link:  Link,
}

impl Board for Front {
    fn exchange(&mut self, block: &Block) -> Option<Block> { self.link.exchange(block) }

    fn show(&mut self, lights: Lights) { pins::show(lights); }
}

impl Clock for Front {
    fn now(&mut self) -> Moment { self.clock.now() }
}

/// RAM for the firmware, which nothing else uses.
struct Room;

impl Memory for Room {
    fn content(&self, length: u32) -> &[u8] {
        let size = if length > ROOM { 0 } else { length.saturating_cast() };
        // SAFETY: these bytes are in the RAM, and they change only with `&mut
        // self`, while there is no such slice.
        unsafe { slice::from_raw_parts(with_exposed_provenance(TABLE), size) }
    }

    fn write(&mut self, offset: u32, bytes: &[u8]) {
        for (place, &byte) in (offset..ROOM).zip(bytes) {
            let address = TABLE.saturating_add(place.saturating_cast());
            // SAFETY: the address is in the RAM for the firmware.
            unsafe { with_exposed_provenance_mut::<u8>(address).write_volatile(byte) }
        }
    }
}

/// Start the firmware in the RAM.
fn jump(core: &Peripherals) -> ! {
    // SAFETY: the RAM begins with the table of the firmware.
    unsafe { core.SCB.vtor.write(MEMORY) }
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
    let Parts { checker, clock, core, flash, link, mut watchdog } = Parts::new(peripherals);
    watchdog.start();
    let front = Front { clock, link };
    let mut loader = Loader::new(Hardware { board: front, checksum: checker, flash, memory: Room }, cause());
    while loader.pass() == Next::Again {
        watchdog.feed();
    }
    watchdog.feed();
    let hardware = loader.release();
    release((hardware.checksum, hardware.flash, hardware.board.link));
    jump(&core)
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

/// Handle a panic.
#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! { stop() }
