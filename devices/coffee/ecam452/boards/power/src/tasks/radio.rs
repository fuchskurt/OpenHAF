//! Radio module, which can be turned off.

use crate::{
    board::{
        Irqs,
        chip,
        serial::{Memory, Serial, config},
    },
    tasks::{office::Office, until},
    wires::{Deliveries, Event},
};
use core::cell::RefCell;
use ecam_protocol::{
    link::{After, told},
    module::Supervisor,
    packet::{Packet, Parser},
};
use embassy_futures::{
    select::{Either5, select, select5},
    yield_now,
};
use embassy_stm32::{
    Peri,
    gpio::Output,
    peripherals::{DMA1_CH4, DMA1_CH5, PB8, PB9, USART3},
    usart::Uart,
};
use embassy_time::{Duration, Ticker, Timer, with_timeout};

/// Longest time to send a packet.
const LIMIT: Duration = Duration::from_millis(100);

/// Interval between two looks at the state, which is sent when it changes.
const LOOK: Duration = Duration::from_millis(100);

/// Looks after which the state is sent in any case.
const LOOKS: u8 = 10;

/// Time in which the last bytes of an answer leave the port.
const REST: Duration = Duration::from_millis(2);

/// Most bytes that are handled at once.
const CHUNK: usize = 16;

/// Peripherals of the port.
pub struct Parts {
    /// Low turns the module on.
    pub disable: Output<'static>,
    /// Memory of the receiver.
    pub memory:  Memory,
    /// DMA channel of the receiver.
    pub reads:   Peri<'static, DMA1_CH5>,
    /// Receiver.
    pub rx:      Peri<'static, PB9>,
    /// Transmitter.
    pub tx:      Peri<'static, PB8>,
    /// Peripheral.
    pub usart:   Peri<'static, USART3>,
    /// DMA channel of the transmitter.
    pub writes:  Peri<'static, DMA1_CH4>,
}

/// Channels of the task.
pub struct Ports {
    /// Change of the settings or of the supervision.
    pub configured: &'static Event,
    /// Messages for the module.
    pub messages:   &'static Deliveries,
}

/// Port with its parser.
struct Talk<'port> {
    /// Looks since the state was sent.
    looks:  u8,
    /// Office.
    office: &'static RefCell<Office>,
    /// Collected bytes.
    parser: Parser,
    /// Peripheral.
    serial: Serial<'port>,
    /// What the last state told.
    told:   u32,
}

impl<'port> Talk<'port> {
    /// Handle received `bytes`.
    async fn handle(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            let completed = self.office.borrow_mut().parse(&mut self.parser, byte);
            if let Some(packet) = completed {
                let (reply, after) = self.office.borrow_mut().request(&packet);
                if let Some(answer) = reply {
                    self.send(&answer).await;
                }
                if after == After::Restart {
                    Timer::after(REST).await;
                    chip::reset();
                }
            }
        }
    }

    /// Create the talk at `serial`.
    fn new(serial: Serial<'port>, office: &'static RefCell<Office>) -> Self {
        Self { looks: LOOKS, office, parser: Parser::default(), serial, told: 0 }
    }

    /// Wait for the next bytes, `None` for a line error. Nothing is lost if the
    /// caller stops waiting.
    async fn receive(&mut self) -> Option<([u8; CHUNK], usize)> {
        let mut bytes = [0; CHUNK];
        let count = self.serial.receiver.read(&mut bytes).await.ok()?;
        Some((bytes, count))
    }

    /// Send `packet`. A port that does not take it loses it and starts anew.
    async fn send(&mut self, packet: &Packet) {
        let wire = self.office.borrow_mut().encode(packet);
        if let Some(bytes) = wire
            && with_timeout(LIMIT, self.serial.transmitter.write(bytes.as_slice())).await.is_err()
        {
            self.parser.reset();
        }
    }

    /// Send the state if it has changed since the last look, or once in a
    /// while.
    async fn tell(&mut self) {
        let late = self.office.borrow_mut().expire();
        if let Some(answer) = late {
            self.send(&answer).await;
        }
        let state = self.office.borrow().tell();
        let present = told(&state);
        self.looks = self.looks.saturating_add(1);
        if self.looks >= LOOKS || self.told != present {
            self.looks = 0;
            self.told = present;
            self.send(&state).await;
        }
    }
}

/// Run the module.
#[embassy_executor::task]
pub async fn run(mut module_parts: Parts, office: &'static RefCell<Office>, ports: Ports) -> ! {
    let mut module = supervise(office);
    loop {
        // The port is off with the module, so that its pins do not supply it.
        module_parts.disable.set_high();
        while !module.is_on() {
            select(ports.configured.wait(), until(module.deadline())).await;
            module = supervise(office);
        }
        module_parts.disable.set_low();
        let port = Uart::new(
            module_parts.usart.reborrow(),
            module_parts.tx.reborrow(),
            module_parts.rx.reborrow(),
            module_parts.writes.reborrow(),
            module_parts.reads.reborrow(),
            Irqs,
            config(),
        );
        let Ok(uart) = port else {
            until(None).await;
            continue;
        };
        ports.messages.clear();
        let mut talk = Talk::new(Serial::new(uart, &mut module_parts.memory), office);
        let mut looks = Ticker::every(LOOK);
        while module.is_on() {
            let silent = until(module.deadline());
            match select5(talk.receive(), ports.messages.receive(), looks.next(), ports.configured.wait(), silent).await
            {
                Either5::First(Some((bytes, count))) => talk.handle(bytes.get(..count).unwrap_or_default()).await,
                Either5::First(None) => talk.parser.reset(),
                Either5::Second(message) => talk.send(&message).await,
                Either5::Third(()) => talk.tell().await,
                Either5::Fourth(()) | Either5::Fifth(()) => {},
            }
            module = supervise(office);
            // A port that always has bytes leaves time for the other tasks.
            yield_now().await;
        }
    }
}

/// Handle the time and the settings, and get the state.
fn supervise(office: &RefCell<Office>) -> Supervisor { office.borrow_mut().supervise() }
