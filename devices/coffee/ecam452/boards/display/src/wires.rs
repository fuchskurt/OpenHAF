//! What the tasks share.

use core::cell::{Cell, RefCell};
use ecam_display::exchange::User;
use ecam_model::time::Millis;
use ecam_screen::{action::Key, client::Client, screen::Tone, touch::Event};
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, channel::Channel, signal::Signal};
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

/// Passes of the tasks that must not stand still.
pub struct Rounds {
    /// Passes of the link.
    pub link:   Cell<u32>,
    /// Passes of the screen.
    pub screen: Cell<u32>,
}

/// What the tasks share. They run in one executor.
pub struct Wires {
    /// Something has come from the power board.
    pub changed: Signal<NoopRawMutex, ()>,
    /// Talk with the power board.
    pub client:  RefCell<Client>,
    /// Light to make.
    pub glow:    Signal<NoopRawMutex, Glow>,
    /// Passes of the tasks.
    pub rounds:  Rounds,
    /// Tone to make.
    pub tone:    Signal<NoopRawMutex, Tone>,
    /// Touches of the display and of the keys.
    pub touches: Channel<NoopRawMutex, Event, TOUCHES>,
    /// Whether somebody touches the display.
    pub user:    Cell<User>,
}

impl Wires {
    /// Create them for a firmware with this `version`.
    pub const fn new(version: [u8; 3]) -> Self {
        Self {
            changed: Signal::new(),
            client:  RefCell::new(Client::new(version)),
            glow:    Signal::new(),
            rounds:  Rounds { link: Cell::new(0), screen: Cell::new(0) },
            tone:    Signal::new(),
            touches: Channel::new(),
            user:    Cell::new(User::Away),
        }
    }
}

/// Count a pass.
pub fn count(rounds: &Cell<u32>) { rounds.set(rounds.get().wrapping_add(1)); }

/// Get the time since the start.
pub fn now() -> Millis { Millis::new(Instant::now().as_millis()) }
