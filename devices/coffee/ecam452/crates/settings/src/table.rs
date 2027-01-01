//! Places of the parameters in the groups of the EEPROM.

use ecam_messages::setting::{CHOICES as FIRST_CHOICE, END};

/// Settings of the machine and learned values.
const SETTINGS: Block = Block { group: 0, span: Span { count: 62, first: 0, start: 0, width: Width::Two } };
/// Identity of the machine, which no program changes.
pub const IDENTITY: Block = SETTINGS.then(500, 9, Width::Four);
/// Values without a use.
const SPARE: Block = IDENTITY.then(800, 2, Width::Four);
/// Counters of water, grounds and care.
const CARE: Block = SPARE.then(1_000, 15, Width::Four);
/// Counters of the drinks.
const DRINKS: Block = CARE.then(2_000, 90, Width::Two);
/// Pulses of the drinks.
const PULSES: Block = DRINKS.then(3_000, 69, Width::Four);
/// Counters of the kinds of drinks.
const KINDS: Block = PULSES.then(4_000, 20, Width::Two);
/// Further counters.
const OTHERS: Block = KINDS.then(5_000, 6, Width::Two);
/// Values since the last care.
const SINCE: Block = OTHERS.then(7_000, 28, Width::Four);
/// Further values since the last care.
const LATER: Block = SINCE.then(7_500, 10, Width::Four);
/// Use of the machine: energy, coffee, time, starts, rinse water, cold brews.
const USE: Block = LATER.then(8_000, 6, Width::Four);
/// Choices, recipes, profiles and beans of the user.
const CHOICES: Block = USE.then(FIRST_CHOICE, END.strict_sub(FIRST_CHOICE), Width::Four);

/// All blocks. Their order, numbers and widths are the format of the EEPROM: a
/// new block goes to the end.
pub const BLOCKS: [Block; 12] =
    [SETTINGS, IDENTITY, SPARE, CARE, DRINKS, PULSES, KINDS, OTHERS, SINCE, LATER, USE, CHOICES];

/// Number of parameters in all blocks.
pub const COUNT: usize = CHOICES.span.start.strict_add(CHOICES.span.count).saturating_cast();

/// Number of groups of all blocks.
pub const GROUPS: usize = CHOICES.end().saturating_cast();

/// Number of the groups that each EEPROM has. The others came later, and have
/// their defaults until they get a page.
pub const FIRST_GROUPS: usize = USE.group.saturating_cast();

/// Block of parameters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    /// Number of its first group.
    pub group: u8,
    /// Its parameters.
    pub span:  Span,
}

impl Block {
    /// Get the number of the group behind it.
    const fn end(self) -> u8 {
        // strict: only the constants above use it.
        // nonzero: a page has room for values.
        self.group.strict_add(self.span.count.div_ceil(self.span.width.share()).saturating_cast())
    }

    /// Get the next block, which has `count` parameters from the identifier
    /// `first` on.
    const fn then(self, first: u16, count: u16, width: Width) -> Self {
        // strict: only the constants above use it.
        let start = self.span.start.strict_add(self.span.count);
        Self { group: self.end(), span: Span { count, first, start, width } }
    }
}

/// Parameters in a row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    /// Number of parameters.
    pub count: u16,
    /// Identifier of the first parameter.
    pub first: u16,
    /// Position of the first parameter in the table of values.
    pub start: u16,
    /// Size of a parameter.
    pub width: Width,
}

/// Size of a parameter in the EEPROM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    /// 32 bits.
    Four,
    /// 16 bits.
    Two,
}

impl Width {
    /// Get the most parameters of a group, which has a page of its own.
    pub const fn share(self) -> u16 {
        match self {
            Self::Four => 6,
            Self::Two => 12,
        }
    }
}

/// Get the parameters of a group, `None` if there is no group with this
/// `number`.
pub fn group(number: u8) -> Option<Span> {
    let Block { group, span } = *BLOCKS.iter().rfind(|block| block.group <= number)?;
    let skipped = u16::from(number.saturating_sub(group)).saturating_mul(span.width.share());
    let count = span.count.checked_sub(skipped).filter(|&rest| rest > 0)?.min(span.width.share());
    Some(Span {
        count,
        first: span.first.saturating_add(skipped),
        start: span.start.saturating_add(skipped),
        width: span.width,
    })
}
