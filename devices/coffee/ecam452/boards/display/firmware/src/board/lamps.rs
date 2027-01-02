//! Backlight, lights of the keys and buzzer.

use ecam_screen::action::Key;
#[cfg(not(feature = "surface"))]
use embassy_stm32::peripherals::{PA5, TIM2};
use embassy_stm32::{
    Peri,
    gpio::{Level, Output, OutputType, Speed},
    peripherals::{PB5, PC13, PE4, PE5, PE6, TIM3},
    time::Hertz,
    timer::{
        low_level::CountingMode,
        simple_pwm::{PwmPin, SimplePwm},
    },
};

/// Frequency of the backlight.
const LIGHT: Hertz = Hertz::khz(1);

/// Frequency of the buzzer.
#[cfg(not(feature = "surface"))]
const TONE: Hertz = Hertz::khz(4);

/// Backlight.
pub struct Backlight(SimplePwm<'static, TIM3>);

impl Backlight {
    /// Create a dark backlight.
    pub fn new(timer: Peri<'static, TIM3>, pin: Peri<'static, PB5>) -> Self {
        let own = PwmPin::new(pin, OutputType::PushPull);
        let mut pwm = SimplePwm::new(timer, None, Some(own), None, None, LIGHT, CountingMode::EdgeAlignedUp);
        pwm.ch2().set_duty_cycle_fully_off();
        pwm.ch2().enable();
        Self(pwm)
    }

    /// Set the brightness in percent.
    pub fn set(&mut self, percent: u8) { self.0.ch2().set_duty_cycle_percent(percent.min(100)); }
}

/// Buzzer with one tone.
#[cfg(not(feature = "surface"))]
pub struct Buzzer(SimplePwm<'static, TIM2>);

#[cfg(not(feature = "surface"))]
impl Buzzer {
    /// Create a silent buzzer.
    pub fn new(timer: Peri<'static, TIM2>, pin: Peri<'static, PA5>) -> Self {
        let own = PwmPin::new(pin, OutputType::PushPull);
        let mut pwm = SimplePwm::new(timer, Some(own), None, None, None, TONE, CountingMode::EdgeAlignedUp);
        pwm.ch1().set_duty_cycle_fully_off();
        pwm.ch1().enable();
        Self(pwm)
    }

    /// Begin a tone.
    pub fn start(&mut self) { self.0.ch1().set_duty_cycle_percent(50); }

    /// End it.
    pub fn stop(&mut self) { self.0.ch1().set_duty_cycle_fully_off(); }
}

/// Lights of the keys to go, cold, hot and favourites.
pub struct Keys([(Key, Output<'static>); 4]);

impl Keys {
    /// Create dark lights.
    pub fn new(pins: (Peri<'static, PE4>, Peri<'static, PE5>, Peri<'static, PE6>, Peri<'static, PC13>)) -> Self {
        let (to_go, cold, hot, favourites) = pins;
        Self([
            (Key::ToGo, Output::new(to_go, Level::Low, Speed::Low)),
            (Key::Cold, Output::new(cold, Level::Low, Speed::Low)),
            (Key::Hot, Output::new(hot, Level::Low, Speed::Low)),
            (Key::Favourites, Output::new(favourites, Level::Low, Speed::Low)),
        ])
    }

    /// Turn the light of one key on and all others off.
    pub fn show(&mut self, lit: Option<Key>) {
        for &mut (key, ref mut pin) in &mut self.0 {
            pin.set_level(if lit == Some(key) { Level::High } else { Level::Low });
        }
    }
}
