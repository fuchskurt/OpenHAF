//! Requests of the user.

use ecam_model::{command::Command, time::Millis};

/// Silence in ms after which nothing starts: the time that the original gives
/// the control board for an answer.
pub const QUIET: u32 = 500;
/// Silence in ms after which the program ends: all five transmissions of a
/// notice of the original.
const SILENT: u32 = 2_500;
/// Silence in ms after which the machine goes to standby, and that keeps the
/// auxiliary supply on in standby.
pub const LOST: u32 = 10_000;

/// What happened since the last step.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_structs, reason = "the firmware builds it: a new field concerns it")]
pub struct Events {
    /// New command of the control board or the radio module.
    pub command:        Option<Command>,
    /// Time of the last valid frame of the control board.
    pub heard:          Millis,
    /// Whether the last frame says that somebody uses the machine.
    pub is_user_active: bool,
}

/// Connection to the control board.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[expect(clippy::arbitrary_source_item_ordering, reason = "the order is the length of the silence")]
pub enum Link {
    /// Alive.
    Alive,
    /// Silent for so long that nothing starts.
    Quiet,
    /// Silent for so long that programs end.
    Silent,
    /// Silent for so long that the machine goes to standby.
    Lost,
}

impl Link {
    /// Create for a last frame at `heard`.
    pub const fn new(now: Millis, heard: Millis) -> Self {
        match now.since(heard) {
            ..QUIET => Self::Alive,
            QUIET..SILENT => Self::Quiet,
            SILENT..LOST => Self::Silent,
            LOST.. => Self::Lost,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Link;
    use ecam_model::time::Millis;

    #[test]
    fn the_link_fades() {
        let heard = Millis::new(5_000);
        for (age, link) in [
            (0, Link::Alive),
            (499, Link::Alive),
            (500, Link::Quiet),
            (2_499, Link::Quiet),
            (2_500, Link::Silent),
            (9_999, Link::Silent),
            (10_000, Link::Lost),
            (u32::MAX, Link::Lost),
        ] {
            assert_eq!(Link::new(heard.after(age), heard), link, "after {age} ms");
        }
    }
}
