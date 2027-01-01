//! Which program of the display board runs after a reset, so that one that does
//! not work is not started again and again.

/// Time in ms with an answering power board after which a program works.
pub const PROOF: u32 = 10_000;

/// Resets of a program that worked after which the next simpler one runs.
const RESETS: u8 = 3;

/// First bytes of a mark.
const MAGIC: [u8; 2] = [0x54, 0xA9];

/// Bytes of a mark: the trial, and the same inverted.
pub type Mark = [u32; 2];

/// Program of the display board.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Program {
    /// Surface with 272 MHz.
    Fast,
    /// Firmware in the flash of the processor with 64 MHz.
    Plain,
    /// Surface with 64 MHz.
    Steady,
}

impl Program {
    /// Get the program with this `number`.
    const fn from_number(number: u8) -> Option<Self> {
        match number {
            0 => Some(Self::Fast),
            1 => Some(Self::Steady),
            2 => Some(Self::Plain),
            _ => None,
        }
    }

    /// Get its number, which the messages have, too.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn number(self) -> u8 {
        match self {
            Self::Fast => 0,
            Self::Plain => 2,
            Self::Steady => 1,
        }
    }

    /// Get the next simpler program.
    const fn simpler(self) -> Self {
        match self {
            Self::Fast => Self::Steady,
            Self::Plain | Self::Steady => Self::Plain,
        }
    }
}

/// Start of a program. Its mark outlasts a reset, but not the loss of the
/// supply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Trial {
    /// Whether the program has worked for the time of the proof.
    is_proven: bool,
    /// Program.
    program:   Program,
    /// Resets of this program after it has worked.
    resets:    u8,
}

impl Trial {
    /// Get the trial that counts after a loss of the supply, as a RAM can keep
    /// its content for a moment without one. The fast clock can have broken the
    /// supply of a surface that was not proven, so this one still counts.
    #[inline]
    #[must_use = "the program has to start"]
    pub fn after_supply(last: Option<Self>) -> Option<Self> {
        last.filter(|own| !own.is_proven && own.program != Program::Plain)
    }

    /// Get the trial from which this one begins once more, for a restart that
    /// is no fault of the program. `None` is a start as with a new supply.
    #[inline]
    #[must_use = "the mark has to be written"]
    pub const fn before(self) -> Option<Self> {
        let Self { is_proven: _, program, resets } = self;
        let earlier = match (resets.checked_sub(1), program) {
            (Some(count), _) => return Some(Self { is_proven: true, program, resets: count }),
            (None, Program::Fast) => return None,
            (None, Program::Steady) => Program::Fast,
            (None, Program::Plain) => Program::Steady,
        };
        Some(Self::new(earlier))
    }

    /// Get the trial for this start from the one before. `None` is a start with
    /// a new supply or after a wanted restart.
    #[inline]
    #[must_use = "the program has to start"]
    pub const fn begin(last: Option<Self>) -> Self {
        let Some(Self { is_proven, program, resets }) = last else { return Self::new(Program::Fast) };
        let count = resets.saturating_add(1);
        if !is_proven || count >= RESETS {
            return Self::new(program.simpler());
        }
        Self { is_proven: false, program, resets: count }
    }

    /// Get the first trial of the surface with 64 MHz, for a chip that has
    /// become too hot.
    #[inline]
    #[must_use = "the mark has to be written"]
    pub const fn cooler() -> Self { Self::new(Program::Steady) }

    /// Read a mark, `None` for one that is not whole.
    #[inline]
    #[must_use = "the trial is only read"]
    pub fn from_mark([word, inverted]: Mark) -> Option<Self> {
        let [first, second, number, state] = word.to_le_bytes();
        if [first, second] != MAGIC || word != !inverted {
            return None;
        }
        Some(Self {
            is_proven: state & 1 != 0,
            program:   Program::from_number(number)?,
            resets:    state.wrapping_shr(1),
        })
    }

    /// Create the first trial of a `program`.
    const fn new(program: Program) -> Self { Self { is_proven: false, program, resets: 0 } }

    /// Get the program.
    #[inline]
    #[must_use = "the program is only read"]
    pub const fn program(self) -> Program { self.program }

    /// Get the trial of a program that works.
    #[inline]
    #[must_use = "the mark has to be written"]
    pub const fn proven(self) -> Self { Self { is_proven: true, ..self } }

    /// Get the mark.
    #[inline]
    #[must_use = "the mark has to be written"]
    pub fn to_mark(self) -> Mark {
        let [first, second] = MAGIC;
        let state = self.resets.wrapping_shl(1) | u8::from(self.is_proven);
        let word = u32::from_le_bytes([first, second, self.program.number(), state]);
        [word, !word]
    }
}

#[cfg(test)]
mod tests {
    use super::{Program, Trial};

    #[test]
    fn a_start_without_a_proof_leads_to_a_simpler_program() {
        let mut trial = Trial::begin(None);
        for program in [Program::Fast, Program::Steady, Program::Plain, Program::Plain] {
            assert_eq!(trial.program(), program, "one step at a time");
            trial = Trial::begin(Some(trial));
        }
    }

    #[test]
    fn a_program_that_worked_gets_two_more_starts() {
        let mut trial = Trial::begin(None);
        for _ in 0..2_u8 {
            trial = Trial::begin(Some(trial.proven()));
            assert_eq!(trial.program(), Program::Fast, "a fault from time to time");
        }
        assert_eq!(Trial::begin(Some(trial)).program(), Program::Steady, "no proof after a fault");
        assert_eq!(Trial::begin(Some(trial.proven())).program(), Program::Steady, "the third fault");
    }

    #[test]
    fn a_restart_that_is_no_fault_begins_the_same_trial() {
        let mut trial = Trial::begin(None);
        for _ in 0..12_u8 {
            assert_eq!(Trial::begin(trial.before()), trial, "without a proof");
            assert_eq!(Trial::begin(trial.proven().before()), trial, "with one");
            trial = Trial::begin(Some(trial.proven()));
        }
        assert_eq!(trial.program(), Program::Plain, "each program was there");
    }

    #[test]
    fn a_loss_of_the_supply_keeps_only_a_surface_without_a_proof() {
        let fast = Trial::begin(None);
        assert_eq!(Trial::after_supply(Some(fast)), Some(fast), "the clock can have caused it");
        let steady = Trial::begin(Trial::after_supply(Some(fast)));
        assert_eq!(steady.program(), Program::Steady, "the next simpler one");
        let plain = Trial::begin(Some(steady));
        for own in [fast.proven(), steady.proven(), plain, plain.proven()] {
            assert_eq!(Trial::after_supply(Some(own)), None, "{own:?}: the plug");
        }
        assert_eq!(Trial::after_supply(None), None, "no mark");
    }

    #[test]
    fn a_mark_keeps_the_trial() {
        let steady = Trial::begin(Some(Trial::begin(None)));
        assert_eq!(Trial::cooler(), steady, "the same as after a start without a proof");
        for trial in [Trial::begin(None), steady, steady.proven(), Trial::begin(Some(steady.proven()))] {
            let [word, inverted] = trial.to_mark();
            assert_eq!(Trial::from_mark([word, inverted]), Some(trial), "both ways");
            for bit in 0..32_u32 {
                let other = word ^ 1_u32.strict_shl(bit);
                assert_eq!(Trial::from_mark([other, inverted]), None, "bit {bit}");
            }
        }
        for mark in [[0, 0], [u32::MAX, 0], [0, u32::MAX], [0x0003_A954, !0x0003_A954]] {
            assert_eq!(Trial::from_mark(mark), None, "{mark:X?}: a RAM after the plug");
        }
    }
}
