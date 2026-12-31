//! Gates of pump, grinder and brew unit, which TIM1 ends without software.

use ecam_control::waves::Gates;
use embassy_stm32::{
    Peri,
    gpio::{AfType, Flex, OutputType, Speed},
    pac::{
        self,
        timer::{
            regs::Cr1Gp16,
            vals::{Ocm, Ossr},
        },
    },
    peripherals::{PB3, PD2, PD3, TIM1},
    rcc,
};

/// Alternate function of TIM1 at PB3.
const BREW_FUNCTION: u8 = 1;
/// Alternate function of TIM1 at PD2 and PD3.
const FUNCTION: u8 = 2;
/// Channel of the pump, whose complementary output is PD2.
const PUMP: usize = 0;
/// Channel of brew unit and grinder: PB3 is its output, PD3 the complementary
/// one. Only one of them is enabled at a time.
const SHARED: usize = 1;
/// Longest time in µs that a gate stays on after a half wave, as long as the
/// mains may be interrupted.
const LIMIT: u16 = 30_000;
/// Divider of the clock of 64 MHz for a count in µs, less 1.
const DIVIDER: u16 = 63;

/// Mode of a channel that is on while the counter runs.
const ON: Ocm = Ocm::PwmMode2;
/// Mode of a channel that is off, whatever the counter does.
const OFF: Ocm = Ocm::ForceInactive;

/// Motor at the shared channel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motor {
    /// Brew unit.
    Brew,
    /// Grinder.
    Grinder,
}

/// Gates of the motors, high turns a triac on.
pub struct Motors {
    /// Brew unit, grinder and pump.
    _pins:    [Flex<'static>; 3],
    /// Timer.
    _timer:   Peri<'static, TIM1>,
    /// Mode of the channel of the pump.
    pump:     Ocm,
    /// Motor whose output is enabled.
    selected: Motor,
    /// Mode of the shared channel.
    shared:   Ocm,
}

impl Motors {
    /// Set the modes of both channels.
    fn apply(&self) { set_modes(self.pump, self.shared); }

    /// Turn the gates for one half wave on or off, and get those that are on.
    /// Without another call all are off after [`LIMIT`]. Brew unit and grinder
    /// never work together, so a demand for both turns both off.
    pub fn half_wave(&mut self, gates: Gates) -> Gates {
        let motor = match (gates.brew, gates.grinder) {
            (true, false) => Some(Motor::Brew),
            (false, true) => Some(Motor::Grinder),
            (false, false) | (true, true) => None,
        };
        if let Some(wanted) = motor
            && wanted != self.selected
        {
            // Both outputs are low while they change.
            self.shared = OFF;
            self.apply();
            select(wanted);
            self.selected = wanted;
        }
        self.pump = if gates.pump { ON } else { OFF };
        self.shared = if motor.is_some() { ON } else { OFF };
        self.apply();
        // The counter runs before a gate turns on. An output only changes with
        // the result of the comparison, so all are low for the first µs.
        pac::TIM1.cr1().write(run);
        pac::TIM1.cnt().write(|count| count.set_cnt(0));
        Gates { brew: motor == Some(Motor::Brew), grinder: motor == Some(Motor::Grinder), ..gates }
    }

    /// Set the timer up with all gates off.
    pub fn new(
        timer: Peri<'static, TIM1>,
        brew: Peri<'static, PB3>,
        grinder: Peri<'static, PD3>,
        pump: Peri<'static, PD2>,
    ) -> Self {
        rcc::enable_and_reset::<TIM1>();
        let mut pins = [Flex::new(brew), Flex::new(grinder), Flex::new(pump)];
        set_modes(OFF, OFF);
        let registers = pac::TIM1;
        registers.psc().write_value(DIVIDER);
        registers.arr().write(|end| end.set_arr(LIMIT));
        // The divider counts from this event on.
        registers.egr().write(|event| event.set_ug(true));
        // The outputs are off at the count 0, where the counter stops.
        registers.ccr(PUMP).write(|start| start.set_ccr(1));
        registers.ccr(SHARED).write(|start| start.set_ccr(1));
        select(Motor::Brew);
        registers.bdtr().write(|control| {
            // The output that is not enabled is low and does not float.
            control.set_ossr(Ossr::IdleLevel);
            control.set_moe(true);
        });
        for (pin, function) in pins.iter_mut().zip([BREW_FUNCTION, FUNCTION, FUNCTION]) {
            pin.set_as_af_unchecked(function, AfType::output(OutputType::PushPull, Speed::Low));
        }
        Self { _pins: pins, _timer: timer, pump: OFF, selected: Motor::Brew, shared: OFF }
    }

    /// Turn all motors off at once that `gates` does not allow.
    pub fn withdraw(&mut self, gates: Gates) {
        let is_allowed = match self.selected {
            Motor::Brew => gates.brew,
            Motor::Grinder => gates.grinder,
        };
        if !is_allowed {
            self.shared = OFF;
        }
        if !gates.pump {
            self.pump = OFF;
        }
        self.apply();
    }
}

/// Let the counter run once to its end.
const fn run(control: &mut Cr1Gp16) {
    control.set_opm(true);
    control.set_cen(true);
}

/// Enable the output of the pump and that of `motor`, but not the other one of
/// the shared channel.
fn select(motor: Motor) {
    pac::TIM1.ccer().write(|outputs| {
        outputs.set_ccne(PUMP, true);
        outputs.set_cce(SHARED, motor == Motor::Brew);
        outputs.set_ccne(SHARED, motor == Motor::Grinder);
    });
}

/// Set the modes of the channel of the `pump` and of the `shared` one.
fn set_modes(pump: Ocm, shared: Ocm) {
    pac::TIM1.ccmr_output(0).write(|modes| {
        modes.set_ocm(PUMP, pump);
        modes.set_ocm(SHARED, shared);
    });
}
