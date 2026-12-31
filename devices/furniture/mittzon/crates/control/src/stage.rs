//! Order in which the outputs of the motors change.
//!
//! An input of the power stage is active while its line is high, also at rest:
//! there only the enable lines keep the motors off. So a line is low before its
//! enable line rises, and the enable lines are low before it is released.

use deskshift_model::{
    command::Direction,
    legs::Legs,
    time::{Moment, Span},
    units::Duty,
};

/// Time between two changes, at least two clocks of 1 ms in the original.
const GAP: Span = Span::from_millis(2);

/// State of the outputs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Output {
    /// Both enable lines low, all inputs low.
    Clear,
    /// One enable line high, its inputs with these duties, the others low.
    Drive(Direction, Legs<Duty>),
    /// Both enable lines low, all inputs released.
    #[default]
    Rest,
}

impl Output {
    /// Get the direction in which a motor has a duty.
    #[inline]
    #[must_use = "the output is only read"]
    pub fn driven(&self) -> Option<Direction> {
        match *self {
            Self::Drive(direction, duties) if duties != Legs::both(Duty::OFF) => Some(direction),
            Self::Clear | Self::Drive(..) | Self::Rest => None,
        }
    }
}

/// Sequence of the outputs.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Stage {
    /// Time of the last change of a step.
    changed: Moment,
    /// Outputs.
    output:  Output,
}

impl Stage {
    /// Turn the motors off at once.
    #[inline]
    pub const fn cut(&mut self, now: Moment) -> Output {
        if !matches!(self.output, Output::Rest) {
            self.output = Output::Clear;
            self.changed = now;
        }
        self.output
    }

    /// Whether the motors are off and the outputs at rest.
    #[inline]
    #[must_use = "the outputs are only read"]
    pub const fn is_resting(&self) -> bool { matches!(self.output, Output::Rest) }

    /// Get the next outputs for the `wanted` direction and duties.
    #[inline]
    #[must_use = "the motors need the outputs"]
    pub fn step(&mut self, now: Moment, wanted: Option<(Direction, Legs<Duty>)>) -> Output {
        let is_due = now.since(self.changed) >= GAP;
        let off = Legs::both(Duty::OFF);
        let next = match (self.output, wanted) {
            (Output::Rest, None) => Output::Rest,
            (Output::Clear, Some((direction, _))) if is_due => Output::Drive(direction, off),
            (Output::Clear, None) if is_due => Output::Rest,
            (Output::Clear, _) | (Output::Rest, Some(_)) => Output::Clear,
            (Output::Drive(direction, duties), Some((way, next))) if way == direction => {
                // The first duty follows the enable line.
                if duties != off || is_due { Output::Drive(direction, next) } else { self.output }
            },
            (Output::Drive(direction, duties), _) if duties != off => Output::Drive(direction, off),
            (Output::Drive(..), _) if is_due => Output::Clear,
            (Output::Drive(..), _) => self.output,
        };
        let is_step = match (self.output, next) {
            (Output::Drive(_, before), Output::Drive(_, after)) => after == off && before != off,
            (before, after) => before != after,
        };
        if is_step {
            self.changed = now;
        }
        self.output = next;
        next
    }
}

#[cfg(test)]
mod tests {
    use super::{Output, Stage};
    use deskshift_model::{
        command::Direction,
        legs::Legs,
        time::{Moment, Span},
        units::Duty,
    };

    /// Both motors off.
    const OFF: Legs<Duty> = Legs::both(Duty::OFF);
    /// Both motors on.
    const ON: Legs<Duty> = Legs::both(Duty::new(500));

    /// Run for 20 ms in steps of 0.5 ms, and get each output with its duration
    /// in µs.
    fn run(stage: &mut Stage, from: Moment, wanted: Option<(Direction, Legs<Duty>)>) -> [Option<(Output, u32)>; 6] {
        let mut seen: [Option<(Output, u32)>; 6] = [None; 6];
        let mut index = 0_usize;
        for count in 0_u32..40 {
            let output = stage.step(from.after(Span::from_micros(count.strict_mul(500))), wanted);
            if let Some(&mut Some((ref last, ref mut time))) = seen.get_mut(index) {
                if *last == output {
                    *time = time.strict_add(500);
                    continue;
                }
                index = index.strict_add(1);
            }
            if let Some(place) = seen.get_mut(index) {
                *place = Some((output, 500));
            }
        }
        seen
    }

    #[test]
    fn each_line_changes_in_its_order() {
        let mut stage = Stage::default();
        let up = Some((Direction::Up, ON));
        assert_eq!(
            run(&mut stage, Moment::new(1_000_000), up),
            [
                Some((Output::Clear, 2_000)),
                Some((Output::Drive(Direction::Up, OFF), 2_000)),
                Some((Output::Drive(Direction::Up, ON), 16_000)),
                None,
                None,
                None
            ],
            "on"
        );
        assert_eq!(
            run(&mut stage, Moment::new(2_000_000), None),
            [
                Some((Output::Drive(Direction::Up, OFF), 2_000)),
                Some((Output::Clear, 2_000)),
                Some((Output::Rest, 16_000)),
                None,
                None,
                None
            ],
            "off"
        );
        assert!(stage.is_resting(), "at rest");
    }

    #[test]
    fn a_turn_passes_through_clear_outputs() {
        let mut stage = Stage::default();
        let _on = run(&mut stage, Moment::new(1_000_000), Some((Direction::Up, ON)));
        assert_eq!(
            run(&mut stage, Moment::new(2_000_000), Some((Direction::Down, ON))),
            [
                Some((Output::Drive(Direction::Up, OFF), 2_000)),
                Some((Output::Clear, 2_000)),
                Some((Output::Drive(Direction::Down, OFF), 2_000)),
                Some((Output::Drive(Direction::Down, ON), 14_000)),
                None,
                None
            ],
            "both enable lines are never high"
        );
    }

    #[test]
    fn a_cut_is_immediate() {
        let mut stage = Stage::default();
        assert_eq!(stage.cut(Moment::new(1)), Output::Rest, "nothing to do");
        let _on = run(&mut stage, Moment::new(1_000_000), Some((Direction::Down, ON)));
        assert_eq!(stage.cut(Moment::new(2_000_000)), Output::Clear, "both enable lines low");
        assert_eq!(stage.step(Moment::new(2_001_000), None), Output::Clear, "the inputs wait");
        assert_eq!(stage.step(Moment::new(2_002_000), None), Output::Rest, "for the enable lines");
    }
}
