//! Filters of the slow inputs with the samples of the original firmware.

use ecam_model::{
    observation::{Accessory, Inputs},
    time::Millis,
};

/// Interval of the samples of tank and grounds container in milliseconds.
const PRESENCE: u32 = 2;
/// Interval of the samples of the home switch in milliseconds.
const HOME: u32 = 1;
/// Interval of the samples of the upper switch in milliseconds. The learned
/// stroke depends on its delay.
const PRESSURE: u32 = 15;
/// Interval of the samples of the accessory in milliseconds.
const CODE: u32 = 10;
/// Interval of the samples of water level and power key in milliseconds.
const WATER: u32 = 50;

/// Samples of the key: four while it is pressed, then four after it.
const CLICK: u8 = 0x0F;
/// Last four samples of an input.
const RECENT: u8 = 0x0F;
/// Bits that a high sample of the water level sets.
const STEADY: u32 = 0x0001_FFFF;

/// Raw levels, `true` for high.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each input is a pin of its own")]
pub struct Levels {
    /// PB14, PB10, PB11 and PA8: accessory, `None` without a steady auxiliary
    /// supply. The last accessory stays then.
    pub codes: Option<[bool; 4]>,
    /// Upper switch of the brew unit, high under pressure.
    pub pb1:   bool,
    /// Usually high.
    pub pb12:  bool,
    /// Water level, high if it is low.
    pub pb13:  bool,
    /// Home switch of the brew unit, low at home.
    pub pb2:   bool,
    /// Water tank, low if it is in place.
    pub pc6:   bool,
    /// Grounds container, low if it is in place.
    pub pc7:   bool,
    /// Power key, low while it is pressed.
    pub pf1:   bool,
}

/// Last eight samples of an input, the newest in the lowest bit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct History(u8);

impl History {
    /// Get the level if the last four samples are equal.
    const fn level(self) -> Option<bool> {
        match self.0 & RECENT {
            0 => Some(false),
            RECENT => Some(true),
            _ => None,
        }
    }

    /// Take a sample.
    fn update(&mut self, sample: bool) { self.0 = self.0.wrapping_shl(1) | u8::from(sample); }
}

/// Level of the water, high after 16 samples and low after 32.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Water {
    /// Last level.
    is_high: bool,
    /// Samples since the last change with the tank in place.
    proof:   u32,
    /// Last samples, in which a high one also fills the 16 below it.
    samples: u32,
}

impl Water {
    /// Whether the level has been steady with the tank in place.
    const fn is_sure(self) -> bool { self.proof == u32::MAX }

    /// Take a sample.
    const fn update(&mut self, sample: bool, has_tank: bool) {
        let earlier = self.samples.wrapping_shl(1);
        self.samples = if sample { earlier | STEADY } else { earlier };
        self.proof = if has_tank { self.proof.wrapping_shl(1) | STEADY } else { 0 };
        match self.samples {
            0 => self.is_high = false,
            u32::MAX => self.is_high = true,
            _ => self.proof = 0,
        }
    }
}

/// Clock of the samples of an input.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Pace(Option<Millis>);

impl Pace {
    /// Whether a sample is due `interval` ms after the last one.
    fn is_due(&mut self, now: Millis, interval: u32) -> bool {
        let is_due = self.0.is_none_or(|last| now.since(last) >= interval);
        if is_due {
            self.0 = Some(now);
        }
        is_due
    }
}

/// Presence of a part whose input is high, or carries half waves, without it.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Presence {
    /// Evidence that the part is missing.
    missing: u8,
}

impl Presence {
    /// Fall of the evidence with a low sample.
    const FALL: u8 = 1;
    /// Evidence from which a high sample adds nothing.
    const MOST: u8 = 51;
    /// Rise of the evidence with a high sample.
    const RISE: u8 = 5;
    /// Evidence above which the part is missing.
    const THRESHOLD: u8 = 25;

    /// Whether the part is in place.
    const fn is_present(&self) -> bool { self.missing <= Self::THRESHOLD }

    /// Take a sample.
    const fn update(&mut self, sample: bool) {
        self.missing = match sample {
            true if self.missing < Self::MOST => self.missing.saturating_add(Self::RISE),
            true => self.missing,
            false => self.missing.saturating_sub(Self::FALL),
        };
    }
}

/// Clocks of all samples.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Paces {
    /// Accessory.
    code:     Pace,
    /// Home switch.
    home:     Pace,
    /// Tank and grounds container.
    presence: Pace,
    /// Upper switch.
    pressure: Pace,
    /// Water level and power key.
    water:    Pace,
}

/// Filters of the slow inputs. Tank and container are missing until the
/// opposite is certain.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Filters {
    /// Lines of the accessory.
    codes:     [History; 4],
    /// Grounds container.
    container: Presence,
    /// Tank below its full level.
    full:      Water,
    /// Home switch, high away from home.
    home:      History,
    /// Power key, high while it is released.
    key:       History,
    /// Low water.
    low:       Water,
    /// Clocks of the samples.
    paces:     Paces,
    /// Upper switch of the brew unit.
    pressure:  History,
    /// Water tank.
    tank:      Presence,
}

impl Filters {
    /// Take the samples that are due at `now` and get the filtered inputs.
    #[inline]
    pub fn sample(&mut self, now: Millis, levels: &Levels) -> Inputs {
        if self.paces.presence.is_due(now, PRESENCE) {
            self.tank.update(levels.pc6);
            self.container.update(levels.pc7);
        }
        let tank = self.tank.is_present();
        if self.paces.home.is_due(now, HOME) {
            self.home.update(levels.pb2);
        }
        if self.paces.pressure.is_due(now, PRESSURE) {
            self.pressure.update(levels.pb1);
        }
        if let Some(codes) = levels.codes
            && self.paces.code.is_due(now, CODE)
        {
            for (line, sample) in self.codes.iter_mut().zip(codes) {
                line.update(sample);
            }
        }
        if self.paces.water.is_due(now, WATER) {
            self.full.update(levels.pb12, tank);
            self.low.update(levels.pb13, tank);
            self.key.update(levels.pf1);
        }
        Inputs {
            accessory: accessory(self.codes.map(History::level)),
            container: self.container.is_present(),
            home: self.home.level() != Some(true),
            is_clicked: self.key.0 == CLICK,
            is_full_sure: self.full.is_sure(),
            is_low_sure: self.low.is_sure(),
            is_water_low: self.low.is_high,
            key: self.key.level() == Some(false),
            pb12: self.full.is_high,
            pressed: self.pressure.level() == Some(true),
            tank,
        }
    }
}

impl Default for Filters {
    #[inline]
    fn default() -> Self {
        Self {
            codes:     [History(u8::MAX); 4],
            container: Presence { missing: Presence::MOST },
            full:      Water { is_high: true, proof: 0, samples: u32::MAX },
            home:      History(u8::MAX),
            key:       History(u8::MAX),
            low:       Water::default(),
            paces:     Paces::default(),
            pressure:  History(0),
            tank:      Presence { missing: Presence::MOST },
        }
    }
}

/// Get the accessory with the steady levels `code` of PB14, PB10, PB11 and PA8.
const fn accessory(code: [Option<bool>; 4]) -> Accessory {
    match code {
        [Some(true) | None, ..] => Accessory::None,
        [Some(false), Some(false), Some(true), Some(true)] => Accessory::Spout,
        [Some(false), Some(true), Some(false), Some(false)] => Accessory::HotMilk,
        [Some(false), Some(true), Some(false), Some(true)] => Accessory::ColdMilk,
        [Some(false), Some(false), Some(false), Some(false)] => Accessory::HotMilkCleaning,
        [Some(false), Some(false), Some(false), Some(true)] => Accessory::ColdMilkCleaning,
        [Some(false), ..] => Accessory::Unknown,
    }
}

#[cfg(test)] mod tests;
