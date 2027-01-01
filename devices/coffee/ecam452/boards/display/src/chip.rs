//! Loop and start.
#![expect(unsafe_code, reason = "it reads its own program")]

use crate::{
    page::{Content, Page},
    panel,
    picture::Picture,
    touch::{Event, Key, Touch},
};
use core::{panic::PanicInfo, ptr::with_exposed_provenance, slice};
use cortex_m::{Peripherals, asm, peripheral::SCB};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam_display::{
    exchange::{Message, Pace, Program, Sender, Tempo, User},
    firmware::{Duty, Resident},
    flash::{Fault, Flash as _},
    loader::{Light, Lights},
    place::{self, Look, MEMORY, State},
    time::{Clock as _, Moment, Span},
    update::Standing,
};
use ecam452_display_chip::{
    parts::{Parts, forget_cause},
    pins,
};

/// Version of the firmware.
const VERSION: [u8; 3] = [
    number(env!("CARGO_PKG_VERSION_MAJOR")),
    number(env!("CARGO_PKG_VERSION_MINOR")),
    number(env!("CARGO_PKG_VERSION_PATCH")),
];

/// Bytes of the RAM for the program, see `memory.x`.
const ROOM: usize = 0xB_5000;

/// Time after which a confirmation that failed is tried again.
const RETRY: Span = Span::millis(1_000);

/// Messages with the power board.
struct Talk {
    /// Answer for the next exchange.
    answer:   Message,
    /// Times of the exchanges.
    pace:     Pace,
    /// What the firmware owes to its loader.
    resident: Resident,
}

impl Talk {
    /// Exchange a block, and answer its request.
    fn exchange(&mut self, parts: &mut Parts, begin: Moment, user: User) {
        let sender = Sender { program: Program::Firmware, user };
        let block = self.answer.to_block(sender, &mut parts.checker);
        self.answer = Message::NONE;
        let answer = parts.link.exchange(&block);
        let end = parts.clock.now();
        if let Some((_, message)) = answer.and_then(|own| Message::read(&own, &mut parts.checker)) {
            self.answer = self.resident.receive(end, &message).unwrap_or(Message::NONE);
            self.pace.plan(begin, end, Tempo::Calm);
        } else {
            self.pace.miss(end);
        }
    }
}

/// Confirm the firmware, and get the state of the place.
fn confirm(parts: &mut Parts) -> Result<State, Fault> {
    if place::confirm(&mut parts.flash, &mut parts.clock)? { look(parts) } else { Err(Fault) }
}

/// Get the lights for a key.
fn lights(key: Option<Key>) -> Lights {
    [Key::ToGo, Key::Cold, Key::Hot, Key::Favourites].map(|own| if key == Some(own) { Light::Lit } else { Light::Dark })
}

/// Read the place.
fn look(parts: &mut Parts) -> Result<State, Fault> {
    let mut look = Look::new();
    loop {
        parts.watchdog.feed();
        if let Some(state) = look.step(&mut parts.flash, &mut parts.checker)? {
            return Ok(state);
        }
    }
}

/// Show the state, and exchange blocks with the power board.
#[entry]
fn main() -> ! {
    let Some(core) = Peripherals::take() else { stop() };
    let mut parts = Parts::new(core);
    parts.watchdog.feed();
    forget_cause();
    let state = open(&mut parts).unwrap_or_default();
    let is_own = place::runs(state, program(), &mut parts.checker);
    let mut page = Page::new(Picture::new());
    panel::start(&mut parts.clock, &mut parts.watchdog);
    let mut touch = Touch::new(parts.clock);
    let mut key = None;
    let mut retry = parts.clock.now();
    let mut talk = Talk {
        answer:   Message::NONE,
        pace:     Pace::new(retry),
        resident: Resident::new(VERSION, Standing::from(state)),
    };
    loop {
        parts.watchdog.feed();
        let now = parts.clock.now();
        if talk.pace.is_due(now) {
            talk.exchange(&mut parts, now, if key.is_some() { User::Active } else { User::Away });
        }
        if let Some(event) = touch.as_mut().and_then(Touch::read) {
            key = match event {
                Event::Released => None,
                Event::Touched(touched) => Some(touched),
            };
            pins::show(lights(key));
        }
        match talk.resident.duty(now) {
            Some(Duty::Restart) => SCB::sys_reset(),
            Some(Duty::Confirm) if retry.is_reached(now) => {
                // Another firmware in the place is not confirmed.
                if let Some(Ok(after)) = is_own.then(|| confirm(&mut parts)) {
                    talk.resident.confirm(after.into());
                } else {
                    let _state = open(&mut parts);
                    retry = parts.clock.now().after(RETRY);
                }
            },
            Some(Duty::Confirm) | None => {},
        }
        page.show(Content { is_linked: talk.resident.is_linked(), is_own, key, standing: talk.resident.standing() });
    }
}

/// Get the number of a version.
const fn number(text: &str) -> u8 {
    let number = u8::from_str_radix(text, 10);
    assert!(number.is_ok(), "a byte has each number of the version");
    if let Ok(value) = number { value } else { 0 }
}

/// Set the flash up, and read the place.
fn open(parts: &mut Parts) -> Result<State, Fault> {
    parts.watchdog.feed();
    parts.flash.open()?;
    look(parts)
}

/// Get the program as the loader has copied it.
const fn program() -> &'static [u8] {
    // SAFETY: this part of the RAM has the program, which nothing changes.
    unsafe { slice::from_raw_parts(with_exposed_provenance(MEMORY.saturating_cast()), ROOM) }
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
