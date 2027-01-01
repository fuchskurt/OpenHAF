//! Loop and start.
#![expect(unsafe_code, reason = "a handler of a fault is unsafe")]

use crate::{
    page::{Content, Page},
    panel,
    picture::Picture,
    touch::{Event, Key, Touch},
};
use core::panic::PanicInfo;
use cortex_m::{Peripherals, asm, peripheral::SCB};
use cortex_m_rt::{ExceptionFrame, entry, exception};
use ecam_display::{
    exchange::{Message, Pace, Program, Sender, Tempo, User},
    firmware::Resident,
    loader::Light,
    permission::{Permission, Press},
};
use ecam_model::time::Millis;
use ecam452_display_chip::{parts::Parts, pins};

/// Version of the firmware.
const VERSION: [u8; 3] = [
    number(env!("CARGO_PKG_VERSION_MAJOR")),
    number(env!("CARGO_PKG_VERSION_MINOR")),
    number(env!("CARGO_PKG_VERSION_PATCH")),
];

/// Messages with the power board.
struct Talk {
    /// Answer for the next exchange.
    answer:     Message,
    /// Times of the exchanges.
    pace:       Pace,
    /// Permission for remote control.
    permission: Permission,
    /// What the firmware owes to its loader.
    resident:   Resident,
}

impl Talk {
    /// Exchange a block, and answer its request. The answer to the last one
    /// goes before an own request.
    fn exchange(&mut self, parts: &mut Parts, begin: Millis, user: User) {
        let sender = Sender { program: Program::Firmware, user };
        let message = if self.answer.kind() == 0 { self.permission.request() } else { None }.unwrap_or(self.answer);
        let block = message.to_block(sender, &mut parts.checker);
        self.answer = Message::NONE;
        let answer = parts.link.exchange(&block);
        let end = parts.clock.now();
        if let Some((_, received)) = answer.and_then(|own| Message::read(&own, &mut parts.checker)) {
            self.answer = self.resident.receive(end, &received).unwrap_or(Message::NONE);
            self.permission.receive(&received);
            self.pace.plan(begin, end, Tempo::Calm);
        } else {
            self.pace.miss(end);
        }
    }
}

/// Get the lights for a key.
fn lights(key: Option<Key>) -> [Light; 4] {
    [Key::ToGo, Key::Cold, Key::Hot, Key::Favourites].map(|own| if key == Some(own) { Light::Lit } else { Light::Dark })
}

/// Show the state, and exchange blocks with the power board.
#[entry]
fn main() -> ! {
    let Some(core) = Peripherals::take() else { stop() };
    let mut parts = Parts::new(core);
    parts.watchdog.feed();
    let mut page = Page::new(Picture::new());
    panel::start(parts.timer, &mut parts.watchdog);
    let mut touch = Touch::new(parts.timer);
    let mut key = None;
    let mut talk = Talk {
        answer:     Message::NONE,
        pace:       Pace::new(parts.clock.now()),
        permission: Permission::default(),
        resident:   Resident::new(VERSION),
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
        talk.permission.follow(now, if key == Some(Key::Favourites) { Press::Held } else { Press::Free });
        if talk.resident.is_restarting(now) {
            SCB::sys_reset();
        }
        page.show(Content { is_linked: talk.resident.is_linked(now), key, permission: talk.permission });
    }
}

/// Get the number of a version.
const fn number(text: &str) -> u8 {
    let number = u8::from_str_radix(text, 10);
    assert!(number.is_ok(), "a byte has each number of the version");
    if let Ok(value) = number { value } else { 0 }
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
