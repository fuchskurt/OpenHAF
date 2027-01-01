//! Tones for what happens.
#![cfg_attr(feature = "surface", expect(clippy::non_ascii_literal, reason = "the display has German words"))]

#[cfg(feature = "surface")]
use crate::words::Words;

/// Event with a tone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// Something has to be done at once.
    Alarm,
    /// Something was touched.
    Click,
    /// A drink or a program is done.
    Done,
    /// The machine goes off.
    Off,
    /// The machine goes on.
    On,
    /// Tank, grounds container, accessory or door was put in.
    PutIn,
    /// The program asks something.
    Question,
    /// The machine is ready.
    Ready,
    /// One of these was taken out.
    TakeOut,
    /// An update is done.
    Updated,
}

impl Tone {
    /// All of them in the order of their page.
    #[cfg(feature = "surface")]
    pub(crate) const ALL: [Self; 10] = [
        Self::Click,
        Self::On,
        Self::Off,
        Self::Ready,
        Self::TakeOut,
        Self::PutIn,
        Self::Done,
        Self::Question,
        Self::Alarm,
        Self::Updated,
    ];

    /// Get the notes, each with its frequency in Hz, 0 for a pause, and its
    /// time in ms.
    #[inline]
    #[must_use = "the notes are only read"]
    pub const fn notes(self) -> &'static [(u16, u16)] {
        match self {
            Self::Alarm => &[(3_520, 180), (0, 120), (3_520, 180), (0, 120), (3_520, 180)],
            Self::Click => &[(2_600, 12)],
            Self::Done => &[(2_093, 110), (2_637, 110), (3_136, 260)],
            Self::Off => &[(2_640, 140), (1_760, 90)],
            Self::On => &[(1_760, 90), (2_640, 140)],
            Self::PutIn => &[(1_760, 90), (2_349, 60)],
            Self::Question => &[(2_637, 120), (0, 80), (2_637, 120)],
            Self::Ready => &[(2_093, 160)],
            Self::TakeOut => &[(2_349, 60), (1_760, 90)],
            Self::Updated => &[(1_760, 120), (2_637, 120)],
        }
    }

    /// Get its name.
    #[cfg(feature = "surface")]
    pub(crate) const fn words(self) -> Words {
        match self {
            Self::Alarm => Words("Alarm", "Alarm"),
            Self::Click => Words("Taste", "Key"),
            Self::Done => Words("Getränk fertig", "Drink finished"),
            Self::Off => Words("Ausgeschaltet", "Switched off"),
            Self::On => Words("Eingeschaltet", "Switched on"),
            Self::PutIn => Words("Eingesetzt", "Put in"),
            Self::Question => Words("Frage", "Question"),
            Self::Ready => Words("Bereit", "Ready"),
            Self::TakeOut => Words("Herausgenommen", "Taken out"),
            Self::Updated => Words("Update fertig", "Update finished"),
        }
    }
}

/// Tone to make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sound {
    /// Whether it is soft. An alarm never is.
    pub is_soft: bool,
    /// Tone.
    pub tone:    Tone,
}
