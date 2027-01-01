//! Pins of the display board, see `docs/display.md`.

use ecam_display::loader::Light;
use embassy_stm32::pac::{
    GPIOA,
    GPIOB,
    GPIOC,
    GPIOE,
    gpio::{
        Gpio,
        vals::{Idr, Moder, Ospeedr, Ot, Pupdr},
    },
};

/// Lights of the keys to go, cold, hot and favourites.
const LIGHTS: [Pin; 4] = [Pin::new(GPIOE, 4), Pin::new(GPIOE, 5), Pin::HOT, Pin::new(GPIOC, 13)];

/// Level of a pin.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    /// 3.3 V.
    High,
    /// 0 V.
    Low,
}

impl From<Light> for Level {
    #[inline]
    fn from(light: Light) -> Self {
        match light {
            Light::Dark => Self::Low,
            Light::Lit => Self::High,
        }
    }
}

/// Resistor at an input.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pull {
    /// None.
    None,
    /// To 3.3 V.
    Up,
}

impl From<Pull> for Pupdr {
    #[inline]
    fn from(pull: Pull) -> Self {
        match pull {
            Pull::None => Self::Floating,
            Pull::Up => Self::PullUp,
        }
    }
}

/// Pin.
#[derive(Clone, Copy)]
pub struct Pin {
    /// Number at its port.
    number: usize,
    /// Port.
    port:   Gpio,
}

impl Pin {
    /// Backlight, on with a high level.
    pub const BACKLIGHT: Self = Self::new(GPIOB, 5);
    /// Buzzer.
    pub const BUZZER: Self = Self::new(GPIOA, 5);
    /// Reset of the display, active low.
    pub const DISPLAY_RESET: Self = Self::new(GPIOA, 1);
    /// Light of the key hot.
    pub const HOT: Self = Self::new(GPIOE, 6);

    /// Connect it to a peripheral.
    #[inline]
    pub fn connect(self, function: u8, pull: Pull) {
        let place = self.number.checked_rem(8).unwrap_or_default();
        self.port.afr(usize::from(self.number >= 8)).modify(|lines| lines.set_afr(place, function));
        self.port.ospeedr().modify(|lines| lines.set_ospeedr(self.number, Ospeedr::HighSpeed));
        self.port.pupdr().modify(|lines| lines.set_pupdr(self.number, pull.into()));
        self.port.moder().modify(|lines| lines.set_moder(self.number, Moder::Alternate));
    }

    /// Drive it with this level.
    #[inline]
    pub fn drive(self, level: Level) {
        // The level comes first, so that the pin has no other one.
        self.set(level);
        self.port.moder().modify(|lines| lines.set_moder(self.number, Moder::Output));
    }

    /// Drive it only low, and release it with a resistor to 3.3 V.
    #[inline]
    pub fn drive_open(self) {
        self.set(Level::High);
        self.port.otyper().modify(|lines| lines.set_ot(self.number, Ot::OpenDrain));
        self.port.pupdr().modify(|lines| lines.set_pupdr(self.number, Pupdr::PullUp));
        self.port.moder().modify(|lines| lines.set_moder(self.number, Moder::Output));
    }

    /// Get its level.
    #[inline]
    #[must_use = "the level is only read"]
    pub fn level(self) -> Level {
        match self.port.idr().read().idr(self.number) {
            Idr::High => Level::High,
            Idr::Low => Level::Low,
        }
    }

    /// Make it an input.
    #[inline]
    pub fn listen(self, pull: Pull) {
        self.port.pupdr().modify(|lines| lines.set_pupdr(self.number, pull.into()));
        self.port.moder().modify(|lines| lines.set_moder(self.number, Moder::Input));
    }

    /// Name a pin.
    #[inline]
    #[must_use = "the pin is only named"]
    pub const fn new(port: Gpio, number: usize) -> Self { Self { number, port } }

    /// Change the level that it drives.
    #[inline]
    pub fn set(self, level: Level) {
        self.port.bsrr().write(|lines| match level {
            Level::High => lines.set_bs(self.number, true),
            Level::Low => lines.set_br(self.number, true),
        });
    }
}

/// Hold the lights, the backlight, the buzzer and the display off.
pub(crate) fn hold() {
    for pin in LIGHTS.into_iter().chain([Pin::BACKLIGHT, Pin::BUZZER, Pin::DISPLAY_RESET]) {
        pin.drive(Level::Low);
    }
}

/// Turn the lights of the keys on and off, in the order of their lines.
#[inline]
pub fn show(lights: [Light; 4]) {
    for (pin, light) in LIGHTS.into_iter().zip(lights) {
        pin.set(light.into());
    }
}
