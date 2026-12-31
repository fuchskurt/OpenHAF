//! Messages from the desk to the remote control.

use crate::{
    codec::{Code, Reader, Writer},
    frame::Packet,
};
use deskshift_model::{
    command::Ticket,
    observation::{Diagnosis, Extremes, Incident, Lifetime, Status, Traffic},
    settings::Settings,
    time::Moment,
    units::{Duty, Height, Milliamperes, Millivolts, Speed, Steps, Temperature},
};

/// Bit of a desk that may not lift until it has rested.
const HOT: u8 = 1;

/// Bit of a desk that the supply or a motor has slowed down.
const SLOWED: u8 = 2;

/// Tag of a message that answers no request.
pub const UNASKED: u8 = 0;

/// Versions and travel of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Identity {
    /// Version of the firmware: major, minor and patch.
    pub firmware: [u8; 3],
    /// Highest height of the desk.
    pub highest:  Height,
    /// Lowest height of the desk.
    pub lowest:   Height,
    /// Version of the protocol.
    pub protocol: u8,
    /// Flags of the last reset, see `docs/protocol.md`.
    pub reset:    u8,
}

/// Counts and extremes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Metrics {
    /// Extremes since the start.
    pub extremes: Extremes,
    /// Counts over the life of the desk.
    pub lifetime: Lifetime,
    /// Counts of the serial port.
    pub traffic:  Traffic,
    /// Time since the start in seconds.
    pub uptime:   u32,
}

/// Message of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reply {
    /// Measurements.
    Diagnosis(Diagnosis),
    /// The request is done.
    Done,
    /// Versions and travel.
    Identity(Identity),
    /// Fault with this number, `None` if there is none.
    Incident(u8, Option<Incident>),
    /// The request is unknown or its values are not possible.
    Invalid,
    /// Counts and extremes.
    Metrics(Metrics),
    /// Settings, also after each change.
    Settings(Settings),
    /// The movement has this ticket. Its outcome is in the state.
    Started(Ticket),
    /// State, also after each change.
    Status(Status),
}

impl Reply {
    /// Read a message, `None` if it is unknown or malformed.
    #[inline]
    #[must_use = "the message is only read"]
    pub fn from_packet(packet: &Packet) -> Option<Self> {
        let mut content = Reader::new(packet.content.as_slice());
        let reply = match packet.kind {
            0x80 => Self::Done,
            0x81 => Self::Invalid,
            0x82 => Self::Started(Ticket::new(content.word()?)),
            0x83 => identity(&mut content)?,
            0x84 => status(&mut content)?,
            0x85 => settings(&mut content)?,
            0x86 => diagnosis(&mut content)?,
            0x87 => metrics(&mut content)?,
            0x88 => incident(&mut content)?,
            _ => return None,
        };
        content.end(reply)
    }

    /// Get the packet with this `tag`, [`UNASKED`] without a request.
    #[inline]
    #[must_use = "the packet is only made"]
    #[optimize(size)]
    pub fn to_packet(self, tag: u8) -> Packet {
        let empty = Writer::new();
        let (kind, content) = match self {
            Self::Done => (0x80, empty),
            Self::Invalid => (0x81, empty),
            Self::Started(ticket) => (0x82, empty.word(ticket.get())),
            Self::Identity(Identity { firmware: [major, minor, patch], highest, lowest, protocol, reset }) => (
                0x83,
                empty
                    .byte(protocol)
                    .byte(major)
                    .byte(minor)
                    .byte(patch)
                    .height(Some(lowest))
                    .height(Some(highest))
                    .byte(reset),
            ),
            Self::Status(Status { activity, fault, height, is_hot, is_slowed, last }) => {
                let (ticket, outcome) =
                    last.map_or_else(|| (Ticket::default(), 0), |(number, end)| (number, Code::code(end)));
                let content = empty
                    .value(activity)
                    .byte(fault.map_or(0, Code::code))
                    .byte(if is_hot { HOT } else { 0 } | if is_slowed { SLOWED } else { 0 })
                    .height(height)
                    .word(ticket.get())
                    .byte(outcome);
                (0x84, content)
            },
            Self::Settings(Settings { descent, highest, lock, lowest, presets, sensitivity, speed }) => {
                let head = empty.value(lock).value(sensitivity).value(speed).height(lowest).height(highest);
                (0x85, presets.into_iter().fold(head, Writer::height).value(descent))
            },
            Self::Diagnosis(told) => {
                let word = |number: i32| number.saturating_cast::<i16>().cast_unsigned();
                let content = empty
                    .long(told.at.get().div_euclid(1_000).wrapping_cast())
                    .pair(told.positions.map(|place| word(place.get())))
                    .pair(told.speeds.map(|speed| word(speed.get())))
                    .pair(told.duties.map(Duty::get))
                    .readings(told.readings)
                    .word(told.worked)
                    .word(told.wait.unwrap_or(u16::MAX));
                (0x86, content)
            },
            Self::Metrics(Metrics { extremes, lifetime, traffic, uptime }) => {
                let content = empty
                    .long(uptime)
                    .long(lifetime.movements)
                    .long(lifetime.distance)
                    .long(lifetime.worked)
                    .word(lifetime.obstacles)
                    .word(lifetime.faults)
                    .word(lifetime.homings)
                    .pair(extremes.currents.map(Milliamperes::get))
                    .word(extremes.supply.map_or(u16::MAX, Millivolts::get))
                    .word(extremes.temperature.get().cast_unsigned())
                    .word(extremes.crooked)
                    .long(traffic.received)
                    .word(traffic.damaged);
                (0x87, content)
            },
            Self::Incident(number, None) => (0x88, empty.byte(number).byte(0)),
            Self::Incident(number, Some(Incident { at, fault, height, readings })) => {
                let content = empty.byte(number).value(fault).long(at).height(height).readings(Some(readings));
                (0x88, content)
            },
        };
        Packet { content: content.end(), kind, tag }
    }
}

/// Read the versions and the travel.
const fn identity(content: &mut Reader<'_>) -> Option<Reply> {
    Some(Reply::Identity(Identity {
        protocol: content.byte()?,
        firmware: [content.byte()?, content.byte()?, content.byte()?],
        lowest:   content.height()?.get()?,
        highest:  content.height()?.get()?,
        reset:    content.byte()?,
    }))
}

/// Read the state.
fn status(content: &mut Reader<'_>) -> Option<Reply> {
    let activity = content.value()?;
    let fault = match content.byte()? {
        0 => None,
        code => Some(Code::from_code(code)?),
    };
    let flags = content.byte()?;
    let (is_hot, is_slowed) = (flags & HOT != 0, flags & SLOWED != 0);
    let height = content.height()?.get();
    let ticket = Ticket::new(content.word()?);
    let last = match content.byte()? {
        0 => None,
        code => Some((ticket, Code::from_code(code)?)),
    };
    Some(Reply::Status(Status { activity, fault, height, is_hot, is_slowed, last }))
}

/// Read the settings.
fn settings(content: &mut Reader<'_>) -> Option<Reply> {
    Some(Reply::Settings(Settings {
        lock:        content.value()?,
        sensitivity: content.value()?,
        speed:       content.value()?,
        lowest:      content.height()?.get(),
        highest:     content.height()?.get(),
        presets:     [
            content.height()?.get(),
            content.height()?.get(),
            content.height()?.get(),
            content.height()?.get(),
        ],
        descent:     content.value()?,
    }))
}

/// Read the measurements.
fn diagnosis(content: &mut Reader<'_>) -> Option<Reply> {
    Some(Reply::Diagnosis(Diagnosis {
        at:        Moment::new(u64::from(content.long()?).saturating_mul(1_000)),
        positions: content.pair()?.map(|word| Steps::new(word.cast_signed().into())),
        speeds:    content.pair()?.map(|word| Speed::new(word.cast_signed().into())),
        duties:    content.pair()?.map(Duty::new),
        readings:  content.readings()?.0,
        worked:    content.word()?,
        wait:      Some(content.word()?).filter(|&word| word != u16::MAX),
    }))
}

/// Read the counts and extremes.
fn metrics(content: &mut Reader<'_>) -> Option<Reply> {
    Some(Reply::Metrics(Metrics {
        uptime:   content.long()?,
        lifetime: Lifetime {
            movements: content.long()?,
            distance:  content.long()?,
            worked:    content.long()?,
            obstacles: content.word()?,
            faults:    content.word()?,
            homings:   content.word()?,
        },
        extremes: Extremes {
            currents:    content.pair()?.map(Milliamperes::new),
            supply:      Some(content.word()?).filter(|&word| word != u16::MAX).map(Millivolts::new),
            temperature: Temperature::from_tenths(content.word()?.cast_signed()),
            crooked:     content.word()?,
        },
        traffic:  Traffic { received: content.long()?, damaged: content.word()? },
    }))
}

/// Read a fault.
fn incident(content: &mut Reader<'_>) -> Option<Reply> {
    let number = content.byte()?;
    let incident = match content.byte()? {
        0 => None,
        code => Some(Incident {
            fault:    Code::from_code(code)?,
            at:       content.long()?,
            height:   content.height()?.get(),
            readings: content.readings()?.0.unwrap_or_default(),
        }),
    };
    Some(Reply::Incident(number, incident))
}

#[cfg(test)]
mod tests {
    use super::{Identity, Metrics, Reply, UNASKED};
    use deskshift_model::{
        checksum::Software,
        command::{Direction, Ticket},
        fault::Fault,
        legs::{Leg, Legs},
        observation::{Activity, Diagnosis, Extremes, Incident, Lifetime, Outcome, Readings, Refusal, Status, Traffic},
        settings::{Lock, Sensitivity, Settings, Share},
        time::Moment,
        units::{Duty, Height, Level, Milliamperes, Millivolts, Speed, Steps, Temperature},
    };

    /// Readings of the tests.
    const READINGS: Readings = Readings {
        currents:    Legs { one: Milliamperes::new(1), two: Milliamperes::new(2) },
        pressures:   Legs { one: Level::new(5), two: Level::new(6) },
        supply:      Millivolts::new(36_000),
        temperature: Temperature::from_tenths(-7),
    };

    /// Measurements of the tests.
    const DIAGNOSIS: Diagnosis = Diagnosis {
        at:        Moment::new(4_000_000),
        duties:    Legs { one: Duty::new(3), two: Duty::FULL },
        positions: Legs { one: Steps::new(-5), two: Steps::new(10_093) },
        readings:  Some(READINGS),
        speeds:    Legs { one: Speed::new(-50), two: Speed::new(593) },
        wait:      Some(7),
        worked:    150,
    };

    #[test]
    fn each_message_arrives() {
        let height = Some(Height::from_tenths(7_205));
        for reply in [
            Reply::Done,
            Reply::Invalid,
            Reply::Started(Ticket::new(0xFFFE)),
            Reply::Identity(Identity {
                firmware: [1, 2, 3],
                highest:  Height::from_tenths(12_600),
                lowest:   Height::from_tenths(6_200),
                protocol: 1,
                reset:    0x14,
            }),
            Reply::Status(Status::default()),
            Reply::Status(Status {
                activity: Activity::Moving(Direction::Up),
                fault: Some(Fault::Stall(Leg::Two)),
                height,
                is_hot: true,
                is_slowed: false,
                last: Some((Ticket::new(7), Outcome::Refused(Refusal::Hot))),
            }),
            Reply::Settings(Settings {
                lock:        Lock::Locked,
                lowest:      None,
                highest:     height,
                presets:     [None, height, None, height],
                sensitivity: Sensitivity::Medium,
                speed:       Share::LEAST,
                descent:     Share::LEAST,
            }),
            Reply::Diagnosis(DIAGNOSIS),
            Reply::Diagnosis(Diagnosis { readings: None, wait: None, ..DIAGNOSIS }),
            Reply::Metrics(Metrics {
                extremes: Extremes {
                    crooked:     9,
                    currents:    Legs { one: Milliamperes::new(1), two: Milliamperes::new(2) },
                    supply:      None,
                    temperature: Temperature::from_tenths(3),
                },
                lifetime: Lifetime {
                    distance:  70_000,
                    faults:    2,
                    homings:   3,
                    movements: 80_000,
                    obstacles: 5,
                    worked:    90_000,
                },
                traffic:  Traffic { damaged: 1, received: 100_000 },
                uptime:   1_000_000,
            }),
            Reply::Incident(1, None),
            Reply::Incident(0, Some(Incident { at: 77_777, fault: Fault::Crooked, height, readings: READINGS })),
        ] {
            let packet = reply.to_packet(UNASKED);
            assert_eq!(Reply::from_packet(&packet), Some(reply), "{reply:?}");
            assert!(packet.to_frame(&mut Software::default()).is_some(), "{reply:?} finds room");
        }
    }
}
