//! What the tasks share.

use crate::board::shelf::Shelf;
use core::{
    cell::{Cell, RefCell},
    sync::atomic::AtomicBool,
};
use cortex_m::peripheral::SCB;
use ecam_model::time::Millis;
use ecam_screen::{
    action::Key,
    client::{Client, Vitals},
    input::touch::Event,
    tone::Sound,
};
use ecam_talk::desk::Desk;
use ecam452_display_chip::mark;
use embassy_sync::{
    blocking_mutex::raw::{CriticalSectionRawMutex, NoopRawMutex},
    channel::Channel,
    mutex::Mutex,
    signal::Signal,
};
use embassy_time::Instant;

/// Touches that wait for the screen.
const TOUCHES: usize = 16;

/// Light of the display and of the keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Glow {
    /// Key whose light is on.
    pub key:     Option<Key>,
    /// Brightness of the display in percent.
    pub percent: u8,
}

/// What the touch panel tells. Its task interrupts all others.
pub struct Hand {
    /// Whether somebody touches the display.
    pub is_active: AtomicBool,
    /// Whether a touch has begun that the screen has not seen. It gives the
    /// picture up that it draws.
    pub is_new:    AtomicBool,
    /// Whether the panel works, as soon as that is known.
    pub panel:     Signal<CriticalSectionRawMutex, bool>,
    /// Touches of the display and of the keys.
    pub touches:   Channel<CriticalSectionRawMutex, Event, TOUCHES>,
}

impl Hand {
    /// Create it without a touch.
    pub const fn new() -> Self {
        Self {
            is_active: AtomicBool::new(false),
            is_new:    AtomicBool::new(false),
            panel:     Signal::new(),
            touches:   Channel::new(),
        }
    }
}

/// Passes of the tasks that must not stand still.
pub struct Rounds {
    /// Passes of the link.
    pub link:   Cell<u32>,
    /// Passes of the screen.
    pub screen: Cell<u32>,
}

/// What the tasks share. All but that of the touch panel run in one executor.
pub struct Wires {
    /// Something has come from the power board.
    pub changed: Signal<NoopRawMutex, ()>,
    /// Talk with the power board.
    pub client:  RefCell<Client>,
    /// Requests for the sectors of the pictures.
    pub desk:    RefCell<Desk>,
    /// Light to make.
    pub glow:    Signal<NoopRawMutex, Glow>,
    /// Touches.
    pub hand:    &'static Hand,
    /// Passes of the tasks.
    pub rounds:  Rounds,
    /// External flash.
    pub shelf:   Mutex<NoopRawMutex, Shelf>,
    /// Tone to make.
    pub tone:    Signal<NoopRawMutex, Sound>,
    /// What the board knows of itself.
    pub vitals:  Cell<Vitals>,
    /// There is something to do for the external flash.
    pub work:    Signal<NoopRawMutex, ()>,
}

impl Wires {
    /// Create them for a program with this `version`.
    pub const fn new(version: [u8; 3], shelf: Shelf, vitals: Vitals, hand: &'static Hand) -> Self {
        let mut client = Client::new(version);
        client.tell(vitals);
        Self {
            changed: Signal::new(),
            client: RefCell::new(client),
            desk: RefCell::new(Desk::new()),
            glow: Signal::new(),
            hand,
            rounds: Rounds { link: Cell::new(0), screen: Cell::new(0) },
            shelf: Mutex::new(shelf),
            tone: Signal::new(),
            vitals: Cell::new(vitals),
            work: Signal::new(),
        }
    }
}

/// Count a pass.
pub fn count(rounds: &Cell<u32>) { rounds.set(rounds.get().wrapping_add(1)); }

/// Get the time since the start.
pub fn now() -> Millis { Millis::new(Instant::now().as_millis()) }

/// Reset the chip for another program. It begins as with a new supply.
pub fn restart() -> ! {
    mark::erase();
    SCB::sys_reset()
}
