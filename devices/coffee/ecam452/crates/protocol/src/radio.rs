//! Messages of the radio module.

#[cfg(test)] mod tests;

use crate::{
    machine::{Machine, code, switches},
    packet::Packet,
};
use ecam_model::{
    command::{Action, Command},
    demand::Heat,
    thermistor::Reading,
    units::Millilitres,
    view::Question,
};
use ecam_settings::{id::Id, parameters::Parameters};

/// Version of these messages.
const PROTOCOL: u8 = 1;
/// Bit of the kind of an answer.
const ANSWER: u8 = 0x80;
/// Kind of a request for the control board.
const DISPLAY: u8 = 7;
/// Number of the first bytes of the state that tell a change. The measurements
/// follow them.
const TOLD: usize = 16;
/// Kind of the message with the state.
const STATE: u8 = 0x40;
/// Kind of the message with a frame that the control board sent by itself.
const NOTICE: u8 = 0x41;
/// Most values of a request.
const VALUES: u8 = 40;

/// Function code to turn the machine off.
const OFF: u8 = 0x6B;
/// Function code to turn the machine on.
const ON: u8 = 0x6A;

/// Version of the firmware, that of the workspace.
const VERSION: [u8; 3] = [
    number(env!("CARGO_PKG_VERSION_MAJOR")),
    number(env!("CARGO_PKG_VERSION_MINOR")),
    number(env!("CARGO_PKG_VERSION_PATCH")),
];

/// Outcome of a request, its code in the answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Outcome {
    /// It is done.
    Done    = 0,
    /// It is not allowed, or not valid.
    Refused = 1,
    /// Another request waits for the control board.
    Busy    = 2,
    /// The control board did not answer.
    Silent  = 3,
}

impl Outcome {
    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    pub const fn code(self) -> u8 { self as u8 }
}

/// Direction of the power command.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    /// Off.
    Off,
    /// On.
    On,
}

impl Power {
    /// Get the command.
    pub fn command(self) -> Command {
        let function = match self {
            Self::Off => OFF,
            Self::On => ON,
        };
        Command { action: Action::Start, code: function, number: 1, ..Command::default() }
    }
}

/// Count of the beans by the radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stock {
    /// Enough are left.
    Enough,
    /// Few are left.
    Low,
}

/// What the link adds to the state of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Context {
    /// Alarms of the link itself, bits of the fourth byte.
    pub alarms: u8,
    /// Volume of the pump job.
    pub volume: Millilitres,
}

/// Request of the radio module.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request<'packet> {
    /// Tell how many beans are left.
    Beans(Stock),
    /// Pass an operation with its data on to the control board.
    Display {
        /// Data.
        data:   &'packet [u8],
        /// Operation.
        opcode: u8,
    },
    /// The module has started, or has found the power board again.
    Hello,
    /// Turn the machine on or off.
    Power(Power),
    /// Values of consecutive external identifiers.
    Read {
        /// Number of values.
        count: u8,
        /// First external identifier.
        first: u16,
    },
    /// Restart the chip, after which the loader takes another firmware.
    Restart,
    /// Set a value.
    Write {
        /// External identifier.
        external: u16,
        /// Value.
        value:    u32,
    },
}

impl<'packet> Request<'packet> {
    /// Get the request in `packet`, `None` if there is no such one.
    pub fn new(packet: &'packet Packet) -> Option<Self> {
        match (packet.kind(), packet.content()) {
            (1, &[]) => Some(Self::Hello),
            // The content keeps any other packet from causing a restart.
            (2, &[0xB0, 0x07]) => Some(Self::Restart),
            (3, &[0]) => Some(Self::Power(Power::Off)),
            (3, &[1]) => Some(Self::Power(Power::On)),
            (4, &[e0, e1, count @ 1..=VALUES]) => Some(Self::Read { count, first: u16::from_le_bytes([e0, e1]) }),
            (5, &[e0, e1, v0, v1, v2, v3]) => Some(Self::Write {
                external: u16::from_le_bytes([e0, e1]),
                value:    u32::from_le_bytes([v0, v1, v2, v3]),
            }),
            (6, &[0]) => Some(Self::Beans(Stock::Enough)),
            (6, &[1]) => Some(Self::Beans(Stock::Low)),
            (DISPLAY, content) => {
                let (&opcode, data) = content.split_first()?;
                Some(Self::Display { data, opcode })
            },
            _ => None,
        }
    }
}

/// Get the answer to `request` without its content.
pub const fn answer(request: &Packet) -> Packet { Packet::new(request.kind() | ANSWER, request.tag()) }

/// Get the answer to a request for the control board with this `tag`.
pub fn display(tag: u8, outcome: Outcome) -> Packet {
    let mut packet = Packet::new(DISPLAY | ANSWER, tag);
    packet.extend(&[outcome.code()]);
    packet
}

/// Write the answer to a module that says hello.
pub fn hello(packet: &mut Packet, machine: &Machine<'_>) {
    let [cause, ..] = machine.board.reset.to_be_bytes();
    let [major, minor, patch] = VERSION;
    // The highest cause is the lowest bit. The last bit of the byte is none.
    packet.extend(&[PROTOCOL, major, minor, patch, cause.reverse_bits() & 0x7F]);
}

/// Get the message with a frame that the control board sent by itself.
pub fn notice(opcode: u8, subcode: u8, data: &[u8]) -> Packet {
    let mut packet = Packet::new(NOTICE, 0);
    packet.extend(&[opcode, subcode]);
    packet.extend(data);
    packet
}

/// Get a number that differs after nearly every change that a message with the
/// state tells at once.
pub fn told(state: &Packet) -> u32 {
    state.content().iter().take(TOLD).fold(0, |sum: u32, &byte| sum.rotate_left(5) ^ u32::from(byte))
}

/// Get the number in `text`.
const fn number(text: &str) -> u8 {
    match u8::from_str_radix(text, 10) {
        Ok(value) => value,
        Err(_) => 0,
    }
}

/// Get the message with the state. The first bytes tell each change at once.
pub fn state(context: Context, machine: &Machine<'_>, parameters: &Parameters) -> Packet {
    let Machine { board, demand, observation, report, view } = *machine;
    let seen = &observation.inputs;
    let [first, second, third, fourth] = view.alarms.bytes();
    let fault = machine.fault().unwrap_or_else(|| parameters.get(Id::FAULT).saturating_cast());
    let [actuators, supply] = machine.loads();
    let mut packet = Packet::new(STATE, 0);
    packet.extend(&[
        code(seen.accessory),
        switches(seen),
        view.state,
        view.sub_state,
        view.progress.min(100),
        first,
        second,
        third,
        fourth | context.alarms,
        fault,
        actuators,
        supply,
    ]);
    packet.extend(&parameters.digest().to_le_bytes());
    let boiler = report.heater;
    let shown = observation.boiler.unwrap_or_else(|| Reading::new(board.boiler));
    let is_over = matches!(demand.heat, Heat::HeatUp(_) | Heat::SteamUp(_)) && boiler.heating == 0;
    let raised = boiler.raised.filter(|_| matches!(demand.heat, Heat::SteamUp(_)));
    let target = raised.or_else(|| demand.heat.target()).filter(|_| !is_over);
    let frequency = observation.mains.half_wave.map_or(0, |length| if length < 9_090 { 60 } else { 50 });
    let [thickness, _] = Id::GRINDING_THICKNESSES;
    let puck = parameters.get(thickness).saturating_cast();
    packet.extend(&[boiler.level.get(), frequency, boiler.flow, puck, report.expected]);
    for word in [
        tenths(shown),
        target.map_or(0, tenths),
        observation.mains.voltage.unwrap_or_default().get(),
        report.position.unwrap_or_default(),
        context.volume.get(),
        report.tank.left.get(),
        view.until_off,
    ] {
        packet.extend(&word.to_le_bytes());
    }
    packet.extend(&[question(view.question)]);
    packet
}

/// Get the number of `question`, 0 without one.
const fn question(question: Option<Question>) -> u8 {
    match question {
        None => 0,
        Some(Question::Confirm) => 1,
        Some(Question::FillTank) => 2,
        Some(Question::EmptyTank) => 3,
        Some(Question::PlaceCup) => 4,
        Some(Question::TakeCup) => 5,
        Some(Question::Refresh) => 6,
        Some(Question::Coffee) => 7,
        Some(Question::BrewUnit) => 8,
        Some(Question::Refit) => 9,
    }
}

/// Get the temperature of `reading` in tenths of a degree, 0 below 0 °C.
fn tenths(reading: Reading) -> u16 { reading.temperature().hundredths().wrapping_div(10).saturating_cast() }

/// Write the values of `count` parameters from `first` on.
pub fn values(packet: &mut Packet, count: u8, first: u16, parameters: &Parameters) {
    packet.extend(&first.to_le_bytes());
    for offset in 0..u16::from(count) {
        let value = first.checked_add(offset).map_or(0, |external| parameters.read(external));
        packet.extend(&value.to_le_bytes());
    }
}
