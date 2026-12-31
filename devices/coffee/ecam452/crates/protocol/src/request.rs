//! Requests of the control board.

use crate::check::{Check, xor};

/// Header of a frame of the control board inside of its own ones.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Header {
    /// Request of the control board itself.
    Board,
    /// Request with a CRC, which cannot let the radio module control the
    /// machine.
    Crc,
    /// Management of the radio module.
    Module,
    /// Request with a CRC and a plain answer.
    Service,
    /// Request with an exclusive or.
    Xor,
}

impl Header {
    /// Code of a request with a CRC.
    pub const CRC: u8 = 0x0D;

    /// Get the header of the answer.
    pub const fn answer(self) -> u8 {
        match self {
            Self::Board => 0xB0,
            Self::Crc => 0xD0,
            Self::Module => 0x0C,
            Self::Service => 0x0B,
            Self::Xor => 0xA0,
        }
    }

    /// Get the header with the code `byte`.
    pub const fn new(byte: u8) -> Option<Self> {
        match byte {
            0x0A => Some(Self::Xor),
            0x0B => Some(Self::Board),
            Self::CRC => Some(Self::Crc),
            0xB0 => Some(Self::Service),
            0xC0 => Some(Self::Module),
            _ => None,
        }
    }
}

/// Content of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Packet<'bytes> {
    /// Bytes behind the subcode.
    pub data:    &'bytes [u8],
    /// First byte.
    pub header:  u8,
    /// Operation.
    pub opcode:  u8,
    /// Subcode, which selects the board that answers.
    pub subcode: u8,
}

impl<'bytes> Packet<'bytes> {
    /// Get the content of a frame inside of a frame of the control board. The
    /// check value of the outer frame covers it.
    pub fn from_inner(bytes: &'bytes [u8]) -> Option<Self> {
        let &[header, last, _, subcode, ..] = bytes else { return None };
        let frame = bytes.get(..=usize::from(last))?;
        let (&value, short) = frame.split_last()?;
        // Without a CRC, a zero may follow the check value.
        let is_short = answer_check(header, subcode) == Check::Xor && xor(short) == value;
        let content = if is_short { short } else { frame.split_last_chunk::<2>()?.0 };
        Self::new(content)
    }

    /// Get the parts of `content`, the bytes in front of the check value.
    fn new(content: &'bytes [u8]) -> Option<Self> {
        let (&[header, _, opcode, subcode], data) = content.split_first_chunk()?;
        Some(Self { data, header, opcode, subcode })
    }
}

/// Request that this board answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    /// Values of consecutive external identifiers.
    Read {
        /// Number of values.
        count: u8,
        /// First external identifier.
        first: u16,
    },
    /// Set a value.
    Write {
        /// External identifier.
        external: u16,
        /// Value.
        value:    u32,
    },
}

impl Request {
    /// Get the request in `packet`. Its header does not matter.
    pub const fn new(packet: Packet<'_>) -> Option<Self> {
        match (packet.opcode, packet.data) {
            (0x90, &[id1, id0, v3, v2, v1, v0, ..]) => Some(Self::Write {
                external: u16::from_be_bytes([id1, id0]),
                value:    u32::from_be_bytes([v3, v2, v1, v0]),
            }),
            // It gets consecutive values for the statistics, too.
            (0x95 | 0xA1 | 0xA2, &[id1, id0, count, ..]) => {
                Some(Self::Read { count, first: u16::from_be_bytes([id1, id0]) })
            },
            _ => None,
        }
    }
}

/// Get the check value of an answer with `header` and `subcode`.
const fn answer_check(header: u8, subcode: u8) -> Check {
    match (header, subcode) {
        (0x0A | 0xA0, _) => Check::Xor,
        (0x0D | 0xD0, _) | (_, 0xBF) => Check::Crc,
        _ => Check::Xor,
    }
}
