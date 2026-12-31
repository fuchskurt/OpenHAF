//! Talks with the remote control. The serial port and the desk wake it.

use super::now;
use crate::{
    board::System,
    channels::{
        Commands,
        Report,
        port::{Reader, Writer},
    },
    office::{Action, Office},
};
use core::future::pending;
use deskshift_model::{
    checksum::Checksum,
    command::Command,
    observation::{Diagnosis, Status},
    settings::Settings,
};
use deskshift_protocol::{
    frame::{Packet, Parser, Received},
    reply::{Identity, Reply, UNASKED},
    request::Request,
};
use embassy_futures::select::{Either3, select3};
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_io_async::{Read, Write};

/// Shortest time between two states, which change with each step of a leg.
const PAUSE: Duration = Duration::from_millis(50);

/// Longest time to send a frame.
const SENDING: Duration = Duration::from_millis(100);

/// Most bytes that are handled at once.
const CHUNK: usize = 32;

/// Channels of the task.
#[derive(Debug)]
pub struct Ports {
    /// Commands for the lift.
    pub commands: &'static Commands,
    /// Measurements and counts.
    pub report:   Reader<Report>,
    /// Settings.
    pub settings: Writer<Settings>,
    /// State of the desk.
    pub status:   Reader<Status>,
}

/// Remote control with its port.
struct Talk<W, C> {
    /// Calculator of the checksums.
    checksum: C,
    /// Interval of the measurements.
    interval: Option<Duration>,
    /// Time of the next measurements.
    next:     Instant,
    /// Requests and settings.
    office:   Office,
    /// Collected bytes.
    parser:   Parser,
    /// Transmitter.
    sender:   W,
}

impl<W, C> Talk<W, C>
where
    W: Write,
    C: Checksum,
{
    /// Handle a `packet`.
    #[optimize(size)]
    async fn handle(&mut self, packet: &Packet, ports: &Ports) {
        self.office.count_received();
        self.office.update(ports.report.latest(), uptime());
        let Some(request) = Request::from_packet(packet) else {
            return self.send(Reply::Invalid, packet.tag).await;
        };
        let (reply, action) = self.office.request(request);
        // The desk gets a command before its answer is on the line. Settings
        // take the same way, so that a later movement finds them.
        match action {
            // The chip may reset as soon as the desk gets it.
            Action::Command(Command::Restart) | Action::None | Action::Stream(_) => {},
            Action::Command(command) => ports.commands.send(command).await,
            Action::Reset | Action::Settings => {
                ports.commands.send(Command::Configure(self.office.settings())).await;
            },
        }
        self.send(reply, packet.tag).await;
        match action {
            Action::Reset => {
                // The settings come before the note that ends it.
                ports.settings.set(self.office.settings());
                ports.commands.send(Command::Wipe).await;
                let _flushed = with_timeout(SENDING, self.sender.flush()).await;
                ports.commands.send(Command::Restart).await;
            },
            Action::Command(Command::Restart) => {
                let _flushed = with_timeout(SENDING, self.sender.flush()).await;
                ports.commands.send(Command::Restart).await;
            },
            Action::Command(_) | Action::None => {},
            Action::Settings => {
                ports.settings.set(self.office.settings());
                self.send(Reply::Settings(self.office.settings()), UNASKED).await;
            },
            Action::Stream(interval) => {
                self.interval = interval.map(|time| Duration::from_millis(time.millis().into()));
                self.next = Instant::now();
            },
        }
    }

    /// Send a message. A line that does not take it loses it.
    #[optimize(size)]
    async fn send(&mut self, reply: Reply, tag: u8) {
        if let Some(frame) = reply.to_packet(tag).to_frame(&mut self.checksum) {
            let _sent = with_timeout(SENDING, self.sender.write_all(frame.as_slice())).await;
        }
    }
}

/// Serve the remote control.
#[inline]
pub async fn run<S, R, W, C>(
    mut receiver: R,
    sender: W,
    checksum: C,
    (identity, settings): (Identity, Settings),
    mut ports: Ports,
) -> !
where
    S: System,
    R: Read,
    W: Write,
    C: Checksum,
{
    let mut talk = Talk {
        checksum,
        interval: None,
        next: Instant::now(),
        office: Office::new(identity, settings),
        parser: Parser::default(),
        sender,
    };
    // The remote control learns that the desk has started again.
    talk.send(Reply::Identity(identity), UNASKED).await;
    let mut told = Instant::now();
    loop {
        let mut bytes = [0; CHUNK];
        let state = async {
            Timer::at(told).await;
            ports.status.changed().await
        };
        let stream = async {
            match talk.interval {
                Some(_) => Timer::at(talk.next).await,
                None => pending().await,
            }
        };
        match select3(receiver.read(&mut bytes), state, stream).await {
            Either3::First(Ok(count)) => {
                for &byte in bytes.iter().take(count) {
                    match talk.parser.receive(byte, &mut talk.checksum) {
                        Received::Packet(packet) => {
                            talk.handle(&packet, &ports).await;
                        },
                        Received::Damaged => {
                            talk.office.count_damaged();
                        },
                        Received::Nothing => {},
                    }
                }
            },
            Either3::First(Err(_)) => {
                talk.office.count_damaged();
                talk.parser.reset();
            },
            Either3::Second(status) => {
                told = Instant::now().saturating_add(PAUSE);
                talk.office.update(ports.report.latest(), uptime());
                talk.office.observe(status);
                talk.send(Reply::Status(status), UNASKED).await;
            },
            Either3::Third(()) => {
                talk.next = Instant::now().saturating_add(talk.interval.unwrap_or(PAUSE));
                // The state again, in case that its last frame was damaged.
                talk.send(Reply::Status(talk.office.status()), UNASKED).await;
                let diagnosis = ports.report.latest().diagnosis;
                talk.send(Reply::Diagnosis(Diagnosis { at: now(), ..diagnosis }), UNASKED).await;
            },
        }
    }
}

/// Get the time since the start in seconds.
fn uptime() -> u32 { Instant::now().as_secs().saturating_cast() }

#[cfg(test)]
mod tests {
    use super::Talk;
    use crate::{
        channels::{
            Commands,
            wiring::{Wires, connect},
        },
        office::Office,
    };
    use alloc::{boxed::Box, vec, vec::Vec};
    use core::{convert::Infallible, future::ready};
    use deskshift_model::{checksum::Software, command::Command, settings::Settings, units::Height};
    use deskshift_protocol::{frame::Parser, reply::Identity, request::Request};
    use embassy_futures::block_on;
    use embassy_time::Instant;
    use embedded_io_async::{ErrorType, Write};

    /// Transmitter that notes the waiting commands at each write and flush.
    struct Line(&'static Commands, Vec<usize>);

    impl ErrorType for Line {
        type Error = Infallible;
    }

    #[expect(clippy::missing_trait_methods, reason = "the default of the trait is right")]
    impl Write for Line {
        fn flush(&mut self) -> impl Future<Output = Result<(), Infallible>> {
            self.1.push(self.0.len());
            ready(Ok(()))
        }

        fn write(&mut self, buf: &[u8]) -> impl Future<Output = Result<usize, Infallible>> {
            self.1.push(self.0.len());
            ready(Ok(buf.len()))
        }
    }

    #[test]
    fn a_restart_follows_its_answer_and_a_stop_comes_before() {
        for (request, command, waiting) in
            [(Request::Restart, Command::Restart, vec![0, 0]), (Request::Stop, Command::Stop, vec![1])]
        {
            let wired = connect(Box::leak(Box::new(Wires::new())));
            assert!(wired.is_some(), "all ports are there");
            let Some(ports) = wired.map(|all| all.remote) else { return };
            let identity = Identity {
                firmware: [1, 2, 3],
                highest:  Height::from_millimetres(1_260),
                lowest:   Height::from_millimetres(620),
                protocol: 1,
                reset:    0,
            };
            let mut talk = Talk {
                checksum: Software::default(),
                interval: None,
                next:     Instant::from_ticks(0),
                office:   Office::new(identity, Settings::default()),
                parser:   Parser::default(),
                sender:   Line(ports.commands, Vec::new()),
            };
            block_on(talk.handle(&request.to_packet(5), &ports));
            assert_eq!(talk.sender.1, waiting, "{request:?}: commands at each write and flush");
            assert_eq!(ports.commands.try_receive(), Ok(command), "{request:?}: the command");
        }
    }
}
