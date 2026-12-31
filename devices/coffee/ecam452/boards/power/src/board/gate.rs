//! Gate of the boiler's triac: a pulse that TIM3 ends without software.

use embassy_stm32::{
    Peri,
    gpio::{AfType, Flex, OutputType, Speed},
    peripherals::{PB4, TIM3},
    time::Hertz,
    timer::{
        Channel,
        low_level::{OutputCompareMode, Timer},
    },
};

/// Alternate function of TIM3 at PB4.
const FUNCTION: u8 = 1;

/// Length of the pulse in µs.
const PULSE: u16 = 800;

/// Clock of the counter, for lengths in µs.
const TICK: Hertz = Hertz(1_000_000);

/// Gate of the triac.
pub struct Gate {
    /// Gate line, high turns the triac on.
    _output: Flex<'static>,
    /// Timer.
    timer:   Timer<'static, TIM3>,
}

impl Gate {
    /// Start one pulse, which heats for the rest of the half wave.
    pub fn fire(&self) {
        self.stop();
        self.timer.set_output_compare_mode(Channel::Ch1, OutputCompareMode::PwmMode2);
        self.timer.start();
    }

    /// Set the timer up with the gate off.
    pub fn new(peripheral: Peri<'static, TIM3>, pin: Peri<'static, PB4>) -> Self {
        let mut timer = Timer::new(peripheral);
        timer.set_tick_freq(TICK);
        timer.regs_core().cr1().modify(|control| control.set_opm(true));
        // The output is off at the count 0, where the counter stops.
        timer.set_compare_value(Channel::Ch1, 1);
        timer.set_max_compare_value(PULSE);
        timer.generate_update_event();
        timer.set_output_compare_mode(Channel::Ch1, OutputCompareMode::ForceInactive);
        timer.enable_channel(Channel::Ch1, true);
        let mut output = Flex::new(pin);
        output.set_as_af_unchecked(FUNCTION, AfType::output(OutputType::PushPull, Speed::Low));
        Self { _output: output, timer }
    }

    /// End a running pulse.
    pub fn stop(&self) {
        self.timer.set_output_compare_mode(Channel::Ch1, OutputCompareMode::ForceInactive);
        self.timer.stop();
        self.timer.reset();
    }
}
