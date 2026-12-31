//! Outputs of all loads, the only code that writes their pins.

use crate::{
    board::{gate::Gate, motors::Motors},
    wires::Auxiliary,
};
use ecam_control::{brew::Drive, waves::Gates};
use ecam_model::demand::{Direction, Valves};
use embassy_stm32::{
    Peri,
    gpio::{Level, Output, Speed},
    pac::{
        self,
        gpio::{Gpio, vals::Moder},
    },
    peripherals::{PA11, PA12, PA15, PB3, PB4, PB5, PB15, PC14, PC15, PD0, PD1, PD2, PD3, TIM1, TIM3},
};

/// Whether this build may heat.
pub const HAS_HEATER: bool = cfg!(feature = "heater");

/// Whether this build may use brew unit, grinder, pump and valves.
pub const HAS_MECHANICS: bool = cfg!(feature = "mechanics");

/// Loads and unused outputs by port, all on at a high level.
const PINS: [(Gpio, &[usize]); 4] =
    [(pac::GPIOA, &[11, 12, 15]), (pac::GPIOB, &[3, 4, 5, 15]), (pac::GPIOC, &[14, 15]), (pac::GPIOD, &[0, 1, 2, 3])];

/// Pins of the loads.
pub struct Pins {
    /// Supply of the other boards and of the sensors.
    pub auxiliary: Peri<'static, PB15>,
    /// Valve 1.
    pub boiler:    Peri<'static, PA15>,
    /// Triac of the motor of the brew unit.
    pub brew:      Peri<'static, PB3>,
    /// Triac of the grinder.
    pub grinder:   Peri<'static, PD3>,
    /// Triac of the boiler.
    pub heater:    Peri<'static, PB4>,
    /// Relay of the brew unit towards home.
    pub home:      Peri<'static, PA12>,
    /// Timer of the triacs of pump, grinder and brew unit.
    pub limiter:   Peri<'static, TIM1>,
    /// Valve 2.
    pub outlet:    Peri<'static, PD0>,
    /// Triac of the pump.
    pub pump:      Peri<'static, PD2>,
    /// Valve 3.
    pub spare:     Peri<'static, PD1>,
    /// Timer of the triac of the boiler.
    pub timer:     Peri<'static, TIM3>,
    /// Outputs without a use.
    pub unused:    (Peri<'static, PB5>, Peri<'static, PC14>, Peri<'static, PC15>),
    /// Relay of the brew unit upwards.
    pub up:        Peri<'static, PA11>,
}

/// All loads.
pub struct Loads {
    /// Outputs without a use, always low.
    _unused:   [Output<'static>; 3],
    /// Supply of the other boards and of the sensors.
    auxiliary: Output<'static>,
    /// Valve 1.
    boiler:    Output<'static>,
    /// Triac of the boiler.
    heater:    Gate,
    /// Relay of the brew unit towards home.
    home:      Output<'static>,
    /// Triacs of pump, grinder and brew unit.
    motors:    Motors,
    /// Valve 2.
    outlet:    Output<'static>,
    /// Valve 3.
    spare:     Output<'static>,
    /// Relay of the brew unit upwards.
    up:        Output<'static>,
}

impl Loads {
    /// Switch the triacs for one half wave, and get those that are on.
    pub fn half_wave(&mut self, gates: Gates) -> Gates {
        let on = self.motors.half_wave(Gates {
            brew:    HAS_MECHANICS && gates.brew,
            grinder: HAS_MECHANICS && gates.grinder,
            heater:  HAS_HEATER && gates.heater,
            pump:    HAS_MECHANICS && gates.pump,
        });
        if on.heater {
            self.heater.fire();
        }
        on
    }

    /// Set the loads up, all off.
    pub fn new(pins: Pins) -> Self {
        let (first, second, third) = pins.unused;
        Self {
            _unused:   [
                Output::new(first, Level::Low, Speed::Low),
                Output::new(second, Level::Low, Speed::Low),
                Output::new(third, Level::Low, Speed::Low),
            ],
            auxiliary: Output::new(pins.auxiliary, Level::High, Speed::Low),
            boiler:    Output::new(pins.boiler, Level::Low, Speed::Low),
            heater:    Gate::new(pins.timer, pins.heater),
            home:      Output::new(pins.home, Level::Low, Speed::Low),
            motors:    Motors::new(pins.limiter, pins.brew, pins.grinder, pins.pump),
            outlet:    Output::new(pins.outlet, Level::Low, Speed::Low),
            spare:     Output::new(pins.spare, Level::Low, Speed::Low),
            up:        Output::new(pins.up, Level::Low, Speed::Low),
        }
    }

    /// Set the relays and the valves, and get the valves that are open. The
    /// other relay opens first.
    pub fn set_relays(&mut self, drive: Drive, valves: Valves) -> Valves {
        let direction = match drive {
            Drive::Motor(direction) | Drive::Relay(direction) if HAS_MECHANICS => Some(direction),
            Drive::Motor(_) | Drive::Relay(_) | Drive::Rest => None,
        };
        if direction != Some(Direction::Up) {
            self.up.set_low();
        }
        if direction != Some(Direction::Down) {
            self.home.set_low();
        }
        match direction {
            Some(Direction::Down) => self.home.set_high(),
            Some(Direction::Up) => self.up.set_high(),
            None => {},
        }
        let open = Valves {
            boiler: HAS_MECHANICS && valves.boiler,
            outlet: HAS_MECHANICS && valves.outlet,
            spare:  HAS_MECHANICS && valves.spare,
        };
        self.boiler.set_level(open.boiler.into());
        self.outlet.set_level(open.outlet.into());
        self.spare.set_level(open.spare.into());
        open
    }

    /// Switch the supply of the other boards.
    pub fn supply(&mut self, auxiliary: Auxiliary) {
        self.auxiliary.set_level(match auxiliary {
            Auxiliary::Off => Level::Low,
            Auxiliary::On => Level::High,
        });
    }

    /// Turn the triacs off that `gates` does not allow, without waiting for the
    /// half wave.
    pub fn withdraw(&mut self, gates: Gates) {
        self.motors.withdraw(gates);
        if !gates.heater {
            self.heater.stop();
        }
    }
}

/// Turn all loads off, also for a fault handler and before the setup.
pub fn off() {
    pac::RCC.gpioenr().modify(|clocks| {
        clocks.set_gpioaen(true);
        clocks.set_gpioben(true);
        clocks.set_gpiocen(true);
        clocks.set_gpioden(true);
    });
    for (port, pins) in PINS {
        // The level comes first, so that no pin gets high for a moment.
        port.bsrr().write(|levels| pins.iter().for_each(|&pin| levels.set_br(pin, true)));
        port.moder().modify(|modes| pins.iter().for_each(|&pin| modes.set_moder(pin, Moder::Output)));
    }
}
