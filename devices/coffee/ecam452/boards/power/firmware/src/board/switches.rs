//! Slow inputs of the board.

use ecam_control::inputs::Levels;
use ecam_model::{demand::Auxiliary, time::Millis};
use embassy_stm32::gpio::Input;

/// Inputs without an interrupt, with external resistors.
pub struct Switches {
    /// PB14, PB10, PB11 and PA8: accessory.
    pub codes:     [Input<'static>; 4],
    /// PC7: grounds container.
    pub container: Input<'static>,
    /// PB2: home switch of the brew unit.
    pub home:      Input<'static>,
    /// PF1: power key.
    pub key:       Input<'static>,
    /// PB12.
    pub pb12:      Input<'static>,
    /// PB1: upper switch of the brew unit.
    pub pressed:   Input<'static>,
    /// PC6: water tank.
    pub tank:      Input<'static>,
    /// PB13: water level.
    pub water:     Input<'static>,
}

impl Switches {
    /// Get the levels. Those of the accessory need the auxiliary `supply`.
    pub fn levels(&self, now: Millis, supply: Auxiliary) -> Levels {
        Levels {
            codes: supply.is_steady(now).then(|| self.codes.each_ref().map(Input::is_high)),
            pb1:   self.pressed.is_high(),
            pb12:  self.pb12.is_high(),
            pb13:  self.water.is_high(),
            pb2:   self.home.is_high(),
            pc6:   self.tank.is_high(),
            pc7:   self.container.is_high(),
            pf1:   self.key.is_high(),
        }
    }
}
