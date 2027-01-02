//! Values of a desk.

use crate::{budget, guard, hall::Windows, obstacle, pace::Pacing};
use deskshift_model::{
    command::Direction,
    legs::Legs,
    time::Span,
    units::{Duty, Gauge, Height, Level, Milliamperes, Millivolts, Speed, Steps, Temperature, Thermistor},
};

/// Positions between which the desk moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Travel {
    /// Highest position.
    pub highest: Steps,
    /// Lowest position.
    pub lowest:  Steps,
}

impl Travel {
    /// Get the end of the travel in `direction`.
    #[inline]
    #[must_use = "the end is only read"]
    pub const fn end(self, direction: Direction) -> Steps {
        match direction {
            Direction::Down => self.lowest,
            Direction::Up => self.highest,
        }
    }
}

/// Relation of positions and heights.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scale {
    /// Height at the reference.
    pub reference: Height,
    /// Steps of 10 mm.
    pub steps:     i32,
}

impl Scale {
    /// Get the height of both legs, the mean of their positions.
    #[inline]
    #[must_use = "the height is only computed"]
    pub const fn height(self, positions: Legs<Steps>) -> Height {
        let sum = positions.one.get().saturating_add(positions.two.get());
        // Tenths of a millimetre for twice the steps, rounded.
        let double = self.steps.saturating_mul(2);
        let above = sum.saturating_mul(100).saturating_add(self.steps).checked_div_euclid(double);
        let base: i32 = self.reference.get().saturating_cast();
        Height::from_tenths(base.saturating_add(if let Some(known) = above { known } else { 0 }).saturating_cast())
    }

    /// Get the position of a `height`, rounded.
    #[inline]
    #[must_use = "the position is only computed"]
    pub const fn position(self, height: Height) -> Steps {
        let above = height.get().saturating_cast::<i32>().saturating_sub(self.reference.get().saturating_cast());
        Steps::new(above.saturating_mul(self.steps).saturating_add(50).div_euclid(100))
    }
}

/// Highest duties of a motor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Duties {
    /// Highest duty during the search for the reference.
    pub homing: Duty,
    /// Highest duty.
    pub most:   Duty,
    /// Time after the start with the duty `start`.
    pub soft:   Span,
    /// Highest duty during `soft`.
    pub start:  Duty,
}

/// Values at which the desk speeds up no more or gets slower.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reserve {
    /// Sum of both currents that counts together with a dip of the supply.
    pub combined: Level,
    /// Current of a motor, for a slow rise and for less speed, while it speeds
    /// up.
    pub current:  [Level; 2],
    /// Dip of the supply, for a slow rise and for less speed, while it speeds
    /// up.
    pub dip:      [Level; 2],
    /// Duty for no more speed during `early`, and for less speed.
    pub duty:     [Duty; 2],
    /// Time after the start in which the first duty counts.
    pub early:    Span,
    /// Current that a motor may take for long, for no more speed.
    pub rated:    Level,
    /// Dip of the supply for less speed at full speed.
    pub steady:   Level,
}

/// Values of the search for the reference.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Homing {
    /// Current of a motor at the end of its leg.
    pub current: Level,
    /// Share of the idle supply in percent at which it dips.
    pub dip:     u8,
    /// Current from which the duty rises no more.
    pub freeze:  Level,
    /// Current of a motor at the end of its leg while the supply dips.
    pub gentle:  Level,
    /// Steps that show that the sensors of a leg work.
    pub proof:   u32,
    /// Way up at the beginning, which shows that the sensors work.
    pub rise:    u32,
    /// Rest at the end of the legs.
    pub settle:  Span,
    /// Speed.
    pub speed:   Speed,
    /// Longest time of a part.
    pub time:    Span,
}

/// Values of the supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Supply {
    /// Reading from which the supply is good again.
    pub good:   Level,
    /// Reading before the first one at rest.
    pub idle:   Level,
    /// Reading below which the motors stop.
    pub lowest: Level,
    /// Time after the start in which a dip does not count.
    pub onset:  Span,
    /// Time at rest after which the desk lifts again.
    pub rest:   Span,
}

/// Relations of the readings to physical quantities.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gauges {
    /// Milliamperes of a motor.
    pub current:     Gauge,
    /// Millivolts of the supply.
    pub supply:      Gauge,
    /// Temperature of the power stage.
    pub temperature: Thermistor,
}

impl Gauges {
    /// Get the currents of both motors.
    #[inline]
    #[must_use = "the currents are only computed"]
    pub fn milliamperes(&self, levels: Legs<Level>) -> Legs<Milliamperes> {
        levels.map(|level| Milliamperes::new(self.current.value(level)))
    }

    /// Get the voltage of the supply.
    #[inline]
    #[must_use = "the voltage is only computed"]
    pub const fn millivolts(&self, level: Level) -> Millivolts { Millivolts::new(self.supply.value(level)) }
}

/// Values of a desk, from its datasheets, measured at it or those of its
/// original controller.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Profile {
    /// Way in steps that the desk backs off from an obstacle.
    pub back_off: u32,
    /// Limits of the time of the motors.
    pub budget:   budget::Limits,
    /// Highest duties.
    pub duties:   Duties,
    /// Relations of the readings to physical quantities.
    pub gauges:   Gauges,
    /// Limits of the guard.
    pub guard:    guard::Limits,
    /// Voltages of the Hall sensors.
    pub hall:     Windows,
    /// Temperatures of the power stage: from the first one on the desk does not
    /// lift until the second one is reached.
    pub heat:     [Temperature; 2],
    /// Search for the reference.
    pub homing:   Homing,
    /// Limits of the obstacle detection.
    pub obstacle: obstacle::Limits,
    /// Speeds.
    pub pacing:   Pacing,
    /// Rest before the motors start again.
    pub pause:    Span,
    /// Reserves of motors and supply.
    pub reserve:  Reserve,
    /// Rest before the desk backs off.
    pub retreat:  Span,
    /// Relation of positions and heights.
    pub scale:    Scale,
    /// Share of the full speed in percent for motors that have worked long.
    pub slow:     u8,
    /// Supply.
    pub supply:   Supply,
    /// Travel.
    pub travel:   Travel,
}

#[cfg(test)]
mod tests {
    use super::Scale;
    use deskshift_model::{
        legs::Legs,
        units::{Height, Steps},
    };

    #[test]
    fn heights_and_positions_agree() {
        let scale = Scale { reference: Height::from_millimetres(613), steps: 156 };
        for (steps, tenths) in [(0_i32, 6_130), (109_i32, 6_200), (10_093_i32, 12_600)] {
            assert_eq!(scale.height(Legs::both(Steps::new(steps))), Height::from_tenths(tenths), "{steps} steps");
            assert_eq!(scale.position(Height::from_tenths(tenths)), Steps::new(steps), "{tenths} tenths");
        }
        for steps in 0_i32..10_200_i32 {
            let position = scale.position(scale.height(Legs::both(Steps::new(steps))));
            assert!(position.apart(Steps::new(steps)) <= 1, "{steps} steps and back");
        }
        assert_eq!(
            scale.height(Legs { one: Steps::new(0), two: Steps::new(312) }),
            Height::from_tenths(6_230),
            "the mean"
        );
        assert_eq!(scale.height(Legs::both(Steps::new(-156))), Height::from_tenths(6_030), "below the reference");
    }
}
