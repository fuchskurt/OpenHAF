//! Tables that make a tone: period and width of the pulse for each ms.

/// Time in ms in which a tone begins.
const RISE: u32 = 6;

/// Time in ms in which a tone ends.
const FALL: u32 = 40;

/// Tone: its frequency in Hz, 0 for a pause, and its length in ms.
pub type Note = (u16, u16);

/// Pulse of the buzzer in clocks of its timer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pulse {
    /// Period, less 1.
    pub period: u32,
    /// Width.
    pub width:  u32,
}

/// Get the pulses of the `notes` with a timer of `clock` Hz. The loudest one
/// has a width of `percent` of its period.
pub fn pulses(notes: &[Note], clock: u32, percent: u32) -> impl Iterator<Item = Pulse> {
    notes.iter().flat_map(move |&(hertz, millis)| {
        let length = u32::from(millis);
        let period = clock.checked_div(hertz.into()).unwrap_or_default();
        // nonzero: a constant.
        let most = u64::from(period).saturating_mul(percent.into()).wrapping_div(100);
        let fall = FALL.min(length.wrapping_div(2)).max(1);
        (0..length).map(move |at| {
            let level = strength(at.saturating_add(1), RISE).min(strength(length.saturating_sub(at), fall));
            // A pause keeps a period, so that the timer goes on.
            let whole = if period == 0 { clock.wrapping_div(1_000) } else { period };
            Pulse {
                period: whole.saturating_sub(1),
                width:  most.saturating_mul(level.into()).wrapping_shr(16).saturating_cast(),
            }
        })
    })
}

/// Get the strength after `at` of `all` ms, 65536 for all of it. It rises with
/// the square, as the ear hears steps of the ratio.
fn strength(at: u32, all: u32) -> u32 {
    let share = at.saturating_mul(256).checked_div(all).unwrap_or(256).min(256);
    share.saturating_mul(share)
}

#[cfg(test)]
mod tests {
    use super::{Pulse, pulses};

    #[test]
    fn a_tone_begins_and_ends_softly() {
        let notes = [(2_000, 100), (0, 10)];
        let all: Vec<Pulse> = pulses(&notes, 64_000_000, 50).collect();
        assert_eq!(all.len(), 110, "one for each ms");
        let (tone, pause) = all.split_at(100);
        assert!(tone.iter().all(|pulse| pulse.period == 31_999), "2000 Hz");
        let widths: Vec<u32> = tone.iter().map(|pulse| pulse.width).collect();
        assert_eq!(widths.iter().max(), Some(&16_000), "half of the period");
        assert!(widths.first().is_some_and(|own| *own < 600), "from nearly nothing");
        assert!(widths.last().is_some_and(|own| *own < 50), "and falls to it");
        assert!(widths.array_windows().all(|&[one, next]| one.abs_diff(next) < 6_000), "without a step");
        assert!(pause.iter().all(|pulse| pulse.width == 0 && pulse.period > 1_000), "silence");
    }

    #[test]
    fn a_short_click_is_complete() {
        let click: Vec<Pulse> = pulses(&[(2_600, 12)], 272_000_000, 8).collect();
        assert_eq!(click.len(), 12, "its time");
        assert!(click.iter().any(|pulse| pulse.width > 8_000), "8 percent of 107692");
    }
}
