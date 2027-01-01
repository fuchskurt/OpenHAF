//! Sets of groups of parameters.

use crate::table::GROUPS;
use core::ops::Range;

/// Number of the groups, which are the bits of a set.
const COUNT: u8 = GROUPS.saturating_cast();
/// Groups with the choices of the user: recipes, profiles and beans.
const CHOSEN: Range<u8> = 43..COUNT;

const _: () = assert!(COUNT <= 64, "each group has a bit");

/// Set of groups, each a bit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Groups(u64);

impl Groups {
    /// All groups.
    pub const ALL: Self = Self(1_u64.strict_shl(GROUPS.saturating_cast()).strict_sub(1));
    /// No group.
    pub const NONE: Self = Self(0);

    /// Get all groups, those with the choices of the user first.
    #[inline]
    pub fn all(self) -> impl Iterator<Item = u8> {
        CHOSEN.chain(0..CHOSEN.start).filter(move |&group| self.contains(group))
    }

    /// Whether `group` is one of them.
    #[inline]
    #[must_use = "the set is only read"]
    pub const fn contains(self, group: u8) -> bool { self.0 & bit(group) != 0 }

    /// Add a `group`.
    #[inline]
    pub const fn insert(&mut self, group: u8) { self.0 |= bit(group); }

    /// Whether there is none.
    #[inline]
    #[must_use = "the set is only read"]
    pub const fn is_empty(self) -> bool { self.0 == 0 }

    /// Get the groups of both sets.
    #[inline]
    #[must_use = "the set is only computed"]
    pub const fn with(self, other: Self) -> Self { Self(self.0 | other.0) }

    /// Get the groups that `other` does not have.
    #[inline]
    #[must_use = "the set is only computed"]
    pub const fn without(self, other: Self) -> Self { Self(self.0 & !other.0) }
}

/// Get the bit of `group`.
const fn bit(group: u8) -> u64 { 1_u64.wrapping_shl(group.saturating_cast()) }

#[cfg(test)]
mod tests {
    use super::{CHOSEN, Groups};
    use crate::table::group;
    use alloc::vec::Vec;
    use ecam_messages::setting;

    #[test]
    fn the_choices_of_the_user_come_first() {
        assert_eq!(group(CHOSEN.start).map(|span| span.first), Some(setting::CHOICES), "their first group");
        let all: Vec<_> = Groups::ALL.all().collect();
        assert_eq!((all.first(), all.get(16), all.len()), (Some(&43), Some(&0), 59), "then the others");
    }

    #[test]
    fn sets_grow_and_shrink() {
        let mut set = Groups::NONE;
        assert!(set.is_empty(), "nothing yet");
        set.insert(3);
        set.insert(58);
        assert!(set.contains(58) && !set.contains(4), "both groups");
        let rest = Groups::ALL.without(set);
        assert!(!rest.contains(3) && rest.contains(4), "all but them");
        assert_eq!(rest.with(set), Groups::ALL, "together");
    }
}
