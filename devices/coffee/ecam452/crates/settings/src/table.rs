//! Facts about the parameters of the original firmware, and their pages.

/// All blocks. In the original each has a check value of 4 bytes directly
/// behind its data.
pub const BLOCKS: [Block; BLOCK_COUNT] = [
    Block { group: 0, span: Span { count: 62, first: 0, start: 0, width: Width::Two } },
    Block { group: 6, span: Span { count: 9, first: 500, start: 62, width: Width::Four } },
    Block { group: 8, span: Span { count: 2, first: 800, start: 71, width: Width::Four } },
    Block { group: 9, span: Span { count: 15, first: 1000, start: 73, width: Width::Four } },
    Block { group: 12, span: Span { count: 90, first: 2000, start: 88, width: Width::Two } },
    Block { group: 20, span: Span { count: 69, first: 3000, start: 178, width: Width::Four } },
    Block { group: 32, span: Span { count: 20, first: 4000, start: 247, width: Width::Two } },
    Block { group: 34, span: Span { count: 6, first: 5000, start: 267, width: Width::Two } },
    Block { group: 35, span: Span { count: 28, first: 7000, start: 273, width: Width::Four } },
    Block { group: 40, span: Span { count: 10, first: 7500, start: 301, width: Width::Four } },
    Block { group: 42, span: Span { count: 6, first: 8000, start: 311, width: Width::Four } },
    Block { group: 43, span: Span { count: 96, first: 9000, start: 317, width: Width::Four } },
];

/// Number of blocks.
pub const BLOCK_COUNT: usize = 12;

/// Number of parameters in all blocks.
pub const COUNT: usize = 413;

/// First and last identifier, default, minimum and maximum. All other
/// parameters are 0 by default and have no limits.
pub const LIMITS: [[u16; 5]; 37] = [
    [2, 2, 64, 0, 255],
    [3, 3, 1, 0, 255],
    [4, 4, 0, 0, 255],
    [5, 5, 3, 0, 3],
    [6, 7, 0, 0, 0],
    [8, 8, 0, 0, 860],
    [9, 11, 0, 0, 0],
    [12, 12, 14, 0, 14],
    [13, 13, 0, 0, 505],
    [14, 14, 0, 0, 36808],
    [15, 15, 0, 0, 505],
    [16, 16, 1, 0, 2],
    [17, 17, 0, 0, 3],
    [18, 18, 29, 0, 255],
    [19, 19, 4806, 4656, 19824],
    [20, 21, 0, 0, 255],
    [23, 23, 0, 0, 0],
    [24, 24, 0, 0, 255],
    [25, 25, 0, 0, 0],
    [26, 26, 1, 0, 1],
    [27, 27, 0, 0, 255],
    [28, 28, 0, 0, 0],
    [34, 41, 0, 0, 0],
    [42, 42, 14, 0, 57],
    [43, 45, 17, 0, 57],
    [46, 49, 0, 0, 0],
    [50, 51, 44, 10, 90],
    [52, 53, 62, 0, 255],
    [54, 55, 10500, 0, 14000],
    [57, 57, 0, 0, 4040],
    [59, 59, 180, 1, 510],
    [60, 60, 0, 0, 255],
    [61, 61, 0, 0, 0],
    [505, 505, 0, 0, u16::MAX],
    [506, 506, 0, 0, 1],
    [507, 507, 1, 1, 1],
    [508, 508, 0, 0, 1],
];

/// First external identifier, first identifier and number of parameters.
pub const RANGES: [[u16; 3]; 67] = [
    [0, 2, 3],
    [30, 8, 1],
    [31, 11, 1],
    [32, 31, 3],
    [35, 19, 1],
    [40, 20, 3],
    [43, 30, 1],
    [44, 23, 1],
    [45, 27, 1],
    [47, 14, 2],
    [49, 12, 1],
    [50, 5, 1],
    [51, 50, 6],
    [57, 59, 1],
    [58, 13, 1],
    [60, 60, 1],
    [61, 16, 3],
    [69, 24, 3],
    [72, 28, 1],
    [74, 6, 2],
    [76, 1008, 2],
    [78, 34, 8],
    [86, 46, 4],
    [90, 9, 2],
    [100, 1000, 2],
    [105, 1002, 2],
    [108, 1004, 2],
    [110, 1011, 1],
    [111, 1006, 1],
    [113, 1012, 2],
    [115, 1010, 1],
    [116, 1007, 1],
    [117, 1014, 1],
    [194, 6006, 1],
    [199, 0, 1],
    [200, 6000, 5],
    [205, 500, 6],
    [214, 506, 2],
    [217, 508, 1],
    [300, 800, 2],
    [400, 7000, 26],
    [430, 7026, 2],
    [500, 7500, 10],
    [3000, 2000, 5],
    [3005, 2009, 21],
    [3026, 2080, 6],
    [3032, 2030, 1],
    [3033, 2086, 4],
    [3037, 2035, 6],
    [3043, 2031, 4],
    [3047, 2041, 30],
    [3077, 2005, 4],
    [3081, 2071, 9],
    [23000, 3000, 34],
    [23034, 3035, 12],
    [23046, 3034, 1],
    [23047, 3047, 22],
    [43000, 4000, 1],
    [43001, 4008, 4],
    [43005, 4001, 1],
    [43009, 4012, 1],
    [43010, 4002, 3],
    [43013, 4013, 1],
    [43014, 4005, 3],
    [43017, 4014, 3],
    [63000, 5000, 6],
    [64000, 8000, 6],
];

/// Versions of the original firmware, parameters from 6000.
pub const VERSIONS: [u16; 7] = [11, 18, 6, 25, 2913, 57363, 3];

/// Number of groups of all blocks.
pub const GROUPS: usize = 59;

/// Number of the groups that each EEPROM has. The others came later, and have
/// their defaults until they get a page.
pub const FIRST_GROUPS: usize = 42;

/// Block of parameters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    /// Number of its first group.
    pub group: u8,
    /// Its parameters.
    pub span:  Span,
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
