//! Notice to the control board that settings have changed.

use crate::frame::Draft;
use ecam_model::time::Millis;
use ecam_settings::id::Id;

/// Time between two transmissions in milliseconds.
const REPEAT: u32 = 500;
/// Maximum number of transmissions.
const TRANSMISSIONS: u8 = 5;

/// Notice that is repeated until the control board acknowledges it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Notice {
    /// Changed settings that are not acknowledged.
    changed: u8,
    /// Next transmission.
    due:     Millis,
    /// Number of transmissions left.
    left:    u8,
    /// Settings that have changed since the last transmission.
    unsent:  u8,
}

impl Notice {
    /// Handle the acknowledgement of the settings `seen`. It does not count for
    /// a change that was not sent yet.
    pub const fn acknowledge(&mut self, seen: u8) {
        self.changed &= !seen | self.unsent;
        // Settings that are left wait for the next notice.
        if self.left < TRANSMISSIONS {
            self.left = 0;
        }
    }

    /// Announce a change of `id`.
    pub const fn announce(&mut self, now: Millis, id: Id) {
        self.changed |= bit(id);
        self.unsent |= bit(id);
        self.remind(now);
    }

    /// Whether the notice was not sent yet.
    pub const fn is_new(self) -> bool { self.left == TRANSMISSIONS }

    /// Announce that something has changed, which has no bit.
    pub const fn remind(&mut self, now: Millis) {
        self.due = now;
        self.left = TRANSMISSIONS;
    }

    /// Get the notice if it is time to send it.
    pub fn take(&mut self, now: Millis) -> Option<Draft> {
        if now < self.due {
            return None;
        }
        self.left = self.left.checked_sub(1)?;
        self.due = now.after(REPEAT);
        self.unsent = 0;
        let mut notice = Draft::new(0x0C);
        notice.extend(&[0xEC, 0xF0, self.changed]);
        Some(notice)
    }
}

/// Get the bit of the setting `id`, 0 for the other parameters.
const fn bit(id: Id) -> u8 {
    match id {
        Id::HARDNESS => 0x01,
        Id::COFFEE_TEMPERATURE => 0x02,
        Id::FLAGS => 0x04,
        Id::AUTO_OFF => 0x10,
        Id::RADIO => 0x20,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{Id, Millis, Notice};
    use crate::{check::Check, frame::Frame};
    use ecam_model::checksum::Software;

    #[test]
    fn a_notice_is_repeated_four_times() {
        let mut notice = Notice::default();
        assert_eq!(notice.take(Millis::START), None, "nothing has changed");
        notice.announce(Millis::new(100), Id::RADIO);
        let sent = notice.take(Millis::new(100)).map(|draft| draft.seal(Check::Crc, &mut Software));
        let bytes = [0x0C, 6, 0xEC, 0xF0, 0x20, 0xBF, 0x8F];
        assert_eq!(sent.as_ref().map(Frame::bytes), Some(&bytes[..]), "the first one");
        assert_eq!(notice.take(Millis::new(599)), None, "too early");
        let times = (600..10_000).filter(|&now| notice.take(Millis::new(now)).is_some());
        assert!(times.eq([600, 1_100, 1_600, 2_100]), "every 500 ms");
    }

    #[test]
    fn an_acknowledgement_only_clears() {
        let mut notice = Notice::default();
        notice.announce(Millis::START, Id::RADIO);
        notice.announce(Millis::START, Id::HARDNESS);
        assert!(notice.take(Millis::START).is_some(), "both are announced");
        notice.acknowledge(0x20);
        notice.acknowledge(0x20);
        assert_eq!(
            notice,
            Notice { changed: 1, due: Millis::new(500), left: 0, unsent: 0 },
            "a repetition changes nothing"
        );
        assert_eq!(notice.take(Millis::new(500)), None, "each acknowledgement ends the notice");
        notice.announce(Millis::new(1_000), Id::RADIO);
        notice.acknowledge(0);
        assert!(notice.is_new(), "a new one still comes");
        let next = notice.take(Millis::new(1_000)).map(|draft| draft.seal(Check::Crc, &mut Software));
        let bytes = next.as_ref().map(Frame::bytes).and_then(|frame| frame.get(4).copied());
        assert_eq!(bytes, Some(0x21), "with the setting that was left");
    }

    #[test]
    fn an_acknowledgement_does_not_count_for_a_newer_change() {
        let mut notice = Notice::default();
        notice.announce(Millis::START, Id::HARDNESS);
        assert!(notice.take(Millis::START).is_some(), "the first change");
        notice.announce(Millis::new(100), Id::HARDNESS);
        notice.acknowledge(0x01);
        let next = notice.take(Millis::new(100)).map(|draft| draft.seal(Check::Crc, &mut Software));
        let bytes = next.as_ref().map(Frame::bytes).and_then(|frame| frame.get(4).copied());
        assert_eq!(bytes, Some(0x01), "the second change of the same setting");
        notice.acknowledge(0x01);
        assert_eq!(notice.take(Millis::new(1_000)), None, "which is then acknowledged, too");
    }

    #[test]
    fn a_parameter_without_a_bit_is_announced() {
        let mut notice = Notice::default();
        notice.announce(Millis::START, Id::SCALE);
        assert!(notice.take(Millis::START).is_some(), "without a setting");
        notice.acknowledge(0);
        assert_eq!(notice.take(Millis::new(500)), None, "until it is acknowledged");
    }
}
