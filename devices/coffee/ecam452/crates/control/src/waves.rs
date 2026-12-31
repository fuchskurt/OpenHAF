//! Decision for each half wave whether the triacs conduct.

use crate::{brew::Drive, machinery::Outputs, rhythm::Rhythm};
use ecam_model::{demand::Direction, units::Level};

/// Half waves of a block of the heater.
const BLOCK: u8 = 10;
/// Half waves with a relay of the brew unit before its motor starts. The relays
/// follow every 10 ms, a half wave of 60 Hz has 8.3 ms.
const ENGAGED: u8 = 2;
/// Power in percent between two patterns of [`LEVELS`].
const STEP: i16 = 20;
/// Half waves with power for each pattern. Each has the same number of
/// both polarities, so that no direct current flows.
const LEVELS: [[bool; 10]; 6] = [
    [false; 10],
    [false, false, false, false, true, false, false, false, false, true],
    [false, false, true, false, true, false, false, true, false, true],
    [true, false, true, false, true, true, false, true, false, true],
    [true, true, true, false, true, true, true, true, false, true],
    [true; 10],
];

/// Triacs that conduct during a half wave.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each gate is a pin of its own")]
pub struct Gates {
    /// Motor of the brew unit, PB3.
    pub brew:    bool,
    /// Grinder, PD3.
    pub grinder: bool,
    /// Pulse for the heater, PB4.
    pub heater:  bool,
    /// Pump, PD2.
    pub pump:    bool,
}

/// Position in the patterns of heater and pump.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Waves {
    /// Half waves since the start of the heater block.
    block:   u8,
    /// Power in percent that the blocks before had too little, negative for too
    /// much.
    debt:    i16,
    /// Number of the pattern of the heater block.
    pattern: usize,
    /// Rhythm of the pump and the half waves since the start of its period.
    pumping: Option<(Rhythm, u16)>,
    /// Relay of the brew unit and its half waves, at most [`ENGAGED`].
    relay:   Option<(Direction, u8)>,
}

impl Waves {
    /// Get the gate of the brew unit's motor, whose relay has to be on before.
    fn brew(&mut self, drive: Drive) -> bool {
        let known = self.relay.filter(|&(relay, _)| Some(relay) == drive.direction());
        let half_waves = known.map_or(0, |(_, count)| count);
        self.relay = drive.direction().map(|relay| (relay, half_waves.saturating_add(1).min(ENGAGED)));
        drive.is_on() && half_waves >= ENGAGED
    }

    /// Get the gate of the heater. A block keeps its pattern, the nearest one,
    /// and hands the difference to the wanted power over to the next block.
    fn heater(&mut self, level: Level) -> bool {
        if level == Level::OFF {
            self.block = 0;
            self.debt = 0;
            return false;
        }
        if self.block == 0 {
            let wanted = self.debt.saturating_add(level.get().into());
            let pattern = wanted.saturating_add(STEP.wrapping_shr(1)).max(0_i16).wrapping_div(STEP).min(5_i16);
            self.debt = wanted.saturating_sub(pattern.saturating_mul(STEP));
            self.pattern = pattern.saturating_cast();
        }
        let pattern = LEVELS.get(self.pattern).copied().unwrap_or_default();
        let is_on = pattern.get(usize::from(self.block)).copied().unwrap_or_default();
        self.block = self.block.saturating_add(1).wrapping_rem(BLOCK);
        is_on
    }

    /// Get the gates for the next half wave. Turning off works at once.
    #[inline]
    pub fn next(&mut self, outputs: &Outputs) -> Gates {
        Gates {
            brew:    self.brew(outputs.brew),
            grinder: outputs.grinder,
            heater:  self.heater(outputs.heater),
            pump:    self.pump(outputs.pump.map(|(_, rhythm)| rhythm)),
        }
    }

    /// Get the gate of the pump.
    fn pump(&mut self, wanted: Option<Rhythm>) -> bool {
        let Some(rhythm) = wanted else {
            self.pumping = None;
            return false;
        };
        let position = self.pumping.filter(|&(running, _)| running == rhythm).map_or(0, |(_, position)| position);
        let following = position.saturating_add(1);
        self.pumping = Some((rhythm, if following < rhythm.period { following } else { 0 }));
        position < rhythm.on
    }
}

#[cfg(test)] mod tests;
