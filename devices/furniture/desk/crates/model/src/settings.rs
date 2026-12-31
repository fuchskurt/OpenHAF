//! Settings of the desk.

use crate::units::Height;

/// Number of presets.
pub const PRESETS: usize = 4;

/// Preset of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slot(u8);

impl Slot {
    /// All presets.
    pub const ALL: [Self; PRESETS] = [Self(0), Self(1), Self(2), Self(3)];
    /// First preset.
    pub const FIRST: Self = Self(0);

    /// Get the index, 0 to 3.
    #[inline]
    #[must_use = "the index is only read"]
    pub const fn get(self) -> u8 { self.0 }

    /// Create from an index, `None` beyond the last preset.
    #[inline]
    #[must_use = "the preset is only made"]
    pub fn new(index: u8) -> Option<Self> { (usize::from(index) < PRESETS).then_some(Self(index)) }
}

/// Force at which the desk takes a resistance for an obstacle.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sensitivity {
    /// The least force.
    #[default]
    High,
    /// The most force.
    Low,
    /// Between both.
    Medium,
}

/// Whether the desk may move.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lock {
    /// It may not.
    Locked,
    /// It may.
    #[default]
    Open,
}

/// Share of the full speed in percent.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Share(u8);

impl Share {
    /// Full speed.
    pub const FULL: Self = Self(100);
    /// Lowest share.
    pub const LEAST: Self = Self(17);

    /// Get the percent.
    #[inline]
    #[must_use = "the share is only read"]
    pub const fn get(self) -> u8 { self.0 }

    /// Create from percent, `None` beyond [`Self::LEAST`] and [`Self::FULL`].
    #[inline]
    #[must_use = "the share is only made"]
    pub fn new(percent: u8) -> Option<Self> {
        (Self::LEAST.0..=Self::FULL.0).contains(&percent).then_some(Self(percent))
    }
}

impl Default for Share {
    #[inline]
    fn default() -> Self { Self::FULL }
}

/// Settings of the user.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Settings {
    /// Highest speed downwards, if it is lower than `speed`.
    pub descent:     Share,
    /// Highest height, `None` for the end of the travel.
    pub highest:     Option<Height>,
    /// Whether the desk may move.
    pub lock:        Lock,
    /// Lowest height, `None` for the end of the travel.
    pub lowest:      Option<Height>,
    /// Stored heights.
    pub presets:     [Option<Height>; PRESETS],
    /// Force of the obstacle detection.
    pub sensitivity: Sensitivity,
    /// Highest speed.
    pub speed:       Share,
}

impl Settings {
    /// Get the height of a preset.
    #[inline]
    #[must_use = "the height is only read"]
    pub fn preset(&self, slot: Slot) -> Option<Height> { self.presets.get(usize::from(slot.0)).copied().flatten() }

    /// Set or clear a preset.
    #[inline]
    pub fn store(&mut self, slot: Slot, height: Option<Height>) {
        if let Some(place) = self.presets.get_mut(usize::from(slot.0)) {
            *place = height;
        }
    }
}
