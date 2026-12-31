//! Leg with its motor, its Hall sensors and what is in its way.

use deskshift_model::{
    command::Direction,
    units::{Duty, Level},
};

/// Parts of a step in the position.
const PARTS: i64 = 1_000_000;

/// Quarter of a step in the position.
const QUARTER: i64 = 250_000;

/// Speed of a free motor at full duty in steps per second.
const FREE: i64 = 800;

/// Highest position of the mechanics in steps above its lower end.
const TOP: i64 = 10_300;

/// Voltages of the states with 8 bits.
const VOLTAGES: [u8; 4] = [206, 250, 175, 116];

/// Defect of a leg.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Defect {
    /// The motor turns the other way.
    Crossed,
    /// The Hall sensors have one voltage, with 8 bits.
    Hall(u8),
    /// The leg does not move.
    Jammed,
    /// None.
    #[default]
    None,
    /// The motor runs at full speed whatever its duty is.
    Runaway,
    /// The motor takes this current.
    Short(Level),
    /// The line of the duty is open: the motor runs at this speed while the
    /// enable line is high.
    Stuck(i64),
}

/// Simulated leg.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Leg {
    /// Current of the motor.
    current:  i64,
    /// Defect.
    defect:   Defect,
    /// Load in steps per second by which it slows a lifting motor.
    load:     i64,
    /// Position of an obstacle and the direction in which it is in the way.
    obstacle: Option<(i64, Direction)>,
    /// Position in parts of a step above the lower end.
    position: i64,
    /// Speed in thousandths of a step per second, positive upwards.
    speed:    i64,
}

impl Leg {
    /// Put an obstacle at a position in the way of a direction.
    #[inline]
    pub const fn block(&mut self, place: i64, direction: Direction) { self.obstacle = Some((place, direction)); }

    /// Give the leg a `defect`.
    #[inline]
    pub const fn break_down(&mut self, defect: Defect) { self.defect = defect; }

    /// Get the current of the motor.
    #[inline]
    #[must_use = "the current is only read"]
    pub fn current(&self) -> Level {
        match self.defect {
            Defect::Short(level) => level,
            Defect::Crossed | Defect::Hall(_) | Defect::Jammed | Defect::None | Defect::Runaway | Defect::Stuck(_) => {
                Level::new(self.current.clamp(0, 4_095).saturating_cast())
            },
        }
    }

    /// Get the voltage of the Hall sensors.
    #[inline]
    #[must_use = "the voltage is only read"]
    pub fn hall(&self) -> Level {
        if let Defect::Hall(byte) = self.defect {
            return Level::from_byte(byte);
        }
        let state: usize = self.steps().rem_euclid(4).saturating_cast();
        Level::from_byte(VOLTAGES.get(state).copied().unwrap_or(0))
    }

    /// Put a load on the leg.
    #[inline]
    pub const fn load(&mut self, load: i64) { self.load = load; }

    /// Create a leg at a position in steps.
    #[inline]
    #[must_use = "the leg is only made"]
    pub const fn new(position: i64) -> Self {
        Self {
            current:  0,
            defect:   Defect::None,
            load:     120,
            obstacle: None,
            position: position.saturating_mul(PARTS),
            speed:    0,
        }
    }

    /// Get the force against the obstacle in units of the obstacle sensors.
    #[inline]
    #[must_use = "the force is only read"]
    pub fn pressure(&self) -> i64 {
        let Some((place, direction)) = self.obstacle else { return 0 };
        let depth = self.position.saturating_sub(place.saturating_mul(PARTS)).wrapping_div(QUARTER);
        match direction {
            Direction::Down => depth.min(0),
            Direction::Up => depth.max(0),
        }
        .saturating_mul(20)
    }

    /// Run for `micros` with this duty.
    #[inline]
    pub fn run(&mut self, micros: i64, drive: Option<(Direction, Duty)>) {
        let (sign, duty) = drive.map_or((0_i64, 0_i64), |(direction, duty)| {
            let share = i64::from(duty.get()).saturating_mul(FREE).checked_div(Duty::FULL.get().into()).unwrap_or(0);
            (if direction == Direction::Up { 1 } else { -1 }, share)
        });
        let is_on = duty > 0 || matches!(self.defect, Defect::Stuck(_)) && drive.is_some();
        let force = match self.defect {
            Defect::Runaway if is_on => FREE.saturating_mul(3).saturating_div(2),
            Defect::Crossed => duty.saturating_neg(),
            Defect::Stuck(speed) => speed,
            Defect::Hall(_) | Defect::Jammed | Defect::None | Defect::Runaway | Defect::Short(_) => duty,
        };
        // A spindle holds its load without a motor.
        let wanted = if is_on { sign.saturating_mul(force).saturating_sub(self.load) } else { 0 };
        let mut target = if is_on && wanted.signum() != sign && self.defect != Defect::Crossed { 0 } else { wanted };
        let steps = self.position.saturating_div(PARTS);
        let is_blocked = self.defect == Defect::Jammed || steps <= 0 && target < 0 || steps >= TOP && target > 0;
        if is_blocked {
            target = 0;
        }
        let pressure = self.pressure();
        let push = pressure.saturating_abs().saturating_mul(2);
        if pressure.signum() == target.signum() {
            target = target.signum().saturating_mul(target.saturating_abs().saturating_sub(push).max(0));
        }
        // The speed follows within about 40 ms, at an end at once.
        let goal = target.saturating_mul(1_000);
        let change = goal.saturating_sub(self.speed).saturating_mul(micros).saturating_div(40_000);
        self.speed = if is_blocked { 0 } else { self.speed.saturating_add(change) };
        if target == 0 && self.speed.saturating_abs() < 10_000 {
            self.speed = 0;
        }
        self.position = self.position.saturating_add(self.speed.saturating_mul(micros).saturating_div(1_000)).max(0);
        let slip = duty.saturating_sub(self.speed.saturating_abs().saturating_div(1_000)).max(0);
        self.current = if is_on { slip.saturating_mul(5).saturating_add(300) } else { 0 };
    }

    /// Get the position in steps above the lower end.
    #[inline]
    #[must_use = "the position is only read"]
    pub const fn steps(&self) -> i64 { self.position.div_euclid(PARTS) }
}
