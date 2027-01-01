//! Which of the four touch keys a finger means. It can touch the fields of two
//! neighbours at once or one after the other.

use crate::action::Key;
use ecam_model::time::Millis;

/// Keys with their two fields.
const FIELDS: [(Key, u8); 4] = [(Key::ToGo, 0x11), (Key::Favourites, 0x22), (Key::Cold, 0x44), (Key::Hot, 0x88)];
/// Time in ms from the first field until the key is chosen.
const SETTLING: u32 = 60;
/// Least lead in ms of the chosen key before the next one.
const LEAD: u32 = 30;
/// Time in ms after the release in which a neighbour tells nothing.
const REST: u32 = 250;

/// Where a touch is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    /// The key is known, and the finger still there.
    Chosen,
    /// Touched since this time.
    Open(Millis),
    /// Not touched.
    Released,
}

/// Touch of the keys.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keys {
    /// Touched fields.
    fields: u8,
    /// Last key with the time of its release.
    last:   Option<(Key, Millis)>,
    /// Time for which the fields of each key were touched, in ms.
    shares: [u32; 4],
    /// Time up to which the shares count.
    since:  Millis,
    /// Stage.
    stage:  Stage,
}

impl Keys {
    /// Choose the key with the `lead`. While the finger is there, only what it
    /// still touches counts.
    fn choose(&mut self, start: Millis, lead: u32) -> Option<Key> {
        let fields = self.fields;
        let touched = self.shares.into_iter().zip(FIELDS).filter(move |own| fields == 0 || own.1.1 & fields != 0);
        let (most, key) = touched.clone().map(|(share, (key, _))| (share, key)).max_by_key(|own| own.0)?;
        let next = touched.filter(|own| own.1.0 != key).map(|own| own.0).max().unwrap_or(0);
        if most.saturating_sub(next) < lead {
            return None;
        }
        self.stage = Stage::Chosen;
        let is_slip = self.last.is_some_and(|(last, released)| last != key && start < released.after(REST));
        if is_slip {
            return None;
        }
        self.last = Some((key, start));
        Some(key)
    }

    /// Count the time up to `now`.
    fn count(&mut self, now: Millis) {
        let passed = now.since(self.since);
        self.since = now;
        for (share, (_, mask)) in self.shares.iter_mut().zip(FIELDS) {
            *share = share.saturating_add(passed.saturating_mul((self.fields & mask).count_ones()));
        }
    }

    /// Whether a touch waits for its key.
    #[inline]
    #[must_use = "the stage is only read"]
    pub const fn is_open(&self) -> bool { matches!(self.stage, Stage::Open(_)) }

    /// Get the key once it is known.
    #[inline]
    pub fn look(&mut self, now: Millis) -> Option<Key> {
        let Stage::Open(start) = self.stage else { return None };
        self.count(now);
        if now.since(start) < SETTLING { None } else { self.choose(start, LEAD) }
    }

    /// Create without a touch.
    #[inline]
    #[must_use = "the touch is only made"]
    pub const fn new() -> Self {
        Self { fields: 0, last: None, shares: [0; 4], since: Millis::START, stage: Stage::Released }
    }

    /// Take the touched `fields`. Returns the key of a short touch at its end.
    #[inline]
    pub fn take(&mut self, now: Millis, fields: u8) -> Option<Key> {
        self.count(now);
        self.fields = fields;
        match (self.stage, fields) {
            (Stage::Released, 0) | (Stage::Chosen | Stage::Open(_), 1..) => None,
            (Stage::Released, _) => {
                self.shares = [0; 4];
                self.stage = Stage::Open(now);
                None
            },
            (stage, _) => {
                let key = if let Stage::Open(start) = stage { self.choose(start, 1) } else { None };
                self.stage = Stage::Released;
                if let Some((_, ref mut released)) = self.last {
                    *released = now;
                }
                key
            },
        }
    }
}

impl Default for Keys {
    #[inline]
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::Keys;
    use crate::action::Key;
    use alloc::vec::Vec;
    use ecam_model::time::Millis;

    /// Get the keys of a list of fields, each from its time on.
    fn keys(list: &[(u32, u8)]) -> Vec<Key> {
        let mut own = Keys::new();
        let mut found = Vec::new();
        for now in 0..2_000_u32 {
            let at = Millis::new(now.into());
            for &(_, fields) in list.iter().filter(|&&(time, _)| time == now) {
                found.extend(own.take(at, fields));
            }
            // The task looks every 20 ms.
            if now.is_multiple_of(20) {
                found.extend(own.look(at));
            }
        }
        found
    }

    #[test]
    fn each_field_has_its_key() {
        for (mask, key) in [(0x11, Key::ToGo), (0x22, Key::Favourites), (0x44, Key::Cold), (0x88, Key::Hot)] {
            for fields in [mask, mask & 0x0F, mask & 0xF0] {
                assert_eq!(keys(&[(100, fields), (300, 0)]), [key], "{fields:#X}");
                assert_eq!(keys(&[(100, fields), (115, 0)]), [key], "{fields:#X}, a short touch");
            }
        }
    }

    #[test]
    fn a_neighbour_changes_nothing() {
        for (name, list) in [
            ("first", &[(100, 0x20), (115, 0xA0), (130, 0x80), (400, 0)][..]),
            ("at the same time", &[(100, 0xA0), (220, 0x80), (400, 0)]),
            ("long before it", &[(100, 0x22), (155, 0x80), (400, 0)]),
            ("with one of two fields", &[(100, 0xA8), (400, 0)]),
            ("at the end", &[(100, 0x80), (300, 0xA0), (320, 0x20), (400, 0)]),
            ("after the release", &[(100, 0x80), (300, 0), (330, 0x20), (420, 0)]),
        ] {
            assert_eq!(keys(list), [Key::Hot], "{name}");
        }
    }

    #[test]
    fn touches_follow_each_other() {
        let list = [(100, 0x88), (200, 0), (300, 0x88), (400, 0), (700, 0x22), (800, 0)];
        assert_eq!(
            keys(&list),
            [Key::Hot, Key::Hot, Key::Favourites],
            "the same one at once, another one after a rest"
        );
        assert_eq!(keys(&[(100, 0xA0), (400, 0)]), [], "both alike tell nothing");
    }
}
