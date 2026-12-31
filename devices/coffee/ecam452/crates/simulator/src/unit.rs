//! Brew unit with its motor, encoder and switches.

/// Edges above home up to which the home switch is closed.
const HOME: i64 = 2_000;
/// Distance in thousandths of an edge in which the coffee gives way.
const PLAY: i64 = 8_000;
/// Gain and loss of speed in each ms, in thousandths of an edge per second.
const PULL: i64 = 400;

/// Way of a relay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// Towards home.
    Down,
    /// Upwards.
    Up,
}

/// Brew unit. Positions are in thousandths of an encoder edge above home.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Unit {
    /// Thickness of the coffee.
    cake:       i64,
    /// Position of the pistons without coffee.
    empty:      i64,
    /// Highest speed in edges per second.
    fastest:    i64,
    /// Whether the coffee was pressed since the last visit at home.
    is_pressed: bool,
    /// Position.
    position:   i64,
    /// Speed in thousandths of an edge per second, upwards.
    speed:      i64,
}

impl Unit {
    /// Add ground coffee in thousandths of an edge.
    pub const fn add(&mut self, thickness: i64) { self.cake = self.cake.saturating_add(thickness); }

    /// Get the level of the encoder.
    pub const fn encoder(&self) -> bool { self.position.wrapping_div(1_000) & 1 != 0 }

    /// Whether the home switch is closed.
    pub const fn is_home(&self) -> bool { self.position <= HOME }

    /// Whether the upper switch reports pressure.
    pub const fn is_pressed(&self) -> bool { self.position >= self.resistance() }

    /// Create a unit at `position` with `fastest` edges per second.
    pub fn new(position: u16, empty: u16, fastest: u16) -> Self {
        Self {
            cake:       0,
            empty:      i64::from(empty).saturating_mul(1_000),
            fastest:    fastest.into(),
            is_pressed: false,
            position:   i64::from(position).saturating_mul(1_000),
            speed:      0,
        }
    }

    /// Get the position from which the coffee resists.
    const fn resistance(&self) -> i64 { self.empty.saturating_sub(self.cake) }

    /// Advance by 1 ms with the motor pulling in a `way`. A blocked unit
    /// stays where it is.
    pub fn step(&mut self, way: Option<Way>, is_blocked: bool) {
        let target = match way {
            Some(Way::Down) => 0_i64.saturating_sub(self.fastest),
            Some(Way::Up) => self.fastest,
            None => 0,
        }
        .saturating_mul(1_000);
        self.speed = if self.speed < target {
            self.speed.saturating_add(PULL).min(target)
        } else {
            self.speed.saturating_sub(PULL).max(target)
        };
        if is_blocked {
            self.speed = 0;
        }
        let end = self.resistance().saturating_add(PLAY);
        let wanted = self.position.saturating_add(self.speed.wrapping_div(1_000));
        let next = wanted.min(end.max(self.position)).max(0);
        if next != wanted {
            self.speed = 0;
        }
        self.position = next;
        if self.is_pressed() {
            self.is_pressed = true;
        }
        if self.is_home() && self.is_pressed {
            self.is_pressed = false;
            self.cake = 0;
        }
    }
}
