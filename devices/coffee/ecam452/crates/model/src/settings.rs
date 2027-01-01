//! Settings and learned values from the EEPROM of the machine.

use crate::units::{Milligrams, Millilitres};

/// Lowest position in which the upper switch can report pressure.
const LOWEST: u16 = 345;
/// Highest empty stroke.
const HIGHEST: u16 = 491;
/// Least tolerance of the empty stroke.
const LEAST_TOLERANCE: u8 = 3;
/// Most tolerance of the empty stroke.
const MOST_TOLERANCE: u8 = 14;
/// Most strokes of the mean.
const STROKES: u8 = 8;
/// Most values of the mean of the tank.
const TANKS: u8 = 4;
/// Least and most learned content of the tank between both levels.
const TANK: (u16, u16) = (560, 860);

/// Distances in encoder edges that the brew unit moves on after its motor is
/// off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Coasts {
    /// Down to a position, parameter 0x2C.
    pub down:    u16,
    /// Down to the position for the removal after a missing pressure, parameter
    /// 0x2B.
    pub missing: u16,
    /// Down to the position for the removal, parameter 0x2A.
    pub park:    u16,
    /// Up to a position, parameter 0x2D.
    pub up:      u16,
}

impl Default for Coasts {
    #[inline]
    fn default() -> Self { Self { down: 17, missing: 17, park: 14, up: 17 } }
}

/// Last two grindings, from which the grinder calculates its time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Grindings {
    /// Doses.
    pub doses:     [Milligrams; 2],
    /// Last rate in 1/256 encoder edges per 0.1 s.
    pub rate:      u16,
    /// Thicknesses in encoder edges.
    pub thickness: [u8; 2],
    /// Times in tenths of a second.
    pub times:     [u8; 2],
}

impl Grindings {
    /// Thickness in 1/256 encoder edges at which the grinding of a single dose
    /// ends, less than the strength 5 asks for.
    pub const MOST_SINGLE: u32 = 11_160;
}

impl Default for Grindings {
    #[inline]
    fn default() -> Self { Self { doses: [Milligrams::new(10_500); 2], rate: 180, thickness: [44; 2], times: [62; 2] } }
}

/// Learned empty strokes of the brew unit in encoder edges.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Strokes {
    /// Number of the values in the sum, parameter 0x0E.
    pub count:     u8,
    /// First stroke, parameter 0x0F.
    pub first:     u16,
    /// Sum of the larger strokes, parameter 0x0E.
    pub sum:       u16,
    /// Distance beyond the stroke in which the switch has to report, parameter
    /// 0x0C.
    pub tolerance: u8,
    /// Empty stroke, parameter 0x0D.
    pub top:       u16,
}

impl Strokes {
    /// Learn a `position` without coffee. The stroke follows larger positions
    /// only.
    #[inline]
    #[must_use = "the strokes are only computed"]
    pub fn learned(self, position: u16) -> Self {
        if position <= self.top || position >= HIGHEST {
            return self;
        }
        let (count, sum) = if self.count < STROKES {
            (self.count.saturating_add(1), self.sum.saturating_add(position))
        } else {
            (self.count, self.sum.saturating_add(position).saturating_sub(self.top))
        };
        let top = sum.checked_div(count.into()).unwrap_or(self.top);
        let most = tolerance(self.first);
        let rest = top.checked_sub(self.first).and_then(|grown| u16::from(most).checked_sub(grown));
        let left = rest.filter(|&edges| edges > LEAST_TOLERANCE.into());
        let tolerance = left.map_or(LEAST_TOLERANCE, u16::saturating_cast);
        Self { count, first: self.first, sum, tolerance, top }
    }

    /// Begin with the first `position` without coffee, `None` if no empty unit
    /// can have it.
    #[inline]
    #[must_use = "the strokes are only made"]
    pub fn new(position: u16) -> Option<Self> {
        (LOWEST..=HIGHEST).contains(&position).then(|| Self {
            count:     0,
            first:     position,
            sum:       0,
            tolerance: tolerance(position),
            top:       position,
        })
    }
}

/// Learned content of the tank between the full and the low level, parameter
/// 0x13.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Contents {
    /// Number of the values in the sum.
    pub count: u8,
    /// Sum in millilitres.
    pub sum:   u16,
}

impl Contents {
    /// Create from the value of the parameter: the number in the upper four
    /// bits, the sum below.
    #[inline]
    #[must_use = "the contents are only made"]
    pub const fn from_parameter(value: u16) -> Self {
        Self { count: value.wrapping_shr(12).saturating_cast(), sum: value & 0x0FFF }
    }

    /// Learn the content `used` from the full to the low level.
    #[inline]
    #[must_use = "the contents are only computed"]
    pub fn learned(self, used: Millilitres) -> Self {
        let (least, most) = TANK;
        let value = used.get().clamp(least, most);
        let (count, before) = if self.count < TANKS {
            (self.count.saturating_add(1), self.sum)
        } else {
            (self.count, self.sum.saturating_sub(self.mean().get()))
        };
        Self { count, sum: before.saturating_add(value) }
    }

    /// Get the mean.
    #[inline]
    #[must_use = "the mean is only computed"]
    pub fn mean(self) -> Millilitres { Millilitres::new(self.sum.checked_div(self.count.into()).unwrap_or(0)) }

    /// Get the value of the parameter.
    #[inline]
    #[must_use = "the value is only computed"]
    pub fn parameter(self) -> u16 { u16::from(self.count).wrapping_shl(12) | self.sum & 0x0FFF }
}

impl Default for Contents {
    #[inline]
    fn default() -> Self { Self { count: 1, sum: 710 } }
}

/// Outcome of writing changes to the EEPROM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Storage {
    /// Some changes could not be written.
    Failed,
    /// Changes are queued or being verified.
    Pending,
    /// The EEPROM could not be identified or read completely.
    ReadOnly,
    /// Two pages have each value.
    Stored,
}

/// Settings and learned values.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "each is a setting of its own")]
pub struct Settings {
    /// Minutes until the machine turns itself off.
    pub auto_off:           u16,
    /// Coasts of the brew unit.
    pub coasts:             Coasts,
    /// Coffee temperature, 0 low to 2 high.
    pub coffee_temperature: u8,
    /// Learned content of the tank.
    pub contents:           Contents,
    /// Counter of the water filter.
    pub filter:             u32,
    /// Last grindings.
    pub grindings:          Grindings,
    /// Content of the grounds container in encoder edges of thickness, full at
    /// 562.
    pub grounds:            u16,
    /// Water hardness, 0 soft to 3 hard.
    pub hardness:           u8,
    /// Whether the machine has a water filter.
    pub has_filter:         bool,
    /// Whether switching on rinses with water, parameter 0x1A.
    pub has_rinse:          bool,
    /// Whether a descaling has not been finished.
    pub is_descaling:       bool,
    /// Whether the next rinse is the first one after filling, parameter 0x04.
    pub is_first_rinse:     bool,
    /// Whether the machine has never been filled.
    pub is_new:             bool,
    /// Whether the radio module may control the machine.
    pub is_remote:          bool,
    /// Whether the boiler is cooler while the machine waits.
    pub is_saving:          bool,
    /// Whether the radio module is on.
    pub is_wireless:        bool,
    /// Counter of the water since the last descaling.
    pub scale:              u32,
    /// Progress of writes to the EEPROM.
    pub storage:            Storage,
    /// Learned empty strokes of the brew unit, `None` before the first one.
    pub strokes:            Option<Strokes>,
}

impl Settings {
    /// Get the empty stroke of the brew unit in encoder edges.
    #[inline]
    #[must_use = "the value is only read"]
    pub fn empty_stroke(&self) -> Option<u16> { self.strokes.map(|strokes| strokes.top) }
}

impl Default for Settings {
    #[inline]
    fn default() -> Self {
        Self {
            auto_off:           14,
            coasts:             Coasts::default(),
            coffee_temperature: 1,
            contents:           Contents::default(),
            filter:             0,
            grindings:          Grindings::default(),
            grounds:            0,
            hardness:           3,
            has_filter:         false,
            has_rinse:          true,
            is_descaling:       false,
            is_first_rinse:     false,
            is_new:             false,
            is_remote:          false,
            is_saving:          false,
            is_wireless:        false,
            scale:              0,
            storage:            Storage::Stored,
            strokes:            None,
        }
    }
}

/// Settings before and after a request has changed them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Change {
    /// Settings before the request.
    pub known: Settings,
    /// Settings after it.
    pub new:   Settings,
}

impl Change {
    /// Include an `earlier` change that nobody has taken yet.
    #[inline]
    #[must_use = "the earlier change is lost otherwise"]
    pub fn after(self, earlier: Option<Self>) -> Self {
        Self { known: earlier.map_or(self.known, |change| change.known), new: self.new }
    }
}

/// Get the tolerance of a unit with the first empty `stroke`. Both together do
/// not pass the highest stroke by more than the least tolerance.
fn tolerance(stroke: u16) -> u8 {
    HIGHEST.saturating_sub(stroke).clamp(LEAST_TOLERANCE.into(), MOST_TOLERANCE.into()).saturating_cast()
}

#[cfg(test)]
mod tests {
    use super::{Change, Contents, Settings, Strokes};
    use crate::units::Millilitres;

    #[test]
    fn the_empty_stroke_follows_larger_positions() {
        // First stroke, positions, and what the original learns from them.
        let mut strokes = Strokes { count: 0, first: 470, sum: 0, tolerance: 14, top: 470 };
        assert_eq!(Strokes::new(470), Some(strokes), "the first one");
        for (position, expected) in [
            (475, (475, 9, 1, 475)),
            (480, (477, 7, 2, 955)),
            (480, (478, 6, 3, 1_435)),
            (470, (478, 6, 3, 1_435)),
            (485, (480, 4, 4, 1_920)),
            (491, (480, 4, 4, 1_920)),
            (490, (482, 3, 5, 2_410)),
            (490, (483, 3, 6, 2_900)),
            (490, (484, 3, 7, 3_390)),
            (490, (485, 3, 8, 3_880)),
            (490, (485, 3, 8, 3_885)),
        ] {
            strokes = strokes.learned(position);
            let Strokes { count, first, sum, tolerance, top } = strokes;
            assert_eq!((top, tolerance, count, sum, first), (expected.0, expected.1, expected.2, expected.3, 470));
        }
    }

    #[test]
    fn two_quick_changes_lose_nothing() {
        let start = Settings { grounds: 300, ..Settings::default() };
        let middle = Settings { grounds: 0, ..start };
        let end = Settings { auto_off: 30, ..middle };
        let first = Change { known: start, new: middle };
        let second = Change { known: middle, new: end };
        assert_eq!(second.after(None), second, "alone");
        assert_eq!(second.after(Some(first)), Change { known: start, new: end }, "both");
    }

    #[test]
    fn only_a_plausible_position_begins() {
        assert_eq!(Strokes::new(344), None, "pressure below the lowest position");
        assert_eq!(Strokes::new(492), None, "beyond the highest one");
        for (position, tolerance) in [(345, 14), (477, 14), (478, 13), (488, 3), (489, 3), (491, 3)] {
            assert_eq!(Strokes::new(position).map(|known| known.tolerance), Some(tolerance), "{position}");
        }
    }

    #[test]
    fn the_content_of_the_tank_is_a_mean_of_four() {
        let mut contents = Contents::from_parameter(4_806);
        assert_eq!((contents, contents.mean()), (Contents::default(), Millilitres::new(710)), "the default");
        for (used, mean) in [(800, 755), (300, 690), (2_000, 732), (700, 724)] {
            contents = contents.learned(Millilitres::new(used));
            assert_eq!(contents.mean(), Millilitres::new(mean), "after {used} ml");
        }
        assert_eq!(contents, Contents::from_parameter(contents.parameter()), "both ways");
        assert_eq!(Contents::from_parameter(0).mean(), Millilitres::ZERO, "no value at all");
    }
}
