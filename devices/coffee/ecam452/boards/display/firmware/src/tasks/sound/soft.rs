//! Tones of the surface, which begin and end softly.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{board::tones::Buzzer, wires::Wires};
use embassy_futures::select::{Either, select};

/// Share of the period in percent for the loudest and for a soft tone.
const SHARES: [u32; 2] = [50, 8];

/// Make the tones that the screen orders. A new one ends the one before.
#[embassy_executor::task]
pub async fn run(mut buzzer: Buzzer, wires: &'static Wires) -> ! {
    let mut next = None;
    loop {
        let sound = match next.take() {
            Some(own) => own,
            None => wires.tone.wait().await,
        };
        let [loud, soft] = SHARES;
        let share = if sound.is_soft { soft } else { loud };
        if let Either::Second(newer) = select(buzzer.play(sound.tone.notes(), share), wires.tone.wait()).await {
            next = Some(newer);
        }
    }
}
