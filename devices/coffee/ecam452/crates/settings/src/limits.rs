//! Defaults and valid values of the parameters, by what they mean.

use crate::{id::Id, table::Width};
use core::ops::RangeInclusive;
use ecam_messages::setting::{AutoOff, Hardness, SWITCHED, Temperature};
use ecam_model::{
    settings::{Coasts, Contents, Grindings, Settings, Strokes},
    units::Milligrams,
};

/// Bit of [`Id::FLAGS`]: save energy.
pub const SAVING: u32 = 0x10;
/// Bit of [`Id::FLAGS`] that a reset keeps: the machine has a water filter.
pub const FILTERED: u32 = 0x80;
/// Bits of [`Id::FLAGS`] that are set by default and that nothing reads.
const UNREAD: u32 = 0x09;
/// Bit of [`Id::VARIANT`]: save energy by default.
pub const SAVING_VARIANT: u32 = 0x40;
/// Bit of [`Id::START`]: the machine has never been filled.
pub const NEW: u32 = 1;
/// Value of [`Id::START_RINSE`]: switching on rinses with water.
pub const RINSING: u32 = 1;

/// Default of each part of the identity, "0000".
const NAMELESS: u32 = u32::from_be_bytes(*b"0000");

/// Farthest coast of the brew unit in encoder edges.
const FARTHEST: u16 = 57;
/// Thickness of a grinding in encoder edges.
const THICKNESS: RangeInclusive<u16> = 10..=90;
/// Largest dose of a grinding.
const LARGEST: Milligrams = Milligrams::new(14_000);
/// Rate of a grinding in 1/256 encoder edges per 0.1 s.
const RATE: RangeInclusive<u16> = 1..=510;

/// Limits of a parameter.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Default.
    pub default: u32,
    /// Valid values.
    pub valid:   RangeInclusive<u32>,
}

impl Limits {
    /// Create for bits or a number in one byte.
    fn byte(default: u32) -> Self { Self { default, valid: 0..=u8::MAX.into() } }

    /// Get the limits of a setting that the user chooses.
    fn chosen(id: Id) -> Option<Self> {
        let known = Settings::default();
        Some(match id {
            // The code for the shortest time.
            Id::AUTO_OFF => Self::up_to(0, AutoOff::LAST.into()),
            Id::COFFEE_TEMPERATURE => Self::up_to(known.coffee_temperature.into(), Temperature::LAST.into()),
            Id::FLAGS => Self::byte(SWITCHED & !FILTERED | UNREAD),
            Id::HARDNESS => Self::up_to(known.hardness.into(), Hardness::LAST.into()),
            Id::RADIO => Self::byte(0),
            Id::START_RINSE => Self { default: RINSING, valid: 0..=RINSING },
            _ => return None,
        })
    }

    /// Get the limits of what the brew unit, the grinder and the tank teach.
    fn learned(id: Id) -> Option<Self> {
        let Coasts { missing, park, down: _, up: _ } = Coasts::default();
        let Grindings { doses: [dose, _], rate, thickness: [thickness, _], times: [time, _] } = Grindings::default();
        Some(match id {
            Id::COAST => Self::up_to(park, FARTHEST),
            _ if Id::COASTS.contains(&id) => Self::up_to(missing, FARTHEST),
            Id::EMPTY_STROKE | Id::FIRST_STROKE => Self::up_to(0, Strokes::FARTHEST),
            Id::GRINDING_RATE => Self::within(rate, RATE),
            _ if Id::GRINDING_DOSES.contains(&id) => Self::up_to(dose.get(), LARGEST.get()),
            _ if Id::GRINDING_THICKNESSES.contains(&id) => Self::within(thickness.into(), THICKNESS),
            _ if Id::GRINDING_TIMES.contains(&id) => Self::byte(time.into()),
            Id::RESERVE => {
                let most = Contents::MOST.parameter();
                Self::within(Contents::default().parameter(), Contents::LEAST.parameter()..=most)
            },
            Id::STROKE_AVERAGE => Self::up_to(0, Strokes::MOST_AVERAGE),
            Id::TOLERANCE => Self::up_to(Strokes::MOST_TOLERANCE.into(), Strokes::MOST_TOLERANCE.into()),
            _ => return None,
        })
    }

    /// Get the limits of `id`, which has this `width`.
    pub fn of(id: Id, width: Width) -> Self {
        Self::chosen(id).or_else(|| Self::learned(id)).or_else(|| Self::state(id)).unwrap_or_else(|| {
            // Counters and values without a use.
            let most = match width {
                Width::Four => u32::MAX,
                Width::Two => u16::MAX.into(),
            };
            Self { default: 0, valid: 0..=most }
        })
    }

    /// Get the limits of what the machine knows about itself.
    fn state(id: Id) -> Option<Self> {
        Some(match id {
            Id::FAULT | Id::FILLED | Id::GROUNDS_PERCENT | Id::GROUNDS_PORTIONS => Self::byte(0),
            Id::START => Self::byte(NEW),
            Id::VARIANT => Self::byte(SAVING_VARIANT),
            _ if Id::IDENTITY.contains(&id) => Self { default: NAMELESS, valid: 0..=u32::MAX },
            _ => return None,
        })
    }

    /// Create for the values from 0 to `most`.
    fn up_to(default: u16, most: u16) -> Self { Self::within(default, 0..=most) }

    /// Create for the values in `valid`.
    fn within(default: u16, valid: RangeInclusive<u16>) -> Self {
        let (least, most) = valid.into_inner();
        Self { default: default.into(), valid: least.into()..=most.into() }
    }
}
