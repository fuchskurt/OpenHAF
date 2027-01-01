//! SPI slave for the display board, which has no chip select. The DMA moves the
//! whole block of both directions. Its interrupt at the end starts the next
//! exchange at once, with the last reply if the task has no new one yet.

use core::{array, cell::Cell};
use ecam_display::exchange::{Block, LENGTH};
use embassy_stm32::{
    Peri,
    gpio::{AfType, Flex, OutputType, Pull, Speed},
    interrupt,
    interrupt::{InterruptExt as _, Priority},
    pac::{
        self,
        bdma::{
            regs::Cr,
            vals::{Dir, Pl},
        },
        spi::vals::{Cpha, Cpol, Ds, Frxth, Mstr},
    },
    peripherals::{DMA1_CH2, DMA1_CH3, PA5, PA6, PA7, SPI1},
    rcc,
};
use embassy_sync::{
    blocking_mutex::{Mutex, raw::CriticalSectionRawMutex},
    signal::Signal,
};
use embassy_time::{Duration, with_timeout};
use portable_atomic::{AtomicU8, Ordering, fence};

/// Alternate function of SPI1 at its pins.
const FUNCTION: u8 = 0;

/// Interval between two looks at an exchange that does not end.
const LOOK: Duration = Duration::from_millis(5);

/// Looks without a byte after which an exchange that has begun is given up,
/// 10 ms. The display board pauses for 30 ms after a damaged block.
const STALLED: u8 = 2;

/// Looks without an exchange after which the reply is too old, 15 ms. Bits
/// that are no byte end with them, too.
const WAITING: u8 = 3;

/// Channel of the receiver, `DMA1_CH2`.
const RECEIVER: usize = 1;

/// Request of the receiver at the DMAMUX.
const RECEIVER_REQUEST: u8 = 16;

/// Channel of the transmitter, `DMA1_CH3`.
const TRANSMITTER: usize = 2;

/// Request of the transmitter at the DMAMUX.
const TRANSMITTER_REQUEST: u8 = 17;

/// End of an exchange, with the place of its block.
static ENDED: Signal<CriticalSectionRawMutex, Half> = Signal::new();

/// Places that the exchange uses, shared with the interrupt.
static PLACES: Mutex<CriticalSectionRawMutex, Cell<Places>> =
    Mutex::new(Cell::new(Places { is_offered: false, received: Half::First, sent: Half::First }));

/// Blocks that the DMA sends.
static REPLIES: [Buffer; 2] = [const { [const { AtomicU8::new(0) }; LENGTH] }; 2];

/// Blocks that the DMA has received.
static REQUESTS: [Buffer; 2] = [const { [const { AtomicU8::new(0) }; LENGTH] }; 2];

/// Memory that the DMA uses beside the program.
type Buffer = [AtomicU8; LENGTH];

/// One of two buffers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Half {
    /// First one.
    First,
    /// Second one.
    Second,
}

impl Half {
    /// Get the buffer.
    const fn of(self, buffers: &'static [Buffer; 2]) -> &'static Buffer {
        let [first, second] = buffers.each_ref();
        match self {
            Self::First => first,
            Self::Second => second,
        }
    }

    /// Get the other one.
    const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// Places of the running exchange.
#[derive(Clone, Copy)]
struct Places {
    /// Whether the other reply is newer and complete.
    is_offered: bool,
    /// Place of the received block.
    received:   Half,
    /// Place of the reply.
    sent:       Half,
}

/// Progress of the running exchange.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Progress {
    /// Whether the clock has begun a byte.
    is_busy: bool,
    /// Bytes that are missing.
    left:    usize,
}

impl Progress {
    /// Whether bytes have come.
    const fn has_bytes(self) -> bool { self.left < LENGTH }

    /// Whether not a single bit has come.
    const fn is_none(self) -> bool { !self.is_busy && !self.has_bytes() }

    /// Read the progress.
    fn now() -> Self {
        Self {
            is_busy: pac::SPI1.sr().read().bsy(),
            left:    pac::DMA1.ch(RECEIVER).ndtr().read().ndt().saturating_cast(),
        }
    }
}

/// Slave, which exchanges one block at a time.
pub struct ControlBoard {
    /// Channels of the receiver and of the transmitter.
    _channels: (Peri<'static, DMA1_CH2>, Peri<'static, DMA1_CH3>),
    /// Clock, answers and requests.
    _pins:     [Flex<'static>; 3],
    /// Peripheral.
    _spi:      Peri<'static, SPI1>,
    /// Progress of an exchange that stands still and is given up.
    stalled:   Option<Progress>,
}

impl ControlBoard {
    /// Send `reply` from the next exchange on, and wait for the end of one.
    /// `None` if none ends in time. Then a new reply is due.
    pub async fn exchange(&mut self, reply: &Block) -> Option<Block> {
        offer(reply, self.stalled.take());
        let mut last = Progress::now();
        let mut quiet = 0_u8;
        loop {
            if let Ok(place) = with_timeout(LOOK, ENDED.wait()).await {
                fence(Ordering::Acquire);
                let mut bytes = place.of(&REQUESTS).iter();
                return Some(array::from_fn(|_| bytes.next().map_or(0, |byte| byte.load(Ordering::Relaxed))));
            }
            let present = Progress::now();
            quiet = if present == last { quiet.saturating_add(1) } else { 0 };
            last = present;
            if quiet >= if present.has_bytes() { STALLED } else { WAITING } {
                self.stalled = Some(present);
                return None;
            }
        }
    }

    /// Set the slave up. It does not answer before the first exchange.
    pub fn new(
        spi: Peri<'static, SPI1>,
        (clock, answers, requests): (Peri<'static, PA5>, Peri<'static, PA6>, Peri<'static, PA7>),
        channels: (Peri<'static, DMA1_CH2>, Peri<'static, DMA1_CH3>),
    ) -> Self {
        let [mut sck, mut miso, mut mosi] = [Flex::new(clock), Flex::new(answers), Flex::new(requests)];
        sck.set_as_af_unchecked(FUNCTION, AfType::input(Pull::None));
        miso.set_as_af_unchecked(FUNCTION, AfType::output(OutputType::PushPull, Speed::High));
        mosi.set_as_af_unchecked(FUNCTION, AfType::input(Pull::None));
        rcc::enable_and_reset::<SPI1>();
        pac::RCC.ahbenr().modify(|clocks| clocks.set_dma1en(true));
        for (channel, request) in [(RECEIVER, RECEIVER_REQUEST), (TRANSMITTER, TRANSMITTER_REQUEST)] {
            pac::DMAMUX1.ccr(channel).write(|route| route.set_dmareq_id(request));
        }
        // Without an exchange there is no progress.
        pac::DMA1.ch(RECEIVER).ndtr().write(|rest| rest.set_ndt(LENGTH.saturating_cast()));
        interrupt::DMA1_CHANNEL2_3.set_priority(Priority::P0);
        enable_interrupt();
        Self { _channels: channels, _pins: [sck, miso, mosi], _spi: spi, stalled: None }
    }
}

/// Handle the end of the received bytes: start the next exchange.
#[interrupt]
fn DMA1_CHANNEL2_3() {
    PLACES.lock(|shared| {
        // Without a flag the end belongs to an exchange that was given up.
        if pac::DMA1.isr().read().tcif(RECEIVER) {
            let mut places = shared.get();
            let ended = places.received;
            places.received = ended.other();
            shared.set(begin(places));
            ENDED.signal(ended);
        }
    });
}

/// Start an exchange with an empty FIFO, and get its places. Errors need no
/// interrupt: they stop the DMA, and the exchange stands still.
#[optimize(speed)]
fn begin(places: Places) -> Places {
    stop(RECEIVER);
    stop(TRANSMITTER);
    // Only a reset empties the FIFO.
    pac::RCC.apbrstr2().modify(|resets| resets.set_spi1rst(true));
    pac::RCC.apbrstr2().modify(|resets| resets.set_spi1rst(false));
    interrupt::DMA1_CHANNEL2_3.unpend();
    let sent = if places.is_offered { places.sent.other() } else { places.sent };
    let spi = pac::SPI1;
    spi.cr1().write(|control| {
        control.set_cpha(Cpha::SecondEdge);
        control.set_cpol(Cpol::IdleHigh);
        control.set_mstr(Mstr::Slave);
        // Always selected.
        control.set_ssm(true);
        control.set_ssi(false);
    });
    start(RECEIVER, places.received.of(&REQUESTS), |control| control.set_tcie(true));
    start(TRANSMITTER, sent.of(&REPLIES), |control| control.set_dir(Dir::FromMemory));
    spi.cr2().write(|control| {
        control.set_ds(Ds::Bits8);
        control.set_frxth(Frxth::Quarter);
        control.set_rxdmaen(true);
        control.set_txdmaen(true);
    });
    spi.cr1().modify(|control| control.set_spe(true));
    Places { is_offered: false, sent, ..places }
}

/// Let the interrupt run.
#[expect(unsafe_code, reason = "the driver has no other interrupt")]
fn enable_interrupt() {
    // SAFETY: it only uses state in a mutex, and no lock is held here.
    unsafe { interrupt::DMA1_CHANNEL2_3.enable() }
}

/// Send `reply` at once if no exchange has begun or the one that has stands
/// still since `stalled`, else from the next one on.
fn offer(reply: &Block, stalled: Option<Progress>) {
    let sent = PLACES.lock(|shared| {
        // The interrupt must not send a block that is half written.
        let places = Places { is_offered: false, ..shared.get() };
        shared.set(places);
        places.sent
    });
    for (place, &byte) in sent.other().of(&REPLIES).iter().zip(reply) {
        place.store(byte, Ordering::Relaxed);
    }
    PLACES.lock(|shared| {
        let places = Places { is_offered: true, ..shared.get() };
        let present = Progress::now();
        shared.set(if present.is_none() || stalled == Some(present) { begin(places) } else { places });
    });
}

/// Let `channel` move a block between the SPI and `buffer`.
#[optimize(speed)]
fn start(channel: usize, buffer: &'static Buffer, adjust: impl FnOnce(&mut Cr)) {
    let own = pac::DMA1.ch(channel);
    own.par().write_value(pac::SPI1.dr8().as_ptr().expose_provenance().saturating_cast());
    own.mar().write_value(buffer.as_ptr().expose_provenance().saturating_cast());
    own.ndtr().write(|rest| rest.set_ndt(LENGTH.saturating_cast()));
    // The channel sees the bytes that the program has written.
    fence(Ordering::Release);
    own.cr().write(|control| {
        adjust(control);
        control.set_minc(true);
        control.set_pl(Pl::VeryHigh);
    });
    own.cr().modify(|control| control.set_en(true));
}

/// Stop `channel` and clear its flags.
fn stop(channel: usize) {
    pac::DMA1.ch(channel).cr().write(|_| {});
    pac::DMA1.ifcr().write(|flags| flags.set_gif(channel, true));
}
