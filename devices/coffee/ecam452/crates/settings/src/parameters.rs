//! Table of all parameters.

#[cfg(test)] mod tests;

use crate::{
    id::Id,
    table::{BLOCKS, Block, COUNT, GROUPS, LIMITS, Span, VERSIONS, Width, group},
};
use core::{
    fmt::{Debug, Formatter, Result as Written},
    iter::once,
    mem,
    ops::RangeInclusive,
};
use ecam_model::{
    record::Record,
    settings::{Coasts, Contents, Grindings, Settings, Storage, Strokes},
    units::Milligrams,
};

/// Bit of [`Id::FLAGS`]: save energy.
const SAVING: u32 = 0x10;
/// Bit of [`Id::FLAGS`] that a reset keeps: the machine has a water filter.
const FILTERED: u32 = 0x80;
/// Bit of [`Id::VARIANT`]: save energy by default.
const SAVING_VARIANT: u32 = 0x40;
/// Bit of [`Id::RADIO`]: the module is on.
const WIRELESS: u32 = 1;

/// Bit of [`Id::RADIO`]: the module may control the machine.
pub const REMOTE: u32 = 2;

/// Bit of [`Id::START`]: the machine has never been filled.
const NEW: u32 = 1;
/// Bit of [`Id::FILLED`]: the next rinse is the first one after filling.
const UNRINSED: u32 = 1;
/// Value of [`Id::START_RINSE`]: switching on rinses with water.
const RINSING: u32 = 1;
/// Flag of [`Id::INTERRUPTED`]: a descaling has not been finished.
const UNFINISHED: u32 = 1;

/// Content of the grounds container that is full.
const GROUNDS_FULL: u32 = 562;
/// Largest valid value of [`Id::GROUNDS_PERCENT`].
const MOST_PERCENT: u32 = 255;
/// Grounds of a portion.
const PORTION: u32 = 59;
/// Water in counts of the filter until it is used up.
const FILTER_LIFE: u32 = 100_000;
/// Water in counts of the scale until the descaling, by hardness.
const SCALE_LIVES: [u32; 4] = [5_000_000, 2_600_000, 1_400_000, 800_000];

/// Tolerance of the brew unit without a learned empty stroke.
const TOLERANCE: u8 = 14;
/// Place of the number of strokes in [`Id::STROKE_AVERAGE`].
const STROKES: u16 = 0x1000;

/// Bit of [`Id::HARDNESS_HISTORY`]: the hardness once differed from its
/// default.
const HARDENED: u32 = 0x10;

/// Default of each part of the identity, "0000".
const NAMELESS: u32 = u32::from_be_bytes(*b"0000");
/// External identifier from which on all parameters are read-only.
const READ_ONLY: u16 = 3_000;
/// Identifier of the first version.
const VERSION: u16 = 6_000;

/// What the EEPROM contained.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::exhaustive_enums, reason = "the firmware reports each of them")]
pub enum Condition {
    /// All blocks.
    Complete,
    /// Some blocks; the others have their defaults.
    Partial,
    /// No parameters of this machine; all have their defaults.
    #[default]
    Unknown,
}

/// The value is outside of its limits, or the parameter must not change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::exhaustive_structs, reason = "there is nothing more to say")]
pub struct Refused;

/// Limits of a parameter.
struct Limits {
    /// Default.
    default: u32,
    /// Valid values.
    valid:   RangeInclusive<u32>,
}

/// Whether each group has changes.
pub(crate) type Changes = [bool; GROUPS];

/// Table of all parameters.
#[derive(Clone, PartialEq, Eq)]
pub struct Parameters {
    /// Changes that are not in the EEPROM.
    changes:   Changes,
    /// What the EEPROM contained.
    condition: Condition,
    /// Whether the EEPROM does not take the changes.
    is_faulty: bool,
    /// Values of all blocks.
    values:    [u32; COUNT],
}

impl Parameters {
    /// Apply a change by the program or the mechanics.
    ///
    /// # Errors
    ///
    /// Returns an error if the parameter must not change or the value is
    /// outside of its limits.
    #[inline]
    pub fn apply(&mut self, record: Record) -> Result<(), Refused> {
        match record {
            Record::Add(parameter, count) => {
                let (id, limits) = changeable(parameter.get())?;
                self.put(id, self.get(id).saturating_add(count).min(*limits.valid.end()));
            },
            Record::ClearBits(parameter, mask) => {
                let (id, limits) = changeable(parameter.get())?;
                self.put_valid(id, self.get(id) & !mask, &limits)?;
            },
            Record::Coasts(Coasts { down, missing, park, up }) => {
                self.keep(once((Id::COAST, park)).chain(Id::COASTS.into_iter().zip([missing, down, up])));
            },
            Record::Contents(contents) => self.keep(once((Id::RESERVE, contents.parameter()))),
            Record::Grindings(grindings) => self.keep_grindings(&grindings),
            Record::Restore => self.restore(),
            Record::Set(parameter, value) => {
                let (id, limits) = changeable(parameter.get())?;
                self.put_valid(id, value, &limits)?;
            },
            Record::SetBits(parameter, mask) => {
                let (id, limits) = changeable(parameter.get())?;
                self.put_valid(id, self.get(id) | mask, &limits)?;
            },
            Record::Strokes(strokes) => self.keep_strokes(strokes)?,
        }
        self.derive();
        Ok(())
    }

    /// Values that change the program, without the counters it updates itself.
    #[inline]
    #[must_use = "compare before and after applying a record"]
    pub fn choices(&self) -> [u32; 9] {
        [
            Id::AUTO_OFF,
            Id::COFFEE_TEMPERATURE,
            Id::FLAGS,
            Id::START_RINSE,
            Id::HARDNESS,
            Id::INTERRUPTED,
            Id::FILLED,
            Id::START,
            Id::RADIO,
        ]
        .map(|id| self.get(id))
    }

    /// Get the learned coasts of the brew unit.
    fn coasts(&self) -> Coasts {
        let park = self.get(Id::COAST).saturating_cast();
        let [missing, down, up] = Id::COASTS.map(|id| self.get(id).saturating_cast());
        Coasts { down, missing, park, up }
    }

    /// Get what the EEPROM contained.
    #[inline]
    #[must_use = "the condition is only read"]
    pub const fn condition(&self) -> Condition { self.condition }

    /// Set the values that follow from others.
    pub(crate) fn derive(&mut self) {
        if self.get(Id::FLAGS) & FILTERED == 0 {
            self.put(Id::FILTER, 0);
        }
        let limit = usize::try_from(self.get(Id::HARDNESS)).ok().and_then(|hardness| SCALE_LIVES.get(hardness));
        let hardness = self.get(Id::HARDNESS);
        let is_default = hardness == limits(Id::HARDNESS, Width::Two).default;
        let past = (self.get(Id::HARDNESS_HISTORY) & HARDENED) | hardness | if is_default { 0 } else { HARDENED };
        for (id, value) in [
            (Id::HARDNESS_HISTORY, past),
            (Id::FILTER_PERCENT, percent(self.get(Id::FILTER), FILTER_LIFE)),
            (Id::SCALE_PERCENT, limit.map_or(0, |&life| percent(self.get(Id::SCALE), life))),
        ] {
            self.put(id, value);
        }
    }

    /// Set the share and the rest of the grounds container, as the start does.
    pub(crate) fn derive_grounds(&mut self) {
        let grounds = self.get(Id::GROUNDS);
        let rest = GROUNDS_FULL.saturating_sub(grounds);
        let portions = if rest == 0 { 0 } else { rest.wrapping_div(PORTION).saturating_add(1) };
        self.put(Id::GROUNDS_PERCENT, percent(grounds, GROUNDS_FULL).min(MOST_PERCENT));
        self.put(Id::GROUNDS_PORTIONS, portions);
    }

    /// Get a number that differs after nearly every change of a value.
    #[inline]
    #[must_use = "the number is only computed"]
    pub fn digest(&self) -> u32 { self.values.iter().fold(0, |sum: u32, &value| sum.rotate_left(1) ^ value) }

    /// Replace the values of `span`, by the default for one outside of its
    /// limits.
    fn fill(&mut self, span: Span, values: impl Iterator<Item = u32>) {
        let places = self.values.iter_mut().skip(span.start.into()).take(span.count.into());
        for ((into, value), id) in places.zip(values).zip(span.first..) {
            let limits = limits(Id::new(id), span.width);
            *into = if limits.valid.contains(&value) { value } else { limits.default };
        }
    }

    /// Get the value of `id`, 0 if it is unknown.
    #[inline]
    #[must_use = "the value is only read"]
    pub fn get(&self, id: Id) -> u32 {
        if let Some((_, place)) = place(id) {
            return self.values.get(place).copied().unwrap_or_default();
        }
        let version = id.get().checked_sub(VERSION).and_then(|number| VERSIONS.get(usize::from(number)));
        version.copied().unwrap_or_default().into()
    }

    /// Get the last grindings, the defaults if one of them is empty.
    fn grindings(&self) -> Grindings {
        let grindings = Grindings {
            doses:     Id::GRINDING_DOSES.map(|id| Milligrams::new(self.get(id).saturating_cast())),
            rate:      self.get(Id::GRINDING_RATE).saturating_cast(),
            thickness: Id::GRINDING_THICKNESSES.map(|id| self.get(id).saturating_cast()),
            times:     Id::GRINDING_TIMES.map(|id| self.get(id).saturating_cast()),
        };
        if grindings.times.contains(&0) || grindings.doses.contains(&Milligrams::default()) {
            Grindings::default()
        } else {
            grindings
        }
    }

    /// Whether there are changes for the EEPROM.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn has_changes(&self) -> bool { self.changes.contains(&true) }

    /// Whether changes do not reach the EEPROM.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn is_faulty(&self) -> bool { self.is_faulty || self.condition != Condition::Complete }

    /// Set learned `values`, limited to what the original accepts.
    fn keep(&mut self, values: impl Iterator<Item = (Id, u16)>) {
        for (id, value) in values {
            let (least, most) = limits(id, Width::Two).valid.into_inner();
            self.put(id, u32::from(value).max(least).min(most));
        }
    }

    /// Set the learned grindings.
    fn keep_grindings(&mut self, grindings: &Grindings) {
        let Grindings { doses, rate, thickness, times } = *grindings;
        let values = Id::GRINDING_DOSES
            .into_iter()
            .zip(doses.map(Milligrams::get))
            .chain([(Id::GRINDING_RATE, rate)])
            .chain(Id::GRINDING_THICKNESSES.into_iter().zip(thickness.map(u16::from)))
            .chain(Id::GRINDING_TIMES.into_iter().zip(times.map(u16::from)));
        self.keep(values);
    }

    /// Set the learned empty strokes, 0 to learn them again.
    fn keep_strokes(&mut self, strokes: Option<Strokes>) -> Result<(), Refused> {
        let zero = Strokes { count: 0, first: 0, sum: 0, tolerance: TOLERANCE, top: 0 };
        let Strokes { count, first, sum, tolerance, top } = strokes.unwrap_or(zero);
        let average = u16::from(count).saturating_mul(STROKES) | sum & 0x0FFF;
        let parts = [
            (Id::EMPTY_STROKE, top),
            (Id::FIRST_STROKE, first),
            (Id::STROKE_AVERAGE, average),
            (Id::TOLERANCE, tolerance.into()),
        ];
        if parts.into_iter().any(|(id, value)| !limits(id, Width::Two).valid.contains(&value.into())) {
            return Err(Refused);
        }
        self.keep(parts.into_iter());
        Ok(())
    }

    /// Replace the values of the group with this `number` by `data` from the
    /// EEPROM.
    pub(crate) fn load_group(&mut self, number: u8, data: &[u8]) {
        let Some(span) = group(number) else { return };
        match span.width {
            Width::Four => self.fill(span, data.as_chunks().0.iter().copied().map(u32::from_le_bytes)),
            Width::Two => self.fill(span, data.as_chunks().0.iter().map(|&word| u16::from_le_bytes(word).into())),
        }
    }

    /// Set the value of `id` without a check.
    fn put(&mut self, id: Id, value: u32) {
        let Some((block, place)) = place(id) else { return };
        let Some(into) = self.values.get_mut(place).filter(|into| **into != value) else { return };
        *into = value;
        let skipped =
            id.get().saturating_sub(block.span.first).checked_div(block.span.width.share()).unwrap_or_default();
        for change in self.changes.iter_mut().skip(u16::from(block.group).saturating_add(skipped).into()).take(1) {
            *change = true;
        }
    }

    /// Set the value of `id` if it is within `limits`.
    fn put_valid(&mut self, id: Id, value: u32, limits: &Limits) -> Result<(), Refused> {
        if !limits.valid.contains(&value) {
            return Err(Refused);
        }
        self.put(id, value);
        Ok(())
    }

    /// Get the value of an `external` identifier, 0 if it is unknown.
    #[inline]
    #[must_use = "the value is only read"]
    pub fn read(&self, external: u16) -> u32 { Id::from_external(external).map_or(0, |id| self.get(id)) }

    /// Set the settings of the user to their defaults.
    #[inline]
    pub fn restore(&mut self) {
        // Write all groups even when a previous reset only changed RAM.
        self.changes.fill(true);
        let flags = self.get(Id::FLAGS);
        for id in [Id::HARDNESS, Id::COFFEE_TEMPERATURE, Id::AUTO_OFF, Id::RADIO, Id::FLAGS] {
            if let Some((block, _)) = place(id) {
                self.put(id, limits(id, block.span.width).default);
            }
        }
        let is_saving = self.get(Id::VARIANT) & SAVING_VARIANT != 0;
        let default = self.get(Id::FLAGS) & !(SAVING | FILTERED);
        let kept = default | (flags & FILTERED) | if is_saving { SAVING } else { 0 };
        self.put(Id::FLAGS, kept);
        self.derive();
    }

    /// Set the value of `id`.
    ///
    /// # Errors
    ///
    /// Returns an error if the parameter is unknown or read-only or the value
    /// is outside of its limits.
    #[inline]
    pub fn set(&mut self, id: Id, value: u32) -> Result<(), Refused> {
        let (block, _) = place(id).ok_or(Refused)?;
        if !limits(id, block.span.width).valid.contains(&value) {
            return Err(Refused);
        }
        self.put(id, value);
        self.derive();
        Ok(())
    }

    /// Set what the EEPROM contained.
    pub(crate) const fn set_condition(&mut self, condition: Condition) { self.condition = condition; }

    /// Set whether the EEPROM does not take the changes.
    pub(crate) const fn set_faulty(&mut self, is_faulty: bool) { self.is_faulty = is_faulty; }

    /// Get the settings of the machine.
    #[inline]
    #[must_use = "the settings are only read"]
    pub fn settings(&self) -> Settings {
        let radio = self.get(Id::RADIO);
        Settings {
            auto_off:           match self.get(Id::AUTO_OFF) {
                1 => 29,
                2 => 59,
                3 => 179,
                _ => 14,
            },
            coasts:             self.coasts(),
            coffee_temperature: self.get(Id::COFFEE_TEMPERATURE).saturating_cast(),
            contents:           Contents::from_parameter(self.get(Id::RESERVE).saturating_cast()),
            filter:             self.get(Id::FILTER),
            grindings:          self.grindings(),
            grounds:            self.get(Id::GROUNDS).saturating_cast(),
            has_filter:         self.get(Id::FLAGS) & FILTERED != 0,
            has_rinse:          self.get(Id::START_RINSE) == RINSING,
            hardness:           self.get(Id::HARDNESS).saturating_cast(),
            is_descaling:       self.get(Id::INTERRUPTED) == UNFINISHED,
            is_first_rinse:     self.get(Id::FILLED) & UNRINSED != 0,
            is_new:             self.get(Id::START) & NEW != 0,
            is_remote:          radio & REMOTE != 0,
            is_saving:          self.get(Id::FLAGS) & SAVING != 0,
            is_wireless:        radio & WIRELESS != 0,
            scale:              self.get(Id::SCALE),
            storage:            if self.condition == Condition::Complete { Storage::Stored } else { Storage::ReadOnly },
            strokes:            self.strokes(),
        }
    }

    /// Write the values of `span` into `data`.
    pub(crate) fn store(&self, span: Span, data: &mut [u8]) {
        let values = self.values.iter().copied().skip(span.start.into()).take(span.count.into());
        let places = data.iter_mut();
        match span.width {
            Width::Four => places.zip(values.flat_map(u32::to_le_bytes)).for_each(|(into, byte)| *into = byte),
            Width::Two => places
                .zip(values.flat_map(|value| value.saturating_cast::<u16>().to_le_bytes()))
                .for_each(|(into, byte)| *into = byte),
        }
    }

    /// Get the learned empty strokes, `None` before the first one.
    fn strokes(&self) -> Option<Strokes> {
        let average: u16 = self.get(Id::STROKE_AVERAGE).saturating_cast();
        let top = self.get(Id::EMPTY_STROKE).saturating_cast();
        (top != 0).then(|| Strokes {
            count: average.wrapping_shr(12).saturating_cast(),
            first: self.get(Id::FIRST_STROKE).saturating_cast(),
            sum: average & 0x0FFF,
            tolerance: self.get(Id::TOLERANCE).saturating_cast(),
            top,
        })
    }

    /// Get the changes since the last call.
    pub(crate) const fn take_changes(&mut self) -> Changes { mem::replace(&mut self.changes, [false; GROUPS]) }

    /// Set the value of an `external` identifier at the request of another
    /// board, and get its identifier.
    ///
    /// # Errors
    ///
    /// Returns an error if the parameter is unknown or read-only, or if the
    /// value is outside of its limits.
    #[inline]
    pub fn write(&mut self, external: u16, value: u32) -> Result<Id, Refused> {
        let id = Id::from_external(external).ok_or(Refused)?;
        if external >= READ_ONLY || id.is_magic() {
            return Err(Refused);
        }
        self.set(id, value)?;
        Ok(id)
    }
}

/// The values stay out of the output, as they contain the serial number.
impl Debug for Parameters {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> Written {
        f.debug_struct("Parameters").field("condition", &self.condition).finish_non_exhaustive()
    }
}

impl Default for Parameters {
    #[inline]
    fn default() -> Self {
        let mut parameters =
            Self { changes: [false; GROUPS], condition: Condition::Unknown, is_faulty: false, values: [0; COUNT] };
        for block in &BLOCKS {
            let defaults = (block.span.first..).map(|id| limits(Id::new(id), block.span.width).default);
            parameters.fill(block.span, defaults);
        }
        parameters.derive();
        parameters.derive_grounds();
        parameters.changes = [false; GROUPS];
        parameters
    }
}

/// Get the identifier and the limits of the parameter `number`, which must not
/// belong to the identification or the identity.
fn changeable(number: u16) -> Result<(Id, Limits), Refused> {
    let id = Id::new(number);
    let (block, _) = place(id).ok_or(Refused)?;
    if id.is_magic() || Id::IDENTITY.contains(&id) {
        return Err(Refused);
    }
    Ok((id, limits(id, block.span.width)))
}

/// Get the limits of `id` in a block of `width`.
fn limits(id: Id, width: Width) -> Limits {
    if Id::IDENTITY.contains(&id) {
        return Limits { default: NAMELESS, valid: 0..=u32::MAX };
    }
    let row = LIMITS.into_iter().find(|&[first, last, ..]| (first..=last).contains(&id.get()));
    if let Some([_, _, default, least, most]) = row {
        return Limits { default: default.into(), valid: least.into()..=most.into() };
    }
    let most = match width {
        Width::Four => u32::MAX,
        Width::Two => u16::MAX.into(),
    };
    Limits { default: 0, valid: 0..=most }
}

/// Get `part` in percent of `whole`, at most what a parameter of 16 bits takes.
fn percent(part: u32, whole: u32) -> u32 {
    let share = u64::from(part).saturating_mul(100).checked_div(whole.into()).unwrap_or_default();
    share.saturating_cast::<u16>().into()
}

/// Get the block of `id` and the place of its value.
fn place(id: Id) -> Option<(&'static Block, usize)> {
    BLOCKS.iter().find_map(|block| {
        let offset = id.get().checked_sub(block.span.first).filter(|&offset| offset < block.span.count)?;
        Some((block, block.span.start.saturating_add(offset).into()))
    })
}
