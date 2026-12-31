//! SPI slave for the control board, which has no chip select. An interrupt
//! takes the first two bytes, which tell the length, and the DMA the others.

use ecam_protocol::{
    exchange::{Exchange, Outcome},
    frame::{Frame, LONGEST},
};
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
use embassy_time::{Duration, Instant, with_timeout};
use portable_atomic::{AtomicU8, Ordering, fence};

/// Alternate function of SPI1 at its pins.
const FUNCTION: u8 = 0;

/// Time without a byte after which the slave starts anew, so that a false edge
/// of the clock does not shift the next frame.
const IDLE: Duration = Duration::from_millis(55);

/// Longest time from the first to the last byte of an exchange, and longest
/// wait for a pause after it.
const LIMIT: Duration = Duration::from_millis(36);

/// Pause after which the next byte begins a frame, longer than the gap between
/// two bytes.
const PAUSE: Duration = Duration::from_millis(2);

/// Times without a byte after which the reply is too old, about 0.5 s.
const ROUNDS: u8 = 10;

/// Channel of the receiver, `DMA1_CH2`.
const RECEIVER: usize = 1;

/// Request of the receiver at the DMAMUX.
const RECEIVER_REQUEST: u8 = 16;

/// Channel of the transmitter, `DMA1_CH3`.
const TRANSMITTER: usize = 2;

/// Request of the transmitter at the DMAMUX.
const TRANSMITTER_REQUEST: u8 = 17;

/// End of the exchange: whether it is complete.
static ENDED: Signal<CriticalSectionRawMutex, bool> = Signal::new();

/// Running exchange, shared with the interrupts.
static EXCHANGE: Mutex<CriticalSectionRawMutex, Option<Exchange>> = Mutex::new(None);

/// Bytes that arrived without the DMA.
static HEARD: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Bytes that the DMA sends: the reply and zeros.
static REPLY: Buffer = [const { AtomicU8::new(0) }; LONGEST];

/// Bytes that the DMA has received.
static REQUEST: Buffer = [const { AtomicU8::new(0) }; LONGEST];

/// Memory that the DMA uses beside the program.
type Buffer = [AtomicU8; LONGEST];

/// The control board has sent nothing for a while.
pub struct Silent;

/// Slave, which exchanges one frame at a time.
pub struct ControlBoard {
    /// Channels of the receiver and of the transmitter.
    _channels: (Peri<'static, DMA1_CH2>, Peri<'static, DMA1_CH3>),
    /// Clock, answers and requests.
    _pins:     [Flex<'static>; 3],
    /// Peripheral.
    _spi:      Peri<'static, SPI1>,
}

impl ControlBoard {
    /// Send `reply` while the next request arrives, and get the request. `None`
    /// if the exchange broke off. Then the next one begins only after a pause,
    /// because the slave cannot get in step within a frame.
    ///
    /// # Errors
    ///
    /// [`Silent`] if the reply has become too old.
    #[expect(clippy::needless_pass_by_ref_mut, reason = "there is one exchange at a time")]
    pub async fn exchange(&mut self, reply: &Frame) -> Result<Option<Frame>, Silent> {
        let mut rounds = 0..ROUNDS;
        loop {
            if rounds.next().is_none() {
                return Err(Silent);
            }
            arm(reply);
            if with_timeout(IDLE, HEARD.wait()).await.is_ok() {
                break;
            }
        }
        let is_complete = with_timeout(LIMIT, ENDED.wait()).await == Ok(true);
        let exchange = EXCHANGE.lock(|place| {
            // The interrupt drops what still arrives.
            drain();
            place.take()
        });
        if is_complete {
            fence(Ordering::Acquire);
            return Ok(exchange.map(|own| own.finish(REQUEST.iter().map(|byte| byte.load(Ordering::Relaxed)))));
        }
        let start = Instant::now();
        while with_timeout(PAUSE, HEARD.wait()).await.is_ok() && start.elapsed() < LIMIT {}
        Ok(None)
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
        interrupt::SPI1.set_priority(Priority::P0);
        interrupt::DMA1_CHANNEL2_3.set_priority(Priority::P0);
        Self { _channels: channels, _pins: [sck, miso, mosi], _spi: spi }
    }
}

/// Handle the end of the received bytes.
#[interrupt]
fn DMA1_CHANNEL2_3() {
    EXCHANGE.lock(|_| {
        let flags = pac::DMA1.isr().read();
        let has_failed = flags.teif(RECEIVER);
        // Without a flag the end belongs to an exchange that was given up.
        if has_failed || flags.tcif(RECEIVER) {
            stop(RECEIVER);
            // More bytes must not reach the exchange before the task has it.
            pac::SPI1.cr2().modify(|control| {
                control.set_errie(false);
                control.set_rxdmaen(false);
            });
            ENDED.signal(!has_failed);
        }
    });
}

/// Handle the first bytes and errors.
#[interrupt]
fn SPI1() { EXCHANGE.lock(serve); }

/// Start an exchange with `reply` and an empty FIFO.
fn arm(reply: &Frame) {
    EXCHANGE.lock(|place| {
        stop(RECEIVER);
        stop(TRANSMITTER);
        // Only a reset empties the FIFO.
        pac::RCC.apbrstr2().modify(|resets| resets.set_spi1rst(true));
        pac::RCC.apbrstr2().modify(|resets| resets.set_spi1rst(false));
        // Nothing of the exchange before counts for this one.
        interrupt::SPI1.unpend();
        interrupt::DMA1_CHANNEL2_3.unpend();
        ENDED.reset();
        HEARD.reset();
        *place = Some(Exchange::new(reply));
    });
    for (place, byte) in REPLY.iter().zip(reply.bytes().iter().copied().chain([0; LONGEST])) {
        place.store(byte, Ordering::Relaxed);
    }
    let spi = pac::SPI1;
    spi.cr1().write(|control| {
        control.set_cpha(Cpha::SecondEdge);
        control.set_cpol(Cpol::IdleHigh);
        control.set_mstr(Mstr::Slave);
        // Always selected.
        control.set_ssm(true);
        control.set_ssi(false);
    });
    start(TRANSMITTER, &REPLY, LONGEST, |control| control.set_dir(Dir::FromMemory));
    spi.cr2().write(|control| {
        control.set_ds(Ds::Bits8);
        control.set_frxth(Frxth::Quarter);
        control.set_rxneie(true);
        control.set_errie(true);
        control.set_txdmaen(true);
    });
    enable_interrupts();
    spi.cr1().modify(|control| control.set_spe(true));
}

/// Let the interrupt drop the bytes. Errors no longer call it, because one that
/// lasts would call it again and again.
fn drain() {
    stop(RECEIVER);
    pac::SPI1.cr2().modify(|control| {
        control.set_errie(false);
        control.set_rxdmaen(false);
        control.set_rxneie(true);
    });
}

/// Let the interrupts run.
#[expect(unsafe_code, reason = "the driver has no other interrupts")]
fn enable_interrupts() {
    for own in [interrupt::SPI1, interrupt::DMA1_CHANNEL2_3] {
        // SAFETY: both only use state in a mutex, and no lock is held here.
        unsafe { own.enable() }
    }
}

/// Handle received bytes and errors of the `running` exchange. Without one, the
/// bytes are dropped.
#[optimize(speed)]
fn serve(running: &mut Option<Exchange>) {
    let spi = pac::SPI1;
    HEARD.signal(());
    let Some(ref mut exchange) = *running else {
        while spi.sr().read().rxne() {
            let _byte: u8 = spi.dr8().read();
        }
        return;
    };
    let status = spi.sr().read();
    let mut outcome = if status.ovr() || status.modf() { Outcome::Reject } else { Outcome::Continue };
    // Afterwards the bytes belong to the DMA, also in an interrupt that is
    // late.
    let takes_bytes = spi.cr2().read().rxneie();
    while takes_bytes && outcome == Outcome::Continue && spi.sr().read().rxne() {
        outcome = exchange.receive(spi.dr8().read());
    }
    match outcome {
        Outcome::Continue => {},
        Outcome::Reject => {
            *running = None;
            drain();
            ENDED.signal(false);
        },
        Outcome::Rest(count) => {
            start(RECEIVER, &REQUEST, count, |control| {
                control.set_tcie(true);
                control.set_teie(true);
            });
            spi.cr2().modify(|control| {
                control.set_rxneie(false);
                control.set_rxdmaen(true);
            });
        },
    }
}

/// Let `channel` move `count` bytes between the SPI and `buffer`.
fn start(channel: usize, buffer: &'static Buffer, count: usize, adjust: impl FnOnce(&mut Cr)) {
    let own = pac::DMA1.ch(channel);
    own.par().write_value(pac::SPI1.dr8().as_ptr().expose_provenance().saturating_cast());
    own.mar().write_value(buffer.as_ptr().expose_provenance().saturating_cast());
    own.ndtr().write(|rest| rest.set_ndt(count.min(LONGEST).saturating_cast()));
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
