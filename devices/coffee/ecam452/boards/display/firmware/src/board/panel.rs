//! Display: the registers of its controller, and the LTDC.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::board::memory::Half;
use core::{iter, ptr::with_exposed_provenance};
use ecam_screen::draw::scene::{HEIGHT, WIDTH};
#[cfg(feature = "surface")]
use embassy_stm32::pac::rcc::vals::{Plldiv, Plln};
use embassy_stm32::{
    Peri,
    gpio::{Input, Level, Output, Pull, Speed},
    ltdc::{Ltdc, LtdcConfiguration, LtdcLayer, LtdcLayerConfig, PixelFormat, PolarityActive, PolarityEdge, Rgb565},
    pac,
    peripherals,
};
use embassy_time::{Duration, Timer, block_for, with_timeout};

/// Half of a clock for the registers.
const HALF: Duration = Duration::from_micros(1);

/// First byte of the identification of a display with longer pauses.
const WIDE: u8 = 0x54;

/// Longest time until a picture is shown. One takes 23 ms.
const FRAME: Duration = Duration::from_millis(100);

/// Times that a picture is offered. An older error ends the first time.
const ATTEMPTS: u8 = 3;

/// Bytes of a line of the picture.
const PITCH: u16 = HEIGHT.strict_mul(2);

/// Looks at PLL3 until a change has failed, 1 ms at least.
#[cfg(feature = "surface")]
const LOOKS: u32 = 50_000;

/// Lines of the LTDC.
pub type Lines = Ltdc<'static, peripherals::LTDC, Rgb565>;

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

/// Pictures for a second.
#[cfg(feature = "surface")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    /// 60.
    Fast,
    /// About 50, with which each start begins.
    Slow,
}

/// Lines to the registers of the controller.
pub struct Registers {
    /// Clock.
    clock:  Output<'static>,
    /// Data from the display.
    from:   Input<'static>,
    /// Reset, active low.
    reset:  Output<'static>,
    /// Chip select.
    select: Output<'static>,
    /// Data to the display.
    to:     Output<'static>,
}

impl Registers {
    /// Move one bit to the display.
    fn bit(&mut self, level: Level) {
        self.clock.set_low();
        self.to.set_level(level);
        block_for(HALF);
        self.clock.set_high();
        block_for(HALF);
    }

    /// Create them while the display is in its reset.
    pub fn new(
        reset: Peri<'static, peripherals::PA1>,
        select: Peri<'static, peripherals::PD0>,
        clock: Peri<'static, peripherals::PC10>,
        to: Peri<'static, peripherals::PC11>,
        from: Peri<'static, peripherals::PD7>,
    ) -> Self {
        Self {
            clock:  Output::new(clock, Level::High, Speed::Low),
            from:   Input::new(from, Pull::Up),
            reset:  Output::new(reset, Level::Low, Speed::Low),
            select: Output::new(select, Level::High, Speed::Low),
            to:     Output::new(to, Level::High, Speed::Low),
        }
    }

    /// Read the first byte of the identification.
    fn read_kind(&mut self) -> Kind {
        self.send(0xFB, &[0x13]);
        self.select.set_low();
        self.write(Word::Command(0x04));
        self.bit(Level::Low);
        let mut first = 0_u8;
        for _ in 0..8_u8 {
            self.bit(Level::Low);
            first = first.wrapping_shl(1) | u8::from(self.from.is_high());
        }
        self.select.set_high();
        block_for(HALF);
        self.send(0xFB, &[0]);
        if first == WIDE { Kind::Wide } else { Kind::Narrow }
    }

    /// Send a command with its data.
    fn send(&mut self, command: u8, data: &[u8]) {
        for word in iter::once(Word::Command(command)).chain(data.iter().copied().map(Word::Data)) {
            self.select.set_low();
            self.write(word);
            self.select.set_high();
            block_for(HALF);
        }
    }

    /// Set the display up with the commands of the public drivers for the
    /// ST7796S, for the points of the LTDC.
    async fn set_up(&mut self) -> Kind {
        for (level, millis) in [(Level::High, 5), (Level::Low, 20), (Level::High, 150)] {
            self.reset.set_level(level);
            Timer::after_millis(millis).await;
        }
        self.send(0xF0, &[0xC3]);
        self.send(0xF0, &[0x96]);
        self.send(0xB0, &[0x00]);
        let kind = self.read_kind();
        let porch = match kind {
            Kind::Narrow => 45,
            Kind::Wide => 50,
        };
        self.send(0x11, &[]);
        Timer::after_millis(150).await;
        self.send(0x36, &[0xCC]);
        self.send(0x3A, &[0x55]);
        self.send(0xB4, &[0x01]);
        self.send(0xB5, &[8, 4, 0, porch]);
        self.send(0xB6, &[0xA0, 0x02, 0x3B]);
        self.send(0xE8, &[0x40, 0x8A, 0x00, 0x00, 0x29, 0x19, 0xA5, 0x33]);
        self.send(0xC1, &[0x06]);
        self.send(0xC2, &[0xA7]);
        self.send(0xC5, &[0x18]);
        Timer::after_millis(20).await;
        self.send(0xE0, &[0xF0, 0x09, 0x0B, 0x06, 0x04, 0x15, 0x2F, 0x54, 0x42, 0x3C, 0x17, 0x14, 0x18, 0x1B]);
        self.send(0xE1, &[0xE0, 0x09, 0x0B, 0x06, 0x04, 0x03, 0x2B, 0x43, 0x42, 0x3B, 0x16, 0x14, 0x17, 0x1B]);
        Timer::after_millis(20).await;
        self.send(0xF0, &[0x3C]);
        self.send(0xF0, &[0x69]);
        // Both kinds show the negative of a picture without this.
        self.send(0x21, &[]);
        Timer::after_millis(20).await;
        self.send(0x29, &[]);
        Timer::after_millis(20).await;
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

/// Display that shows one of the pictures.
pub struct Panel {
    /// Lines to the registers, which keep their levels.
    _registers: Registers,
    /// Kind of the display.
    #[cfg(feature = "surface")]
    kind:       Kind,
    /// LTDC.
    lines:      Lines,
    /// Pictures for a second.
    #[cfg(feature = "surface")]
    rate:       Rate,
}

impl Panel {
    /// Change the pictures for a second. If the clock for them does not come,
    /// the display has the slow one again.
    #[cfg(feature = "surface")]
    pub fn change(&mut self, rate: Rate) {
        self.lines.disable();
        self.rate = rate;
        if set_clock(self.kind, rate).is_none() {
            self.rate = Rate::Slow;
            let _may_fail = set_clock(self.kind, Rate::Slow);
        }
        self.lines.enable();
    }

    /// Get the pictures for a second.
    #[cfg(feature = "surface")]
    pub const fn hertz(&self) -> u8 {
        match (self.rate, self.kind) {
            (Rate::Fast, _) => 60,
            (Rate::Slow, Kind::Narrow) => 51,
            (Rate::Slow, Kind::Wide) => 48,
        }
    }

    /// Show a picture from the next frame on.
    pub async fn show(&mut self, half: Half) {
        for _ in 0..ATTEMPTS {
            let shown = self.lines.set_buffer(LtdcLayer::Layer1, place(half));
            if matches!(with_timeout(FRAME, shown).await, Ok(Ok(()))) {
                return;
            }
        }
    }

    /// Set the display up with a picture.
    pub async fn start(mut registers: Registers, mut lines: Lines, half: Half) -> Self {
        let kind = registers.set_up().await;
        let (h_sync, h_back_porch) = match kind {
            Kind::Narrow => (30, 45),
            Kind::Wide => (50, 50),
        };
        lines.init(&LtdcConfiguration {
            active_height: WIDTH,
            active_width: HEIGHT,
            data_enable_polarity: PolarityActive::ActiveLow,
            h_back_porch,
            h_front_porch: 38,
            h_sync,
            h_sync_polarity: PolarityActive::ActiveLow,
            pixel_clock_polarity: PolarityEdge::FallingEdge,
            v_back_porch: 4,
            v_front_porch: 8,
            v_sync: 4,
            v_sync_polarity: PolarityActive::ActiveLow,
        });
        let layer = LtdcLayer::Layer1;
        lines.init_layer(
            &LtdcLayerConfig {
                layer,
                pixel_format: PixelFormat::Rgb565,
                window_x0: 0,
                window_x1: HEIGHT,
                window_y0: 0,
                window_y1: WIDTH,
            },
            None,
        );
        // This LTDC wants the bytes of a line and 7, and the driver gives it 3.
        pac::LTDC.layer(0).cfblr().write(|line| {
            line.set_cfbll(PITCH.saturating_add(7));
            line.set_cfbp(PITCH);
        });
        let mut panel = Self {
            #[cfg(feature = "surface")]
            kind,
            _registers: registers,
            lines,
            #[cfg(feature = "surface")]
            rate: Rate::Slow,
        };
        panel.show(half).await;
        panel
    }
}

/// Get the place of a picture for the driver.
const fn place(half: Half) -> *const () { with_exposed_provenance(half.address()) }

/// Set PLL3, which makes the clock of the points, `None` if it does not run.
#[cfg(feature = "surface")]
fn set_clock(kind: Kind, rate: Rate) -> Option<()> {
    // A clock of 2 MHz, 433 or 458 clocks for a line, and 496 lines.
    let (factor, divider) = match (rate, kind) {
        (Rate::Slow, _) => (88_u16, 16_u8),
        (Rate::Fast, Kind::Narrow) => (129, 20),
        (Rate::Fast, Kind::Wide) => (150, 22),
    };
    let until = |is_ready: bool| (0..LOOKS).any(|_| pac::RCC.cr().read().pllrdy(2) == is_ready);
    pac::RCC.cr().modify(|control| control.set_pllon(2, false));
    let has_stopped = until(false);
    if has_stopped {
        pac::RCC.plldivr(2).modify(|dividers| {
            dividers.set_plln(Plln::from_bits(factor.saturating_sub(1)));
            dividers.set_pllr(Plldiv::from_bits(divider.saturating_sub(1)));
        });
    }
    // The display needs its clock also if the change has failed.
    pac::RCC.cr().modify(|control| control.set_pllon(2, true));
    (until(true) && has_stopped).then_some(())
}
