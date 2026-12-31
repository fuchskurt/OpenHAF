//! Hardware setup and start of the tasks.

use crate::{
    board::{
        Irqs,
        checker::{self, Checker, Unit},
        chip::{Chip, reset_flags},
        clock,
        clocks,
        converter,
        lift::{self, Desk},
        motors,
        serial,
        watchdog::{Feeder, TIMEOUT},
    },
    tasks::{self, Records},
};
use controller::PROFILE;
use cortex_m_rt::entry;
use deskshift_app::{
    board::System as _,
    channels::wiring::{self, Ports, Wires},
    storage::{Layout, Memory, Store},
};
use deskshift_loader::{PAGE_U32, RECORDS_U32};
use deskshift_model::legs::Legs;
use deskshift_protocol::{VERSION, reply::Identity};
use embassy_executor::{Executor, InterruptExecutor, SpawnError, SpawnToken, Spawner};
use embassy_futures::block_on;
use embassy_stm32::{
    Peripherals,
    flash::{self, FLASH_SIZE, Flash},
    interrupt,
    interrupt::{InterruptExt as _, Priority},
    usart::Uart,
    wdg::IndependentWatchdog,
};
use static_cell::StaticCell;

/// Pages of the records.
const PAGES: u32 = 3;

/// Records in the last three pages of the flash, which `memory.x` leaves out.
const LAYOUT: Layout = Layout { offset: RECORDS_U32, page: PAGE_U32, pages: PAGES };

const _: () = {
    let end = RECORDS_U32.strict_add(PAGE_U32.strict_mul(PAGES));
    assert!(end.saturating_cast::<usize>() == FLASH_SIZE, "the records end with the flash");
};

/// Priority of [`HIGH`], below all interrupts of the drivers. The Cortex-M0+
/// only has the upper two of the four bits.
const BELOW_DRIVERS: Priority = Priority::P8;

/// Memory of the converter.
static FRAMES: StaticCell<converter::Memory> = StaticCell::new();

/// Memory of the receiver.
static BYTES: StaticCell<serial::Memory> = StaticCell::new();

/// CRC unit.
static UNIT: StaticCell<Unit> = StaticCell::new();

/// Executor of the lift, the guard and the watch over the currents.
static HIGH: InterruptExecutor = InterruptExecutor::new();

/// Executor of all other tasks.
static LOW: StaticCell<Executor> = StaticCell::new();

/// Channels between the tasks.
static WIRES: StaticCell<Wires> = StaticCell::new();

/// Interrupt of [`HIGH`], whose USART is not used.
#[interrupt]
fn USART2() { poll_high(); }

/// Spawn `task` in the thread executor.
fn begin<S>(executor: Spawner, task: Result<SpawnToken<S>, SpawnError>) {
    if let Ok(token) = task {
        executor.spawn(token);
    }
}

/// Get what the remote control may ask for, with the flags of the last reset.
fn identity(reset: u8) -> Identity {
    let travel = PROFILE.travel;
    Identity {
        firmware: version(),
        highest: PROFILE.scale.height(Legs::both(travel.highest)),
        lowest: PROFILE.scale.height(Legs::both(travel.lowest)),
        protocol: VERSION,
        reset,
    }
}

/// Set up the hardware and run the tasks.
#[entry]
fn main() -> ! {
    let reset = reset_flags();
    start(embassy_stm32::init(clocks::config()), reset)
}

/// Poll the executor [`HIGH`].
#[expect(unsafe_code, reason = "the executor asks for its interrupt")]
fn poll_high() {
    // SAFETY: only the interrupt that `HIGH` was started with calls this.
    unsafe { HIGH.on_interrupt() }
}

/// Start the tasks.
#[optimize(size)]
fn start(chip: Peripherals, reset: u8) -> ! {
    // The motors come first, so that their enable lines are low.
    let (desk, surge) = Desk::new(lift::Parts {
        adc:     chip.ADC1,
        channel: chip.DMA1_CH1,
        inputs:  converter::Pins {
            current_one: chip.PB10,
            current_two: chip.PB2,
            hall_one:    chip.PA3,
            hall_two:    chip.PB1,
            pressure_a:  chip.PA6,
            pressure_b:  chip.PA7,
            supply:      chip.PB11,
            temperature: chip.PB12,
        },
        memory:  FRAMES.init_with(converter::Memory::new),
        motors:  motors::Pins {
            down_one:    chip.PA8,
            down_two:    chip.PA10,
            enable_down: chip.PB15,
            enable_up:   chip.PB14,
            up_one:      chip.PC6,
            up_two:      chip.PC7,
        },
        ready:   chip.PA2,
        sensors: chip.PC13,
        timers:  motors::Timers { down: chip.TIM1, enable: chip.TIM15, up: chip.TIM3 },
    });
    clock::start(chip.TIM17);
    let Some(ports) = wiring::connect(WIRES.init_with(Wires::new)) else { Chip::reset() };
    let Ports { guard, keeper, lift, remote, supervisor } = ports;
    let Ok(unit) = checker::unit(chip.CRC) else { Chip::reset() };
    let checker = Checker(UNIT.init(unit));
    let driver = Flash::new(chip.FLASH, Irqs, flash::Config::default());
    let store: Records = block_on(async {
        let mut records = Store::open(driver, checker, LAYOUT).await;
        // Without room the first movement ends with a fault.
        let _prepared = records.prepare().await;
        records
    });
    let Memory { experience, note, settings } = store.memory();
    let Ok(port) = Uart::new(chip.USART1, chip.PB6, chip.PB7, chip.DMA1_CH2, chip.DMA1_CH3, Irqs, serial::config())
    else {
        Chip::reset()
    };
    let line = serial::split(port, BYTES.init_with(serial::Memory::new));
    // The watchdog of the loader runs since its jump and resets the chip 2 s
    // after it at the latest, unless the supervisor has fed this one.
    let feeder = Feeder(IndependentWatchdog::new(chip.IWDG, TIMEOUT));

    interrupt::USART2.set_priority(BELOW_DRIVERS);
    let high = HIGH.start(interrupt::USART2);
    let (Ok(moving), Ok(guarding), Ok(watching)) =
        (tasks::lift(desk, settings, (note, experience), lift), tasks::guard(guard), tasks::current(surge))
    else {
        Chip::reset()
    };
    high.spawn(moving);
    high.spawn(guarding);
    high.spawn(watching);
    LOW.init(Executor::new()).run(|low| {
        begin(low, tasks::supervisor(feeder, supervisor));
        begin(low, tasks::keeper(store, keeper));
        begin(low, tasks::remote(line, checker, (identity(reset), settings), remote));
    })
}

/// Get the version of the firmware: major, minor and patch.
fn version() -> [u8; 3] {
    [env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR"), env!("CARGO_PKG_VERSION_PATCH")]
        .map(|number| number.parse().unwrap_or(0))
}
