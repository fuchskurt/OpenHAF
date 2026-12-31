//! Setup of the hardware and start of the tasks.

#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::{
        Irqs,
        checksum::Checker,
        chip,
        control_board::ControlBoard,
        converter::Converter,
        eeprom::Eeprom,
        keep::{self, Keeper},
        loads::{self, Loads, Pins},
        serial::Memory,
        switches::Switches,
    },
    tasks::{control, converter, counter, guard, office, office::Office, power, radio, storage, supervisor, switches},
    wires::{Wires, connect},
};
use core::cell::RefCell;
use cortex_m_rt::entry;
use ecam_control::pulses::{Encoder, Meter};
use ecam_settings::image::Reader as Image;
use embassy_executor::{Executor, InterruptExecutor, SpawnError, SpawnToken, Spawner};
use embassy_stm32::{
    Config,
    Peripherals,
    exti::ExtiInput,
    gpio::{Input, Level, Output, Pull, Speed},
    interrupt,
    interrupt::{InterruptExt as _, Priority},
    rcc::{Pll, PllMul, PllPreDiv, PllRDiv, PllSource, Sysclk},
    wdg::IndependentWatchdog,
};
use static_cell::StaticCell;

/// Timeout of the watchdog in µs, 65 periods of 256 clocks of 32 kHz as in the
/// original.
const TIMEOUT: u32 = 520_000;

/// Priority of [`HIGH`], below all interrupts of the drivers. The Cortex-M0+
/// only has the upper two of the four bits.
const BELOW_DRIVERS: Priority = Priority::P8;

/// Executor of the loads, the guard and the measurements.
static HIGH: InterruptExecutor = InterruptExecutor::new();

/// Executor of all other tasks.
static LOW: StaticCell<Executor> = StaticCell::new();

/// Link and settings.
static OFFICE: StaticCell<RefCell<Office>> = StaticCell::new();

/// Channels between the tasks.
static WIRES: StaticCell<Wires> = StaticCell::new();

/// Parameters and their places in the EEPROM.
static IMAGE: StaticCell<Image> = StaticCell::new();

/// Tasks that need the settings.
struct Late {
    /// Control board.
    board:   ControlBoard,
    /// Program and actuators.
    control: control::Ports,
    /// Office.
    office:  office::Ports,
    /// Radio module.
    radio:   (radio::Parts, radio::Ports),
    /// Cause of the last reset.
    reset:   u32,
    /// Parameters in the EEPROM.
    storage: storage::Ports,
}

/// Interrupt of [`HIGH`], whose USART is not used.
#[interrupt]
fn USART2() { poll_high(); }

/// Get the clocks: 64 MHz from the internal oscillator.
fn clocks() -> Config {
    let mut config = Config::default();
    config.rcc.pll = Some(Pll {
        source: PllSource::Hsi,
        prediv: PllPreDiv::Div1,
        mul:    PllMul::Mul8,
        divp:   None,
        divq:   None,
        divr:   Some(PllRDiv::Div2),
    });
    config.rcc.sys = Sysclk::Pll1R;
    config
}

/// Set up the hardware and run the tasks.
#[entry]
fn main() -> ! {
    chip::start_watchdog();
    loads::off();
    let reset = chip::reset_cause();
    let keeper = keep::open(reset);
    start(embassy_stm32::init(clocks()), reset, keeper)
}

/// Poll the executor [`HIGH`].
#[expect(unsafe_code, reason = "the executor asks for its interrupt")]
fn poll_high() {
    // SAFETY: only the interrupt that `HIGH` was started with calls this.
    unsafe { HIGH.on_interrupt() }
}

/// Read the settings and start the tasks that need them.
#[embassy_executor::task]
async fn settle(spawner: Spawner, mut eeprom: Eeprom, mut checker: Checker, late: Late) {
    let image = IMAGE.init_with(Image::default);
    storage::read(image, &mut eeprom, &mut checker, &late.control.sign).await;
    let (parameters, map) = image.finish();
    let settings = parameters.settings();
    let office: &'static RefCell<Office> =
        OFFICE.init(RefCell::new(Office::new(parameters, checker, late.reset, late.office)));
    begin(spawner, control::run(settings, late.control));
    begin(spawner, office::run(late.board, office));
    let (parts, radio) = late.radio;
    begin(spawner, radio::run(parts, office, radio));
    begin(spawner, storage::run(eeprom, map, office, late.storage));
}

/// Spawn `task` in the thread executor.
fn begin<S>(executor: Spawner, task: Result<SpawnToken<S>, SpawnError>) {
    if let Ok(token) = task {
        executor.spawn(token);
    }
}

/// Start the tasks.
fn start(chip: Peripherals, reset: u32, keeper: Keeper) -> ! {
    let loads = Loads::new(Pins {
        auxiliary: chip.PB15,
        boiler:    chip.PA15,
        brew:      chip.PB3,
        grinder:   chip.PD3,
        heater:    chip.PB4,
        home:      chip.PA12,
        limiter:   chip.TIM1,
        outlet:    chip.PD0,
        pump:      chip.PD2,
        spare:     chip.PD1,
        timer:     chip.TIM3,
        unused:    (chip.PB5, chip.PC14, chip.PC15),
        up:        chip.PA11,
    });
    let mut watchdog = IndependentWatchdog::new(chip.IWDG, TIMEOUT);
    watchdog.pet();
    let ports = connect(WIRES.init_with(Wires::new));

    let zero = ExtiInput::new_async(chip.PF0, chip.EXTI0, Pull::None, Irqs);
    let meter = ExtiInput::new_async(chip.PA2, chip.EXTI2, Pull::None, Irqs);
    let turns = ExtiInput::new_async(chip.PA3, chip.EXTI3, Pull::None, Irqs);
    let sensors = Converter::new(chip.ADC1, chip.DMA1_CH1, chip.PA0, chip.PA4);
    let inputs = Switches {
        codes:     [
            Input::new(chip.PB14, Pull::None),
            Input::new(chip.PB10, Pull::None),
            Input::new(chip.PB11, Pull::None),
            Input::new(chip.PA8, Pull::None),
        ],
        container: Input::new(chip.PC7, Pull::None),
        home:      Input::new(chip.PB2, Pull::None),
        key:       Input::new(chip.PF1, Pull::None),
        pb12:      Input::new(chip.PB12, Pull::None),
        pressed:   Input::new(chip.PB1, Pull::None),
        tank:      Input::new(chip.PC6, Pull::None),
        water:     Input::new(chip.PB13, Pull::None),
    };
    interrupt::USART2.set_priority(BELOW_DRIVERS);
    let high = HIGH.start(interrupt::USART2);
    if let (Ok(power), Ok(guard), Ok(converter), Ok(switches), Ok(flow), Ok(encoder)) = (
        power::run(zero, loads, ports.power),
        guard::run(ports.guard, keeper),
        converter::run(sensors, ports.converter),
        switches::run(inputs, ports.switches),
        counter::measure(meter, Meter::default(), ports.flow),
        counter::run(turns, Encoder::default(), ports.encoder),
    ) {
        high.spawn(power);
        high.spawn(guard);
        high.spawn(converter);
        high.spawn(switches);
        high.spawn(flow);
        high.spawn(encoder);
    }

    let eeprom = Eeprom { controller: chip.I2C1, scl: chip.PB6, sda: chip.PB7 };
    let module = radio::Parts {
        disable: Output::new(chip.PC13, Level::High, Speed::Low),
        memory:  Memory::new(),
        reads:   chip.DMA1_CH5,
        rx:      chip.PB9,
        tx:      chip.PB8,
        usart:   chip.USART3,
        writes:  chip.DMA1_CH4,
    };
    let checker = Checker::new(chip.CRC);
    let late = Late {
        board: ControlBoard::new(chip.SPI1, (chip.PA5, chip.PA6, chip.PA7), (chip.DMA1_CH2, chip.DMA1_CH3)),
        control: ports.control,
        office: ports.office,
        radio: (module, ports.radio),
        reset,
        storage: ports.storage,
    };
    LOW.init(Executor::new()).run(|low| {
        begin(low, supervisor::run(watchdog, ports.watch));
        begin(low, settle(low, eeprom, checker, late));
    })
}
