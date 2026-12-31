//! Messages from the remote control to the desk.

use crate::{
    codec::{Reader, Writer},
    frame::Packet,
};
use deskshift_model::{
    command::{Direction, Ticket},
    settings::{Lock, Sensitivity, Share, Slot},
    units::Height,
};

/// Interval of the measurements in milliseconds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Interval(u16);

impl Interval {
    /// Shortest interval.
    pub const SHORTEST: Self = Self(20);

    /// Get the milliseconds.
    #[inline]
    #[must_use = "the interval is only read"]
    pub const fn millis(self) -> u16 { self.0 }

    /// Create from milliseconds, at least [`Self::SHORTEST`], `None` for 0.
    #[inline]
    #[must_use = "the interval is only made"]
    pub const fn new(millis: u16) -> Option<Self> {
        match millis {
            0 => None,
            short if short < Self::SHORTEST.0 => Some(Self::SHORTEST),
            _ => Some(Self(millis)),
        }
    }
}

/// Movement that the remote control asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Travel {
    /// Move to a height.
    Go(Height),
    /// Find the reference at the lower end of the legs.
    Home,
    /// Move to a preset.
    Recall(Slot),
    /// Move by tenths of a millimetre, up if positive.
    Shift(i16),
    /// Move to the end of the travel.
    Toward(Direction),
}

/// Request of the remote control.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    /// Stop and clear the fault.
    Acknowledge,
    /// Get the measurements.
    Diagnose,
    /// Clear a preset.
    Forget(Slot),
    /// Forget all that the desk has learned from its ways.
    ForgetLessons,
    /// Forget the time of the motors in the last 20 minutes.
    ForgetTime,
    /// Get the versions and the travel.
    Identify,
    /// Get the fault with this number, 0 for the last one.
    Incident(u8),
    /// Lock or unlock the desk.
    Lock(Lock),
    /// Get the counts and extremes.
    Metrics,
    /// Keep a movement going.
    Renew(Ticket),
    /// Forget everything and restart the firmware, only at rest.
    Reset,
    /// Restart the firmware, only at rest.
    Restart,
    /// Set the highest speed downwards.
    SetDescent(Share),
    /// Set the lowest and the highest height, `None` for the ends of the
    /// travel.
    SetRange(Option<Height>, Option<Height>),
    /// Set the force of the obstacle detection.
    SetSensitivity(Sensitivity),
    /// Set the highest speed.
    SetSpeed(Share),
    /// Get the settings.
    Settings,
    /// Start a movement.
    Start(Travel),
    /// Get the state.
    Status,
    /// Stop.
    Stop,
    /// Store a height as a preset, `None` for the present one.
    Store(Slot, Option<Height>),
    /// Send state and measurements at this interval, `None` for never.
    Stream(Option<Interval>),
}

impl Request {
    /// Read a request, `None` if it is unknown or malformed.
    #[inline]
    #[must_use = "the request is only read"]
    #[optimize(size)]
    pub fn from_packet(packet: &Packet) -> Option<Self> {
        let mut content = Reader::new(packet.content.as_slice());
        let request = match packet.kind {
            0x01 => Self::Identify,
            0x02 => Self::Status,
            0x03 => Self::Settings,
            0x04 => Self::Diagnose,
            0x05 => Self::Metrics,
            0x06 => Self::Incident(content.byte()?),
            0x07 => Self::Stream(Interval::new(content.word()?)),
            0x10 => Self::Stop,
            0x11 => Self::Acknowledge,
            0x12 => Self::Renew(Ticket::new(content.word()?)),
            0x13 => Self::Start(Travel::Home),
            0x14 => Self::Start(Travel::Toward(content.value()?)),
            0x15 => Self::Start(Travel::Go(content.height()?.get()?)),
            0x16 => Self::Start(Travel::Recall(content.value()?)),
            0x17 => Self::Start(Travel::Shift(content.word()?.cast_signed())),
            0x20 => Self::Store(content.value()?, content.height()?.get()),
            0x21 => Self::Forget(content.value()?),
            0x22 => Self::SetRange(content.height()?.get(), content.height()?.get()),
            0x23 => Self::SetSensitivity(content.value()?),
            0x24 => Self::Lock(content.value()?),
            0x25 => Self::SetSpeed(content.value()?),
            0x27 => Self::SetDescent(content.value()?),
            0x30 => Self::Restart,
            0x31 => Self::ForgetTime,
            0x32 => Self::ForgetLessons,
            0x33 => Self::Reset,
            _ => return None,
        };
        content.end(request)
    }

    /// Get the packet with this `tag`.
    #[inline]
    #[must_use = "the packet is only made"]
    pub fn to_packet(self, tag: u8) -> Packet {
        let empty = Writer::new();
        let (kind, content) = match self {
            Self::Identify => (0x01, empty),
            Self::Status => (0x02, empty),
            Self::Settings => (0x03, empty),
            Self::Diagnose => (0x04, empty),
            Self::Metrics => (0x05, empty),
            Self::Incident(number) => (0x06, empty.byte(number)),
            Self::Stream(interval) => (0x07, empty.word(interval.map_or(0, Interval::millis))),
            Self::Stop => (0x10, empty),
            Self::Acknowledge => (0x11, empty),
            Self::Renew(ticket) => (0x12, empty.word(ticket.get())),
            Self::Start(Travel::Home) => (0x13, empty),
            Self::Start(Travel::Toward(direction)) => (0x14, empty.value(direction)),
            Self::Start(Travel::Go(height)) => (0x15, empty.height(Some(height))),
            Self::Start(Travel::Recall(slot)) => (0x16, empty.value(slot)),
            Self::Start(Travel::Shift(way)) => (0x17, empty.word(way.cast_unsigned())),
            Self::Store(slot, height) => (0x20, empty.value(slot).height(height)),
            Self::Forget(slot) => (0x21, empty.value(slot)),
            Self::SetRange(lowest, highest) => (0x22, empty.height(lowest).height(highest)),
            Self::SetSensitivity(sensitivity) => (0x23, empty.value(sensitivity)),
            Self::Lock(lock) => (0x24, empty.value(lock)),
            Self::SetSpeed(share) => (0x25, empty.value(share)),
            Self::SetDescent(share) => (0x27, empty.value(share)),
            Self::Restart => (0x30, empty),
            Self::ForgetTime => (0x31, empty),
            Self::ForgetLessons => (0x32, empty),
            Self::Reset => (0x33, empty),
        };
        Packet { content: content.end(), kind, tag }
    }
}

#[cfg(test)]
mod tests {
    use super::{Interval, Request, Travel};
    use crate::frame::{Bytes, Packet};
    use deskshift_model::{
        command::{Direction, Ticket},
        settings::{Lock, Sensitivity, Share, Slot},
        units::Height,
    };

    #[test]
    fn each_request_arrives() {
        let height = Height::from_tenths(7_205);
        for slot in (0..4).filter_map(Slot::new) {
            for request in [
                Request::Identify,
                Request::ForgetTime,
                Request::ForgetLessons,
                Request::Reset,
                Request::Status,
                Request::Settings,
                Request::Diagnose,
                Request::Stop,
                Request::Acknowledge,
                Request::Renew(Ticket::new(0x1234)),
                Request::Start(Travel::Home),
                Request::Start(Travel::Toward(Direction::Up)),
                Request::Start(Travel::Go(height)),
                Request::Start(Travel::Recall(slot)),
                Request::Store(slot, None),
                Request::Store(slot, Some(height)),
                Request::Forget(slot),
                Request::SetRange(None, Some(height)),
                Request::SetSensitivity(Sensitivity::High),
                Request::Lock(Lock::Locked),
                Request::Metrics,
                Request::Incident(3),
                Request::Stream(None),
                Request::Stream(Interval::new(250)),
                Request::Start(Travel::Shift(-50)),
                Request::SetSpeed(Share::LEAST),
                Request::SetDescent(Share::LEAST),
                Request::Restart,
            ] {
                let packet = request.to_packet(9);
                assert_eq!(Request::from_packet(&packet), Some(request), "{request:?}");
                let mut longer = packet;
                assert_eq!(longer.content.append(&[0]), Some(()), "it finds room");
                assert_eq!(Request::from_packet(&longer), None, "{request:?} with a byte too many");
            }
        }
    }

    #[test]
    fn a_malformed_request_is_none() {
        let packet = |kind: u8, bytes: &[u8]| {
            let mut content = Bytes::new();
            assert_eq!(content.append(bytes), Some(()), "it finds room");
            Request::from_packet(&Packet { content, kind, tag: 1 })
        };
        assert_eq!(packet(0x00, &[]), None, "an unknown kind");
        assert_eq!(packet(0x12, &[1]), None, "half a ticket");
        assert_eq!(packet(0x14, &[2]), None, "a third direction");
        assert_eq!(packet(0x15, &[0xFF, 0xFF]), None, "no height");
        assert_eq!(packet(0x16, &[4]), None, "a fifth preset");
        assert_eq!(packet(0x23, &[0]), None, "no obstacle detection");
    }
}
