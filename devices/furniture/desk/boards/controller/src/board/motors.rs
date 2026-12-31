//! Power stage of both motors, the only code that writes its pins.
//!
//! TIM15 makes both enable lines in one-pulse mode: a line stays high only
//! while the firmware starts the pulse again, whatever the processor does.

use crate::board::clocks::MEGAHERTZ;
use deskshift_control::stage::Output;
use deskshift_model::{command::Direction, legs::Legs, units::Duty};
use embassy_stm32::{
    Peri,
    gpio::{AfType, Flex, OutputType, Speed},
    pac::{self, timer::vals::Ocm2ch},
    peripherals::{PA8, PA10, PB14, PB15, PC6, PC7, TIM1, TIM3, TIM15},
    rcc,
    timer::{
        Channel,
        GeneralInstance4Channel,
        low_level::{OutputCompareMode, Timer},
    },
};
use portable_atomic::{AtomicBool, Ordering};

/// Alternate function of TIM15 at PB14 and PB15.
const ENABLE_FUNCTION: u8 = 5;
/// Alternate function of TIM1 at PA8 and PA10.
const DOWN_FUNCTION: u8 = 2;
/// Alternate function of TIM3 at PC6 and PC7.
const UP_FUNCTION: u8 = 1;

/// Channel of motor 1 in both timers.
const ONE: usize = 0;
/// Channel of motor 2 in TIM1, PA10.
const TWO_DOWN: usize = 2;
/// Channel of motor 2 in TIM3, PC7.
const TWO_UP: usize = 1;

/// Channel of the enable line upwards, PB14.
const UP: usize = 0;
/// Channel of the enable line downwards, PB15.
const DOWN: usize = 1;

/// Last count of the PWM: 16 kHz with the clock of 64 MHz.
const PERIOD: u16 = Duty::FULL.get().strict_sub(1);

/// Divider of the clock for a count in µs, less 1.
const DIVIDER: u16 = MEGAHERTZ.strict_sub(1);

/// Time in µs after which an enable line falls by itself.
const PULSE: u16 = 10_000;

/// Mode of an enable line that is high while the counter runs.
const ON: Ocm2ch = Ocm2ch::PwmMode2;
/// Mode of an enable line that is low whatever the counter does.
const OFF: Ocm2ch = Ocm2ch::ForceInactive;

/// Whether the motors were cut because of their current.
static SURGED: AtomicBool = AtomicBool::new(false);

/// Why the enable lines are low although nobody has asked for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trip {
    /// The last pulse was over.
    Lapse,
    /// The currents were too high.
    Surge,
}

/// Pins of the power stage.
pub struct Pins {
    /// Motor 1 downwards.
    pub down_one:    Peri<'static, PA8>,
    /// Motor 2 downwards.
    pub down_two:    Peri<'static, PA10>,
    /// Enable line downwards.
    pub enable_down: Peri<'static, PB15>,
    /// Enable line upwards.
    pub enable_up:   Peri<'static, PB14>,
    /// Motor 1 upwards.
    pub up_one:      Peri<'static, PC6>,
    /// Motor 2 upwards.
    pub up_two:      Peri<'static, PC7>,
}

/// Timers of the power stage.
pub struct Timers {
    /// Inputs downwards.
    pub down:   Peri<'static, TIM1>,
    /// Enable lines.
    pub enable: Peri<'static, TIM15>,
    /// Inputs upwards.
    pub up:     Peri<'static, TIM3>,
}

/// Power stage.
pub struct Motors {
    /// Pins, which stay outputs of their timers.
    _pins:     [Flex<'static>; 6],
    /// Timers.
    _timers:   (Timer<'static, TIM1>, Peri<'static, TIM15>, Timer<'static, TIM3>),
    /// Direction whose enable line is high.
    direction: Option<Direction>,
}

impl Motors {
    /// Set the outputs. An enable line falls without another call within
    /// [`PULSE`].
    ///
    /// # Errors
    /// If the line has fallen already.
    pub fn drive(&mut self, output: Output) -> Result<(), Trip> {
        match output {
            Output::Clear => {
                off();
                self.direction = None;
                SURGED.store(false, Ordering::Relaxed);
            },
            Output::Rest => {
                disable();
                self.direction = None;
                set(Legs::both(Duty::FULL), Legs::both(Duty::FULL));
            },
            Output::Drive(direction, duties) => {
                if self.direction == Some(direction) {
                    renew().inspect_err(|_| off())?;
                } else {
                    enable(direction);
                    self.direction = Some(direction);
                }
                let idle = Legs::both(Duty::OFF);
                match direction {
                    Direction::Down => set(duties, idle),
                    Direction::Up => set(idle, duties),
                }
            },
        }
        Ok(())
    }

    /// Set the timers up with both enable lines low.
    pub fn new(pins: Pins, timers: Timers) -> Self {
        rcc::enable_and_reset::<TIM15>();
        let enable = pac::TIM15;
        disable();
        enable.psc().write_value(DIVIDER);
        enable.arr().write(|end| end.set_arr(PULSE));
        for channel in [UP, DOWN] {
            // The lines are low at the count 0, where the counter stops.
            enable.ccr(channel).write(|start| start.set_ccr(1));
        }
        // The divider counts from this event on.
        enable.egr().write(|event| event.set_ug(true));
        enable.ccer().modify(|outputs| {
            outputs.set_cce(UP, true);
            outputs.set_cce(DOWN, true);
        });
        enable.bdtr().modify(|control| control.set_moe(true));

        let down = pwm(timers.down, [Channel::Ch1, Channel::Ch3]);
        let up = pwm(timers.up, [Channel::Ch1, Channel::Ch2]);

        let low = AfType::output(OutputType::PushPull, Speed::Low);
        let open = AfType::output(OutputType::OpenDrain, Speed::Low);
        let lines = [
            (Flex::new(pins.enable_up), ENABLE_FUNCTION, low),
            (Flex::new(pins.enable_down), ENABLE_FUNCTION, low),
            (Flex::new(pins.down_one), DOWN_FUNCTION, open),
            (Flex::new(pins.down_two), DOWN_FUNCTION, open),
            (Flex::new(pins.up_one), UP_FUNCTION, open),
            (Flex::new(pins.up_two), UP_FUNCTION, open),
        ]
        .map(|(mut pin, function, kind)| {
            pin.set_as_af_unchecked(function, kind);
            pin
        });
        Self { _pins: lines, _timers: (down, timers.enable, up), direction: None }
    }
}

/// Pull both enable lines low.
fn disable() {
    pac::TIM15.ccmr_output(0).modify(|modes| {
        modes.set_ocm(UP, OFF);
        modes.set_ocm(DOWN, OFF);
    });
}

/// Raise the enable line of `direction` for one pulse.
fn enable(direction: Direction) {
    let (line, other) = match direction {
        Direction::Down => (DOWN, UP),
        Direction::Up => (UP, DOWN),
    };
    let timer = pac::TIM15;
    // Both lines are low at the count 0. An output follows a comparison only
    // when its result changes, so the mode is set before the counter moves.
    timer.cr1().modify(|control| control.set_cen(false));
    timer.cnt().write(|count| count.set_cnt(0));
    timer.ccmr_output(0).modify(|modes| {
        modes.set_ocm(other, OFF);
        modes.set_ocm(line, ON);
    });
    timer.cr1().modify(|control| {
        control.set_opm(true);
        control.set_cen(true);
    });
}

/// Turn both motors off at once, also for a fault handler.
pub fn off() {
    disable();
    set(Legs::both(Duty::OFF), Legs::both(Duty::OFF));
}

/// Set up the PWM of both motors in one direction.
fn pwm<T>(peripheral: Peri<'static, T>, channels: [Channel; 2]) -> Timer<'static, T>
where
    T: GeneralInstance4Channel<Word = u16>,
{
    let timer = Timer::new(peripheral);
    timer.set_max_compare_value(PERIOD);
    timer.set_autoreload_preload(true);
    for channel in channels {
        timer.set_output_compare_mode(channel, OutputCompareMode::PwmMode1);
        timer.set_output_compare_preload(channel, true);
        timer.set_compare_value(channel, 0);
        timer.enable_channel(channel, true);
    }
    timer.generate_update_event();
    timer.enable_outputs();
    timer.start();
    timer
}

/// Start the pulse of the enable line again.
fn renew() -> Result<(), Trip> {
    let timer = pac::TIM15;
    let is_running = || timer.cr1().read().cen();
    if SURGED.load(Ordering::Relaxed) {
        return Err(Trip::Surge);
    }
    // A count behind the end of a pulse would raise the line for good.
    if is_running() {
        timer.cnt().write(|count| count.set_cnt(1));
    }
    if is_running() { Ok(()) } else { Err(Trip::Lapse) }
}

/// Set the duties of the inputs `down` and `up` from the next period on.
fn set(down: Legs<Duty>, up: Legs<Duty>) {
    pac::TIM1.ccr(ONE).write(|value| value.set_ccr(down.one.get()));
    pac::TIM1.ccr(TWO_DOWN).write(|value| value.set_ccr(down.two.get()));
    pac::TIM3.ccr(ONE).write(|value| value.set_ccr(up.one.get()));
    pac::TIM3.ccr(TWO_UP).write(|value| value.set_ccr(up.two.get()));
}

/// Turn both motors off because of their currents.
pub fn surge() {
    SURGED.store(true, Ordering::Relaxed);
    off();
}
