//! State of the machine, which the power board sends to both other boards.

use crate::drink::Drink;
use ecam_model::{
    observation::Accessory,
    view::{Alarms, Question},
};

/// Length of the content.
pub const LENGTH: usize = 43;
/// Number of its first bytes that tell a change at once. The measurements
/// follow them.
pub const TOLD: usize = 14;

/// Accessories, whose discriminants are their codes.
const ACCESSORIES: [Accessory; 7] = [
    Accessory::None,
    Accessory::Spout,
    Accessory::HotMilk,
    Accessory::HotMilkCleaning,
    Accessory::Unknown,
    Accessory::ColdMilk,
    Accessory::ColdMilkCleaning,
];

/// Questions in the order of their codes from 1 on.
const QUESTIONS: [Question; 10] = [
    Question::Confirm,
    Question::FillTank,
    Question::EmptyTank,
    Question::PlaceCup,
    Question::TakeCup,
    Question::Refresh,
    Question::Coffee,
    Question::BrewUnit,
    Question::Refit,
    Question::Done,
];

/// What the machine does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Function {
    /// Waits for the mains after the plug was put in.
    #[default]
    Start     = 0x00,
    /// Makes a drink.
    Drink     = 0x01,
    /// Waits for a drink or a program.
    Ready     = 0x67,
    /// Standby.
    Standby   = 0x69,
    /// Switches on.
    SwitchOn  = 0x6A,
    /// Switches off.
    SwitchOff = 0x6B,
    /// First filling of a new or emptied machine.
    Filling   = 0x6C,
    /// Rinse.
    Rinse     = 0x6D,
    /// Cleaning of the milk container.
    Cleaning  = 0x6E,
    /// Descaling.
    Descaling = 0x6F,
    /// Way out of a blocked brew unit.
    Blocked   = 0x70,
    /// Activation of a new water filter.
    Filter    = 0x71,
    /// Settings of the factory.
    Restore   = 0x72,
    /// Way out of a missing brew unit.
    Missing   = 0x73,
    /// Emptying of the water circuit.
    Emptying  = 0x74,
    /// Way out of a water circuit without water.
    NoWater   = 0x75,
    /// Removal of the brew unit for cleaning.
    Removal   = 0x79,
}

impl Function {
    /// All functions.
    const ALL: [Self; 17] = [
        Self::Start,
        Self::Drink,
        Self::Ready,
        Self::Standby,
        Self::SwitchOn,
        Self::SwitchOff,
        Self::Filling,
        Self::Rinse,
        Self::Cleaning,
        Self::Descaling,
        Self::Blocked,
        Self::Filter,
        Self::Restore,
        Self::Missing,
        Self::Emptying,
        Self::NoWater,
        Self::Removal,
    ];

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    #[inline]
    #[must_use = "the code is only read"]
    pub const fn code(self) -> u8 { self as u8 }

    /// Get the function with a `code`, `None` if there is no such one.
    #[inline]
    #[must_use = "the function is only read"]
    pub fn from_code(code: u8) -> Option<Self> { Self::ALL.into_iter().find(|own| own.code() == code) }

    /// Whether a request can start it. The machine begins the others itself.
    #[inline]
    #[must_use = "the function is only read"]
    pub const fn is_program(self) -> bool {
        match self {
            Self::Cleaning
            | Self::Descaling
            | Self::Emptying
            | Self::Filter
            | Self::Removal
            | Self::Restore
            | Self::Rinse
            | Self::SwitchOff
            | Self::SwitchOn => true,
            Self::Blocked
            | Self::Drink
            | Self::Filling
            | Self::Missing
            | Self::NoWater
            | Self::Ready
            | Self::Standby
            | Self::Start => false,
        }
    }
}

/// What the running program does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Step {
    /// No program runs.
    #[default]
    None    = 0,
    /// The boiler heats up.
    Heat    = 1,
    /// The grinder works.
    Grind   = 2,
    /// The brew unit moves.
    Move    = 3,
    /// The first water soaks the coffee.
    Infuse  = 4,
    /// Coffee flows.
    Brew    = 5,
    /// Milk flows.
    Milk    = 6,
    /// Water for the cup flows.
    Water   = 7,
    /// Water rinses or fills the machine.
    Rinse   = 8,
    /// The solution works against the limescale.
    Descale = 9,
    /// The pump blows the water out, or the boiler dries.
    Empty   = 10,
    /// The pressure falls, and the brew unit goes home.
    Finish  = 11,
    /// The program waits for the user, and its question tells for what.
    Wait    = 12,
    /// The last amount has flowed, and the user may have more of it.
    More    = 13,
    /// The EEPROM takes the changes.
    Store   = 14,
}

impl Step {
    /// All steps in the order of their codes.
    const ALL: [Self; 15] = [
        Self::None,
        Self::Heat,
        Self::Grind,
        Self::Move,
        Self::Infuse,
        Self::Brew,
        Self::Milk,
        Self::Water,
        Self::Rinse,
        Self::Descale,
        Self::Empty,
        Self::Finish,
        Self::Wait,
        Self::More,
        Self::Store,
    ];

    /// Get the code.
    #[expect(clippy::as_conversions, reason = "the discriminant is the code")]
    const fn code(self) -> u8 { self as u8 }
}

/// What the power board knows of the display board.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Display {
    /// It does not answer.
    #[default]
    Absent   = 0,
    /// Its loader answers.
    Loader   = 1,
    /// Its firmware answers.
    Firmware = 2,
}

/// Switches of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is a switch of its own")]
pub struct Switches {
    /// Whether the grounds container is in place.
    pub has_container: bool,
    /// Whether the tank is in place.
    pub has_tank:      bool,
    /// Whether the brew unit is home.
    pub is_home:       bool,
    /// Whether the brew unit has pressure.
    pub is_pressed:    bool,
    /// Whether the tank is full.
    pub is_tank_full:  bool,
    /// Whether the water in the tank is low.
    pub is_water_low:  bool,
}

/// Loads that are on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is a load of its own")]
pub struct Loads {
    /// Auxiliary supply.
    pub auxiliary:    bool,
    /// Boiler.
    pub boiler:       bool,
    /// Valve behind the boiler.
    pub boiler_valve: bool,
    /// Motor of the brew unit on its way home.
    pub brew_home:    bool,
    /// Motor of the brew unit on its way up.
    pub brew_up:      bool,
    /// Grinder.
    pub grinder:      bool,
    /// Valve of the outlet.
    pub outlet_valve: bool,
    /// Pump.
    pub pump:         bool,
}

/// Measurements. They are sent once a second and with each change of the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Measures {
    /// Temperature of the boiler in 0.1 °C.
    pub boiler:    u16,
    /// Coffee of the drink in ml.
    pub coffee:    u16,
    /// Expected thickness of the coffee in encoder edges.
    pub expected:  u8,
    /// Flow in 0.1 ml/s while the boiler heats the water.
    pub flow:      u8,
    /// Frequency of the mains in Hz.
    pub frequency: u8,
    /// Power of the boiler in percent.
    pub heater:    u8,
    /// Water above the low level in ml.
    pub left:      u16,
    /// Damaged blocks of the display board and damaged packets of the radio
    /// module since the start, both wrapping.
    pub losses:    [u16; 2],
    /// Milk of the drink in 0.1 s.
    pub milk:      u16,
    /// Position of the brew unit in encoder edges above home.
    pub position:  u16,
    /// Water of the current or last pump job in ml.
    pub pumped:    u16,
    /// Target of the boiler in 0.1 °C, 0 for none.
    pub target:    u16,
    /// Thickness of the last coffee in encoder edges.
    pub thickness: u8,
    /// Seconds until the machine turns itself off, 0 without such a time.
    pub until_off: u16,
    /// Mains voltage in V.
    pub voltage:   u16,
    /// Water of the drink in ml.
    pub water:     u16,
}

/// State of the machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct State {
    /// Accessory at the outlet.
    pub accessory: Accessory,
    /// Alarms.
    pub alarms:    Alarms,
    /// Display board.
    pub display:   Display,
    /// Drink that runs.
    pub drink:     Option<Drink>,
    /// Code of the fault, else of the last one, 0 for none.
    pub fault:     u8,
    /// What the machine does.
    pub function:  Function,
    /// Loads that are on.
    pub loads:     Loads,
    /// Measurements.
    pub measures:  Measures,
    /// Progress in percent.
    pub progress:  u8,
    /// What the program waits for.
    pub question:  Option<Question>,
    /// Step of the program.
    pub step:      Step,
    /// Switches.
    pub switches:  Switches,
}

impl State {
    /// Get the content of the message.
    #[inline]
    #[must_use = "the bytes are only made"]
    #[expect(clippy::as_conversions, reason = "the discriminants are the codes")]
    pub fn bytes(&self) -> [u8; LENGTH] {
        let Self {
            accessory,
            alarms,
            display,
            drink,
            fault,
            function,
            loads,
            measures,
            progress,
            question: asked,
            step,
            switches: fittings,
        } = *self;
        let question = asked.and_then(|own| QUESTIONS.iter().position(|&known| known == own));
        let number = question.map_or(0, |place| place.saturating_add(1).saturating_cast());
        let [first, second, third, fourth] = alarms.bytes();
        let head = [
            function.code(),
            drink.map_or(0, Drink::number),
            step.code(),
            progress,
            number,
            accessory as u8,
            byte(switches(fittings)),
            fault,
            first,
            second,
            third,
            fourth,
            byte(load_bits(loads)),
            display as u8,
            measures.heater,
            measures.frequency,
            measures.flow,
            measures.thickness,
            measures.expected,
        ];
        let words = [
            measures.boiler,
            measures.target,
            measures.voltage,
            measures.position,
            measures.pumped,
            measures.left,
            measures.until_off,
            measures.coffee,
            measures.milk,
            measures.water,
        ];
        let tail = words.into_iter().chain(measures.losses).flat_map(u16::to_le_bytes);
        let mut bytes = [0; LENGTH];
        bytes.iter_mut().zip(head.into_iter().chain(tail)).for_each(|(into, from)| *into = from);
        bytes
    }

    /// Read the content of a message, `None` if it is too short or has an
    /// unknown code. Bytes behind it are those of a later version.
    #[inline]
    #[must_use = "the state is only read"]
    pub fn from_bytes(content: &[u8]) -> Option<Self> {
        let (told, rest) = content.split_first_chunk::<TOLD>()?;
        let &[function, drink, step, progress, question, accessory, fittings, fault, a0, a1, a2, a3, loads, display] =
            told;
        let (&[heater, frequency, flow, thickness, expected], tail) = rest.split_first_chunk()?;
        let (words, _) = tail.as_chunks::<2>().0.split_first_chunk::<12>()?;
        let [boiler, target, voltage, position, pumped, left, until_off, coffee, milk, water, damaged, lost] =
            words.map(u16::from_le_bytes);
        Some(Self {
            accessory: accessory_of(accessory)?,
            alarms: Alarms::from_bytes([a0, a1, a2, a3]),
            display: match display {
                0 => Display::Absent,
                1 => Display::Loader,
                2 => Display::Firmware,
                _ => return None,
            },
            drink: Drink::new(drink),
            fault,
            function: Function::from_code(function)?,
            loads: loads_of(loads),
            measures: Measures {
                boiler,
                coffee,
                expected,
                flow,
                frequency,
                heater,
                left,
                losses: [damaged, lost],
                milk,
                position,
                pumped,
                target,
                thickness,
                until_off,
                voltage,
                water,
            },
            progress,
            question: match question.checked_sub(1) {
                None => None,
                Some(place) => Some(*QUESTIONS.get(usize::from(place))?),
            },
            step: *Step::ALL.get(usize::from(step))?,
            switches: switches_of(fittings),
        })
    }
}

/// Get the accessory with a `code`.
#[expect(clippy::as_conversions, reason = "the discriminant is the code")]
fn accessory_of(code: u8) -> Option<Accessory> { ACCESSORIES.into_iter().find(|&own| own as u8 == code) }

/// Get the bits of `byte`, the lowest first.
fn bits(byte: u8) -> [bool; 8] { [1_u8, 2, 4, 8, 0x10, 0x20, 0x40, 0x80].map(|mask| byte & mask != 0) }

/// Get the byte with `bits`, the lowest first.
fn byte(bits: [bool; 8]) -> u8 { bits.into_iter().rfold(0, |sum: u8, is_set| sum.wrapping_shl(1) | u8::from(is_set)) }

/// Get the bits of `loads`.
const fn load_bits(loads: Loads) -> [bool; 8] {
    let Loads { auxiliary, boiler, boiler_valve, brew_home, brew_up, grinder, outlet_valve, pump } = loads;
    [brew_up, brew_home, boiler, pump, grinder, auxiliary, boiler_valve, outlet_valve]
}

/// Get the loads of a `byte`.
fn loads_of(byte: u8) -> Loads {
    let [brew_up, brew_home, boiler, pump, grinder, auxiliary, boiler_valve, outlet_valve] = bits(byte);
    Loads { auxiliary, boiler, boiler_valve, brew_home, brew_up, grinder, outlet_valve, pump }
}

/// Get the bits of `switches`.
const fn switches(switches: Switches) -> [bool; 8] {
    let Switches { has_container, has_tank, is_home, is_pressed, is_tank_full, is_water_low } = switches;
    [has_tank, has_container, is_water_low, is_tank_full, is_home, is_pressed, false, false]
}

/// Get the switches of a `byte`.
fn switches_of(byte: u8) -> Switches {
    let [has_tank, has_container, is_water_low, is_tank_full, is_home, is_pressed, ..] = bits(byte);
    Switches { has_container, has_tank, is_home, is_pressed, is_tank_full, is_water_low }
}

#[cfg(test)]
mod tests {
    use super::{ACCESSORIES, Display, Function, LENGTH, Loads, Measures, QUESTIONS, State, Step, Switches, TOLD};
    use crate::drink::Drink;
    use ecam_model::{
        observation::Accessory,
        view::{Alarm, Alarms, Question},
    };

    /// Get a state in which each byte has another value.
    fn busy() -> State {
        let mut alarms = Alarms::default();
        alarms.set(Alarm::Descale, true);
        alarms.set(Alarm::Storage, true);
        State {
            accessory: Accessory::ColdMilk,
            alarms,
            display: Display::Firmware,
            drink: Drink::new(22),
            fault: 0x17,
            function: Function::Drink,
            loads: Loads { auxiliary: true, boiler: true, outlet_valve: true, ..Loads::default() },
            measures: Measures {
                boiler:    1_450,
                coffee:    65,
                expected:  47,
                flow:      17,
                frequency: 50,
                heater:    63,
                left:      512,
                losses:    [3, 0x0102],
                milk:      94,
                position:  485,
                pumped:    70,
                target:    1_400,
                thickness: 44,
                until_off: 899,
                voltage:   231,
                water:     90,
            },
            progress: 40,
            question: Some(Question::Refit),
            step: Step::Milk,
            switches: Switches { has_tank: true, is_water_low: true, ..Switches::default() },
        }
    }

    #[test]
    fn the_bytes_have_their_places() {
        let bytes = busy().bytes();
        assert_eq!(bytes.get(..TOLD), Some(&[1, 22, 6, 40, 9, 6, 5, 0x17, 4, 0, 0, 0x20, 0xA4, 2][..]), "the changes");
        assert_eq!(bytes.get(14..21), Some(&[63, 50, 17, 44, 47, 0xAA, 5][..]), "bytes, then words");
        assert_eq!(bytes.get(39..), Some(&[3, 0, 2, 1][..]), "losses");
        assert_eq!(State::from_bytes(&bytes), Some(busy()), "both ways");
    }

    #[test]
    fn each_code_goes_both_ways() {
        let usual = State::default();
        for function in Function::ALL {
            let own = State { function, ..usual };
            assert_eq!(State::from_bytes(&own.bytes()), Some(own), "{function:?}");
        }
        for step in Step::ALL {
            let own = State { step, ..usual };
            assert_eq!(State::from_bytes(&own.bytes()), Some(own), "{step:?}");
        }
        for question in QUESTIONS {
            let own = State { question: Some(question), ..usual };
            assert_eq!(State::from_bytes(&own.bytes()), Some(own), "{question:?}");
        }
        for accessory in ACCESSORIES {
            let own = State { accessory, ..usual };
            assert_eq!(State::from_bytes(&own.bytes()), Some(own), "{accessory:?}");
        }
    }

    #[test]
    fn a_later_version_may_be_longer() {
        let mut longer = [0xFF; LENGTH.strict_add(3)];
        longer.iter_mut().zip(busy().bytes()).for_each(|(into, byte)| *into = byte);
        assert_eq!(State::from_bytes(&longer), Some(busy()), "more bytes");
        assert_eq!(longer.get(..LENGTH.strict_sub(1)).and_then(State::from_bytes), None, "too short");
        for (place, code) in [(0, 2), (2, 15), (4, 11), (5, 3), (13, 3)] {
            let mut bytes = busy().bytes();
            bytes.iter_mut().skip(place).take(1).for_each(|into| *into = code);
            assert_eq!(State::from_bytes(&bytes), None, "byte {place} is no {code}");
        }
    }
}
