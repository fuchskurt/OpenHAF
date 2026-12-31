//! Position of a leg from the voltage of its two Hall sensors.

use deskshift_model::{
    command::Direction,
    units::{Level, Steps},
};

/// Equal readings in a row that make a state. They span 0.28 ms.
const EQUAL: u8 = 4;

/// Voltages of the four states in the order of a leg that moves up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Windows(pub [Window; 4]);

/// Voltages of a state, both ends included.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Window {
    /// Lowest voltage.
    pub from: Level,
    /// Highest voltage.
    pub to:   Level,
}

/// State of both sensors, 0 to 3 in the order of a leg that moves up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Phase(u8);

impl Windows {
    /// Get the state with this `level`, `None` between the states.
    fn phase(&self, level: Level) -> Option<Phase> {
        let known = self.0.iter().position(|window| window.from <= level && level <= window.to)?;
        Some(Phase(known.saturating_cast()))
    }
}

/// Counter of the steps of a leg.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Counter {
    /// Frames in a row without a state.
    blind:     u16,
    /// State that is not yet sure, and its number of readings.
    next:      Option<(Phase, u8)>,
    /// Position.
    position:  Steps,
    /// Jumps of two states, after which the position is wrong.
    skips:     u8,
    /// Accepted state, `None` until the first one.
    state:     Option<Phase>,
    /// Steps since the start, which [`Self::set`] does not change.
    travelled: Steps,
}

impl Counter {
    /// Get the frames in a row without a state.
    #[inline]
    #[must_use = "the count is only read"]
    pub const fn blind(&self) -> u16 { self.blind }

    /// Take a frame of `levels` of one leg.
    #[inline]
    pub fn count<L>(&mut self, windows: &Windows, levels: L)
    where
        L: Iterator<Item = Level>,
    {
        let mut is_blind = true;
        // A reading between two states tells nothing.
        for phase in levels.filter_map(|level| windows.phase(level)) {
            is_blind = false;
            let count = match self.next {
                Some((known, count)) if known == phase => count.saturating_add(1),
                Some(_) | None => 1,
            };
            self.next = Some((phase, count));
            if count >= EQUAL {
                self.enter(phase);
            }
        }
        if is_blind {
            self.blind = self.blind.saturating_add(1);
            self.next = None;
        } else {
            self.blind = 0;
        }
    }

    /// Accept a state.
    const fn enter(&mut self, phase: Phase) {
        let Some(Phase(before)) = self.state.replace(phase) else { return };
        let direction = match phase.0.wrapping_sub(before) & 3 {
            1 => Direction::Up,
            2 => return self.skips = self.skips.saturating_add(1),
            3 => Direction::Down,
            _ => return,
        };
        self.position = self.position.onward(direction, 1);
        self.travelled = self.travelled.onward(direction, 1);
    }

    /// Whether the sensors have a state.
    #[inline]
    #[must_use = "the state is only read"]
    pub const fn is_ready(&self) -> bool { self.state.is_some() }

    /// Forget the state but not the position, before the sensors are off.
    #[inline]
    pub const fn pause(&mut self) {
        self.blind = 0;
        self.next = None;
        self.state = None;
    }

    /// Get the position.
    #[inline]
    #[must_use = "the position is only read"]
    pub const fn position(&self) -> Steps { self.position }

    /// Set the position, which clears the jumps.
    #[inline]
    pub const fn set(&mut self, position: Steps) {
        self.position = position;
        self.skips = 0;
    }

    /// Get the jumps of two states since the position was set.
    #[inline]
    #[must_use = "the count is only read"]
    pub const fn skips(&self) -> u8 { self.skips }

    /// Get the steps since the start, whatever the position was set to.
    #[inline]
    #[must_use = "the count is only read"]
    pub const fn travelled(&self) -> Steps { self.travelled }
}

#[cfg(test)] mod tests;
