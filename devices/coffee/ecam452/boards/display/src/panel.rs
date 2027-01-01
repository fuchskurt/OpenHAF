//! Display: the registers of its controller, the clock of the points and the
//! LTDC.

use crate::picture::{ADDRESS, HEIGHT, POINT, WIDTH};
use core::iter;
use ecam_display::time::Span;
use ecam452_display_chip::{
    clock::Clock,
    pins::{Level, Pin, Pull},
    watchdog::Watchdog,
};
use embassy_stm32::pac::{
    GPIOA,
    GPIOB,
    GPIOC,
    GPIOD,
    GPIOE,
    LTDC,
    RCC,
    ltdc::vals::{Bf1, Bf2, Pcpol, Pf},
    rcc::vals::{Plldiv, Pllm, Plln, Pllrge, Pllsrc, Pllvcosel},
};

/// Chip select of the registers.
const SELECT: Pin = Pin::new(GPIOD, 0);

/// Their clock.
const CLOCK: Pin = Pin::new(GPIOC, 10);

/// Data to the display.
const TO: Pin = Pin::new(GPIOC, 11);

/// Data from the display.
const FROM: Pin = Pin::new(GPIOD, 7);

/// Lines of the LTDC with the function 14.
const LINES: [Pin; 18] = [
    Pin::new(GPIOA, 3),
    Pin::new(GPIOA, 4),
    Pin::new(GPIOA, 6),
    Pin::new(GPIOA, 11),
    Pin::new(GPIOB, 8),
    Pin::new(GPIOB, 9),
    Pin::new(GPIOB, 10),
    Pin::new(GPIOB, 11),
    Pin::new(GPIOC, 0),
    Pin::new(GPIOC, 6),
    Pin::new(GPIOC, 7),
    Pin::new(GPIOD, 3),
    Pin::new(GPIOD, 10),
    Pin::new(GPIOE, 11),
    Pin::new(GPIOE, 12),
    Pin::new(GPIOE, 13),
    Pin::new(GPIOE, 14),
    Pin::new(GPIOE, 15),
];

/// Lines of the LTDC with the function 9.
const OTHER_LINES: [Pin; 2] = [Pin::new(GPIOB, 0), Pin::new(GPIOB, 1)];

/// PLL3, as the registers count.
const PLL: usize = 2;

/// Longest time until the PLL runs.
const LOCK: Span = Span::millis(10);

/// Half of a clock for the registers.
const HALF: Span = Span::micros(1);

/// First byte of the identification of a display with longer pauses.
const WIDE: u8 = 0x54;

/// Lines of the picture before the first one that is seen, less 1.
const ABOVE: u16 = 7;

/// Byte for the controller.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Word {
    /// Command.
    Command(u8),
    /// Its data.
    Data(u8),
}

/// Kind of the display, which its identification tells.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Short pauses between the lines.
    Narrow,
    /// Long ones.
    Wide,
}

/// Registers of the controller.
struct Registers<'parts> {
    /// Clock.
    clock:    &'parts mut Clock,
    /// Watchdog, which the long pauses feed.
    watchdog: &'parts mut Watchdog,
}

impl Registers<'_> {
    /// Move one bit to the display.
    fn bit(&mut self, level: Level) {
        CLOCK.set(Level::Low);
        TO.set(level);
        self.clock.pause(HALF);
        CLOCK.set(Level::High);
        self.clock.pause(HALF);
    }

    /// Wait for the display.
    fn pause(&mut self, millis: u32) {
        self.watchdog.feed();
        self.clock.pause(Span::millis(millis));
        self.watchdog.feed();
    }

    /// Read the first byte of the identification.
    fn read_kind(&mut self) -> Kind {
        self.send(0xFB, &[0x13]);
        SELECT.set(Level::Low);
        self.write(Word::Command(0x04));
        self.bit(Level::Low);
        let mut first = 0_u8;
        for _ in 0..8_u8 {
            self.bit(Level::Low);
            first = first.wrapping_shl(1) | u8::from(FROM.level() == Level::High);
        }
        SELECT.set(Level::High);
        self.clock.pause(HALF);
        self.send(0xFB, &[0]);
        if first == WIDE { Kind::Wide } else { Kind::Narrow }
    }

    /// Send a command with its data.
    fn send(&mut self, command: u8, data: &[u8]) {
        for word in iter::once(Word::Command(command)).chain(data.iter().copied().map(Word::Data)) {
            SELECT.set(Level::Low);
            self.write(word);
            SELECT.set(Level::High);
            self.clock.pause(HALF);
        }
    }

    /// Set the display up with the commands of the public drivers for the
    /// ST7796S, for the points of the LTDC.
    fn set_up(&mut self) -> Kind {
        for pin in [SELECT, CLOCK, TO] {
            pin.drive(Level::High);
        }
        FROM.listen(Pull::Up);
        for (level, millis) in [(Level::High, 5), (Level::Low, 20), (Level::High, 150)] {
            Pin::DISPLAY_RESET.drive(level);
            self.pause(millis);
        }
        self.send(0xF0, &[0xC3]);
        self.send(0xF0, &[0x96]);
        self.send(0xB0, &[0x00]);
        let kind = self.read_kind();
        let (porch, inversion) = match kind {
            Kind::Narrow => (45, 0x20),
            Kind::Wide => (50, 0x21),
        };
        self.send(0x11, &[]);
        self.pause(150);
        self.send(0x36, &[0xCC]);
        self.send(0x3A, &[0x55]);
        self.send(0xB4, &[0x01]);
        self.send(0xB5, &[8, 4, 0, porch]);
        self.send(0xB6, &[0xA0, 0x02, 0x3B]);
        self.send(0xE8, &[0x40, 0x8A, 0x00, 0x00, 0x29, 0x19, 0xA5, 0x33]);
        self.send(0xC1, &[0x06]);
        self.send(0xC2, &[0xA7]);
        self.send(0xC5, &[0x18]);
        self.pause(20);
        self.send(0xE0, &[0xF0, 0x09, 0x0B, 0x06, 0x04, 0x15, 0x2F, 0x54, 0x42, 0x3C, 0x17, 0x14, 0x18, 0x1B]);
        self.send(0xE1, &[0xE0, 0x09, 0x0B, 0x06, 0x04, 0x03, 0x2B, 0x43, 0x42, 0x3B, 0x16, 0x14, 0x17, 0x1B]);
        self.pause(20);
        self.send(0xF0, &[0x3C]);
        self.send(0xF0, &[0x69]);
        self.send(inversion, &[]);
        self.pause(20);
        self.send(0x29, &[]);
        self.pause(20);
        kind
    }

    /// Send nine bits: 0 for a command, then the byte.
    fn write(&mut self, word: Word) {
        let (first, byte) = match word {
            Word::Command(byte) => (Level::Low, byte),
            Word::Data(byte) => (Level::High, byte),
        };
        self.bit(first);
        for shift in (0..8_u32).rev() {
            self.bit(if byte.wrapping_shr(shift) & 1 == 0 { Level::Low } else { Level::High });
        }
    }
}

/// Start the display with its light.
pub fn start(clock: &mut Clock, watchdog: &mut Watchdog) {
    let kind = Registers { clock, watchdog }.set_up();
    start_clock(clock);
    start_lines(kind);
    Pin::BACKLIGHT.set(Level::High);
}

/// Start PLL3 with 11 MHz for the points, from the HSI of 64 MHz.
fn start_clock(clock: &mut Clock) {
    RCC.pllckselr().modify(|source| {
        source.set_pllsrc(Pllsrc::Hsi);
        source.set_divm(PLL, Pllm::Div32);
    });
    RCC.pllcfgr().modify(|config| {
        config.set_pllfracen(PLL, false);
        config.set_pllvcosel(PLL, Pllvcosel::WideVco);
        config.set_pllrge(PLL, Pllrge::Range2);
        config.set_divpen(PLL, false);
        config.set_divqen(PLL, false);
        config.set_divren(PLL, true);
    });
    RCC.plldivr(PLL).write(|dividers| {
        dividers.set_plln(Plln::Mul88);
        dividers.set_pllp(Plldiv::Div2);
        dividers.set_pllq(Plldiv::Div2);
        dividers.set_pllr(Plldiv::Div16);
    });
    RCC.cr().modify(|control| control.set_pllon(PLL, true));
    // Without the clock the display stays dark, and all others go on.
    let _runs = clock.wait(LOCK, || RCC.cr().read().pllrdy(PLL));
}

/// Let the LTDC show the picture.
fn start_lines(kind: Kind) {
    RCC.apb3enr().modify(|clocks| clocks.set_ltdcen(true));
    let _enabled = RCC.apb3enr().read();
    for (pins, function) in [(&LINES[..], 14), (&OTHER_LINES, 9)] {
        for pin in pins {
            pin.connect(function, Pull::None);
        }
    }
    let (sync, back): (u16, u16) = match kind {
        Kind::Narrow => (30, 45),
        Kind::Wide => (50, 50),
    };
    let left = sync.saturating_add(back);
    let [width, height]: [u16; 2] = [HEIGHT, WIDTH].map(u32::saturating_cast);
    let right = left.saturating_add(width).saturating_sub(1);
    let bottom = height.saturating_add(ABOVE);
    LTDC.sscr().write(|config| {
        config.set_hsw(sync.saturating_sub(1));
        config.set_vsh(3);
    });
    LTDC.bpcr().write(|config| {
        config.set_ahbp(left.saturating_sub(1));
        config.set_avbp(ABOVE);
    });
    LTDC.awcr().write(|config| {
        config.set_aaw(right);
        config.set_aah(bottom);
    });
    LTDC.twcr().write(|config| {
        config.set_totalw(right.saturating_add(38));
        config.set_totalh(bottom.saturating_add(8));
    });
    LTDC.bccr().write(|_black| {});
    let layer = LTDC.layer(0);
    layer.whpcr().write(|window| {
        window.set_whstpos(left);
        window.set_whsppos(right);
    });
    layer.wvpcr().write(|window| {
        window.set_wvstpos(ABOVE.saturating_add(1));
        window.set_wvsppos(bottom);
    });
    layer.pfcr().write(|format| format.set_pf(Pf::Rgb565));
    layer.cacr().write(|blend| blend.set_consta(u8::MAX));
    layer.dccr().write(|_black| {});
    layer.bfcr().write(|blend| {
        blend.set_bf1(Bf1::Constant);
        blend.set_bf2(Bf2::Constant);
    });
    layer.cfbar().write(|place| place.set_cfbadd(ADDRESS));
    let pitch: u16 = HEIGHT.saturating_mul(POINT).saturating_cast();
    layer.cfblr().write(|line| {
        line.set_cfbp(pitch);
        // The unit wants the bytes of a line and 7.
        line.set_cfbll(pitch.saturating_add(7));
    });
    layer.cfblnr().write(|lines| lines.set_cfblnbr(height));
    layer.cr().write(|control| control.set_len(true));
    LTDC.srcr().write(|reload| reload.set_imr(true));
    LTDC.gcr().write(|control| {
        control.set_pcpol(Pcpol::FallingEdge);
        control.set_ltdcen(true);
    });
}
