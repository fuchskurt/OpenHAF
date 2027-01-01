//! Setup of the hardware and start of the tasks.

#![expect(unsafe_code, reason = "an executor runs in an interrupt")]

#[cfg(not(feature = "surface"))]
use crate::board::lamps::Buzzer;
use crate::{
    board::{
        Irqs,
        areas,
        clocks,
        lamps::{Backlight, Keys},
        link::{self, Link},
        memory,
        painter::Painter,
        panel::{Lines, Registers},
        shelf::Shelf,
        touch,
    },
    tasks,
    wires::{Hand, Wires},
};
#[cfg(feature = "surface")]
use crate::{
    board::{
        heat::Sensor,
        tones::{self, Buzzer},
    },
    tasks::supervisor::health::Health,
};
use cortex_m::peripheral::{Peripherals as Core, SCB};
use cortex_m_rt::entry;
use ecam_display::trial::Program;
#[cfg(feature = "surface")]
use ecam_display::trial::Trial;
use ecam_pictures::sector::{Content, LENGTH};
use ecam_screen::client::Vitals;
#[cfg(feature = "surface")]
use ecam452_display_chip::mark;
use ecam452_display_chip::{checksum::Checker, flash::Flash, supply, version};
use embassy_executor::{Executor, InterruptExecutor, SpawnError, SpawnToken, Spawner};
use embassy_stm32::{
    Peripherals,
    exti::ExtiInput,
    gpio::Pull,
    interrupt,
    interrupt::{InterruptExt as _, Priority},
    wdg::IndependentWatchdog,
};
use static_cell::{ConstStaticCell, StaticCell};

/// Clocks of the fast bus for one of the external flash, which takes 104 MHz.
#[cfg(feature = "surface")]
const DIVIDER: u8 = 4;

/// Timeout of the watchdog in µs. The loader has started it with about as much.
const TIMEOUT: u32 = 4_000_000;

/// Priority of [`HIGH`], below all interrupts of the drivers.
const BELOW_DRIVERS: Priority = Priority::P8;

/// Executor of the touch panel, which interrupts the other one.
static HIGH: InterruptExecutor = InterruptExecutor::new();

/// Executor of all other tasks.
static LOW: StaticCell<Executor> = StaticCell::new();

/// What the touch panel tells.
static HAND: Hand = Hand::new();

/// Sector that is written into the external flash.
static CONTENT: ConstStaticCell<Content> = ConstStaticCell::new([0; LENGTH]);

/// What the tasks share.
static WIRES: StaticCell<Wires> = StaticCell::new();

/// What the start has set up before the peripherals.
struct Start {
    /// CRC unit.
    checker: Checker,
    /// Caches, for the strip.
    #[cfg(feature = "surface")]
    scb:     SCB,
    /// External flash.
    shelf:   Shelf,
    /// Trial of this start.
    #[cfg(feature = "surface")]
    trial:   Trial,
    /// Version of the firmware.
    version: [u8; 3],
    /// What the board knows of itself.
    vitals:  Vitals,
}

/// Spawn `task`.
fn begin<S>(executor: Spawner, task: Result<SpawnToken<S>, SpawnError>) {
    if let Ok(token) = task {
        executor.spawn(token);
    }
}

/// Poll the executor [`HIGH`]. This UART is not used.
#[interrupt]
fn UART8() {
    // SAFETY: only the interrupt that `HIGH` was started with calls this.
    unsafe { HIGH.on_interrupt() }
}

/// Run the program, which the starter has brought into the RAM.
#[entry]
fn main() -> ! {
    let Some(mut core) = Core::take() else { SCB::sys_reset() };
    areas::set_up(&mut core);
    let is_full = supply::set_up();
    #[cfg(feature = "surface")]
    let trial = mark::read().unwrap_or(Trial::cooler());
    #[cfg(feature = "surface")]
    let (program, clocks, divider) = if is_full && trial.program() == Program::Fast {
        (Program::Fast, clocks::fast(), DIVIDER)
    } else {
        (Program::Steady, clocks::steady(), 1)
    };
    #[cfg(not(feature = "surface"))]
    let (program, clocks, divider) = (Program::Plain, clocks::steady(), 1);
    let chip = embassy_stm32::init(clocks);
    let checker = Checker::new();
    let flash = Flash::open(divider);
    #[cfg(feature = "surface")]
    let shelf = Shelf::new(flash, checker, core.MPU);
    #[cfg(not(feature = "surface"))]
    let shelf = Shelf::new(flash, checker);
    let vitals = Vitals { frame: None, heat: None, needs_plug: !is_full, pictures: shelf.version(), program, rate: 0 };
    start(chip, Start {
        checker,
        #[cfg(feature = "surface")]
        scb: core.SCB,
        shelf,
        #[cfg(feature = "surface")]
        trial,
        version: version::read().unwrap_or_default(),
        vitals,
    })
}

/// Start the tasks.
fn start(chip: Peripherals, parts: Start) -> ! {
    let mut watchdog = IndependentWatchdog::new(chip.IWDG1, TIMEOUT);
    watchdog.pet();
    let backlight = Backlight::new(chip.TIM3, chip.PB5);
    let keys = Keys::new((chip.PE4, chip.PE5, chip.PE6, chip.PC13));
    let Some(memory) = memory::take() else { SCB::sys_reset() };
    #[cfg(not(feature = "surface"))]
    let buzzer = Buzzer::new(chip.TIM2, chip.PA5);
    #[cfg(feature = "surface")]
    let buzzer = Buzzer::new(
        tones::Parts {
            channels: (chip.DMA1_CH2, chip.DMA1_CH3),
            clocks:   (chip.TIM7, chip.TIM6),
            pin:      chip.PA5,
            timer:    chip.TIM2,
        },
        &mut memory.buffers.tones,
    );
    #[cfg(not(feature = "surface"))]
    let painter = Painter::new(chip.DMA2D, memory.points);
    #[cfg(feature = "surface")]
    let painter = Painter::new(chip.DMA2D, memory.dots, memory.points, parts.scb);
    #[cfg(feature = "surface")]
    let health = Health::new(Sensor::new(chip.DTS), parts.trial);
    let link = Link::new(
        link::Parts {
            channels: (chip.DMA1_CH0, chip.DMA1_CH1),
            pins:     (chip.PB13, chip.PB14, chip.PB15),
            spi:      chip.SPI2,
        },
        &mut memory.buffers.blocks,
    );
    let touch = touch::Parts {
        bus:     chip.I2C3,
        message: ExtiInput::new_async(chip.PE1, chip.EXTI1, Pull::Up, Irqs),
        scl:     chip.PA8,
        sda:     chip.PC9,
    };
    let lines = Lines::new_with_pins(
        chip.LTDC, chip.PE14, chip.PC6, chip.PA4, chip.PE13, chip.PD10, chip.PE12, chip.PA3, chip.PB8, chip.PB9,
        chip.PA6, chip.PE11, chip.PB10, chip.PB11, chip.PC7, chip.PD3, chip.PB0, chip.PA11, chip.PC0, chip.PB1,
        chip.PE15, Irqs,
    );
    let screen = tasks::screen::Parts {
        lines,
        painter,
        registers: Registers::new(chip.PA1, chip.PD0, chip.PC10, chip.PC11, chip.PD7),
    };
    let wires: &'static Wires = WIRES.init_with(|| Wires::new(parts.version, parts.shelf, parts.vitals, &HAND));
    interrupt::UART8.set_priority(BELOW_DRIVERS);
    if let Ok(token) = tasks::touch::run(touch, &HAND) {
        HIGH.start(interrupt::UART8).spawn(token);
    }
    LOW.init(Executor::new()).run(|executor| {
        #[cfg(not(feature = "surface"))]
        begin(executor, tasks::supervisor::run(watchdog, wires));
        #[cfg(feature = "surface")]
        begin(executor, tasks::supervisor::run(watchdog, health, wires));
        begin(executor, tasks::link::run(link, parts.checker, wires));
        begin(executor, tasks::light::run(backlight, keys, wires));
        begin(executor, tasks::sound::run(buzzer, wires));
        begin(executor, tasks::store::run(CONTENT.take(), parts.checker, wires));
        begin(executor, tasks::screen::run(screen, wires));
    })
}
