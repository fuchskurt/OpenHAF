//! Setup of the hardware and start of the tasks.

use crate::{
    board::{
        Irqs,
        checksum::Checker,
        lamps::{Backlight, Buzzer, Keys},
        link::{self, Link},
        memory,
        painter::Painter,
        panel::{Lines, Registers},
        touch,
    },
    tasks,
    wires::Wires,
};
use cortex_m::peripheral::SCB;
use cortex_m_rt::entry;
use embassy_executor::{Executor, SpawnError, SpawnToken, Spawner};
use embassy_stm32::{
    Config,
    Peripherals,
    exti::ExtiInput,
    gpio::Pull,
    rcc::{APBPrescaler, LsConfig, Pll, PllDiv, PllMul, PllPreDiv, PllSource, SupplyConfig, VoltageScale, mux::Saisel},
    wdg::IndependentWatchdog,
};
use static_cell::StaticCell;

/// Version of the firmware.
const VERSION: [u8; 3] = [
    number(env!("CARGO_PKG_VERSION_MAJOR")),
    number(env!("CARGO_PKG_VERSION_MINOR")),
    number(env!("CARGO_PKG_VERSION_PATCH")),
];

/// Timeout of the watchdog in µs. The loader has started it with about as much.
const TIMEOUT: u32 = 4_000_000;

/// Executor of all tasks.
static EXECUTOR: StaticCell<Executor> = StaticCell::new();

/// What the tasks share.
static WIRES: StaticCell<Wires> = StaticCell::new();

/// Spawn `task`.
fn begin<S>(executor: Spawner, task: Result<SpawnToken<S>, SpawnError>) {
    if let Ok(token) = task {
        executor.spawn(token);
    }
}

/// Get the clocks: 64 MHz from the HSI as after a reset, half of it for the
/// peripherals, and PLL3 with 11 MHz for the points of the display.
fn clocks() -> Config {
    let mut config = Config::default();
    let rcc = &mut config.rcc;
    rcc.apb1_pre = APBPrescaler::Div2;
    rcc.apb2_pre = APBPrescaler::Div2;
    rcc.apb3_pre = APBPrescaler::Div2;
    rcc.apb4_pre = APBPrescaler::Div2;
    rcc.hsi48 = None;
    rcc.ls = LsConfig::off();
    // SPI2 has the HSI.
    rcc.mux.spi123sel = Saisel::Per;
    rcc.pll3 = Some(Pll {
        source: PllSource::Hsi,
        prediv: PllPreDiv::Div32,
        mul:    PllMul::Mul88,
        divp:   None,
        divq:   None,
        divr:   Some(PllDiv::Div16),
        fracn:  None,
    });
    // This is the state after a reset. The register takes only one write until
    // the supply is lost, and a wrong one stops the chip.
    rcc.supply_config = SupplyConfig::Default;
    // Embassy has no wait states of the flash for the scales 2 and 3 of this
    // chip and stops with them.
    rcc.voltage_scale = VoltageScale::Scale1;
    config
}

/// Set up the hardware and run the tasks.
#[entry]
fn main() -> ! { start(embassy_stm32::init(clocks())) }

/// Get the number of a version.
const fn number(text: &str) -> u8 {
    let number = u8::from_str_radix(text, 10);
    assert!(number.is_ok(), "a byte has each number of the version");
    if let Ok(value) = number { value } else { 0 }
}

/// Start the tasks.
fn start(chip: Peripherals) -> ! {
    let mut watchdog = IndependentWatchdog::new(chip.IWDG1, TIMEOUT);
    watchdog.pet();
    let backlight = Backlight::new(chip.TIM3, chip.PB5);
    let buzzer = Buzzer::new(chip.TIM2, chip.PA5);
    let keys = Keys::new((chip.PE4, chip.PE5, chip.PE6, chip.PC13));
    let Some(buffers) = memory::take() else { SCB::sys_reset() };
    let link = Link::new(
        link::Parts {
            channels: (chip.DMA1_CH0, chip.DMA1_CH1),
            pins:     (chip.PB13, chip.PB14, chip.PB15),
            spi:      chip.SPI2,
        },
        &mut buffers.blocks,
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
        painter: Painter::new(chip.DMA2D, &buffers.points),
        registers: Registers::new(chip.PA1, chip.PD0, chip.PC10, chip.PC11, chip.PD7),
    };
    let checker = Checker::new(chip.CRC);
    let wires: &'static Wires = WIRES.init_with(|| Wires::new(VERSION));
    EXECUTOR.init(Executor::new()).run(|executor| {
        begin(executor, tasks::supervisor::run(watchdog, wires));
        begin(executor, tasks::link::run(link, checker, wires));
        begin(executor, tasks::light::run(backlight, keys, wires));
        begin(executor, tasks::sound::run(buzzer, wires));
        begin(executor, tasks::touch::run(touch, wires));
        begin(executor, tasks::screen::run(screen, wires));
    })
}
