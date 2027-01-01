//! Machine around the board: mains, boiler, water, grinder and brew unit.
//!
//! It is a model for tests, whose speeds and delays are assumed.

use crate::{
    boiler::{Boiler, Build},
    defect::{Defect, Sensor},
    loads::Loads,
    unit::{Unit, Way},
    water::Water,
};
use ecam_control::inputs::Levels;
use ecam_model::{
    demand::Pattern,
    observation::Accessory,
    units::{Temperature, Volts},
};

/// Properties of a machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Model {
    /// Boiler.
    pub boiler:    Build,
    /// Temperature of the boiler at the start.
    pub degrees:   u8,
    /// Position of the brew unit without coffee in encoder edges.
    pub empty:     u16,
    /// Speed of the grinder in thousandths of an encoder edge per ms.
    pub grinding:  i64,
    /// Length of a half wave in µs.
    pub half_wave: u32,
    /// Volume of a pulse of the flow meter in percent.
    pub meter:     i64,
    /// Time from the zero crossing to its edge in µs.
    pub offset:    u32,
    /// Resistance of the boiler in milliohms.
    pub ohms:      i64,
    /// Position of the brew unit at the start in encoder edges.
    pub position:  u16,
    /// Flow through 44 encoder edges of pressed coffee in percent of the free
    /// flow, an assumption. More coffee resists in proportion.
    pub resisted:  i64,
    /// Speed of the brew unit in encoder edges per second.
    pub speed:     u16,
    /// Flow of the pump in ml per 100 s. With 450 the steam takes the 60 % of
    /// the power that the original gives it.
    pub strength:  i64,
    /// Mains voltage.
    pub volts:     u16,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            boiler:    Build::default(),
            degrees:   23,
            empty:     480,
            grinding:  7,
            half_wave: 10_000,
            meter:     100,
            offset:    200,
            ohms:      37_786,
            position:  143,
            resisted:  60,
            speed:     120,
            strength:  450,
            volts:     230,
        }
    }
}

/// Loads with current.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "each triac conducts for itself")]
pub struct Currents {
    /// Motor of the brew unit.
    pub brew:    bool,
    /// Grinder.
    pub grinder: bool,
    /// Heater.
    pub heater:  bool,
    /// Pump.
    pub pump:    bool,
}

/// Machine without its board.
#[derive(Clone, Debug)]
pub struct Machine {
    /// Accessory at the outlet.
    accessory: Accessory,
    /// Boiler.
    boiler:    Boiler,
    /// Loads with current.
    currents:  Currents,
    /// Whether the power key is pressed.
    is_key:    bool,
    /// Properties.
    model:     Model,
    /// Brew unit.
    unit:      Unit,
    /// Pump and flow meter.
    water:     Water,
}

impl Machine {
    /// Get the temperature of the boiler.
    pub const fn boiler(&self) -> Temperature { self.boiler.body() }

    /// Start a half wave of the mains with the `loads` that are on.
    pub fn cross(&mut self, now: u64, loads: &Loads, defects: &[Defect]) {
        self.currents = Currents::default();
        self.feed(now, loads, defects);
    }

    /// Get the loads with current.
    pub const fn currents(&self) -> Currents { self.currents }

    /// Empty the tank.
    pub const fn drain(&mut self) { self.water.drain(); }

    /// Let the triacs conduct whose gates are on. They conduct until the next
    /// zero crossing.
    pub fn feed(&mut self, now: u64, loads: &Loads, defects: &[Defect]) {
        if defects.contains(&Defect::MainsLost) {
            self.currents = Currents::default();
            return;
        }
        let currents = &mut self.currents;
        currents.brew |= loads.brew;
        currents.grinder |= loads.grinder;
        currents.heater |= loads.is_heating(now) || defects.contains(&Defect::TriacShorted);
        currents.pump |= loads.pump;
    }

    /// Fill the tank.
    pub const fn fill(&mut self) { self.water.fill(); }

    /// Fit an accessory.
    pub const fn fit(&mut self, accessory: Accessory) { self.accessory = accessory; }

    /// Whether there is little water in the tank.
    pub const fn is_low(&self) -> bool { self.water.is_low() }

    /// Get the content of the tank in ml.
    pub const fn left(&self) -> i64 { self.water.left() }

    /// Get the levels of the slow inputs. A missing tank gives 50 Hz.
    pub fn levels(&self, now: u32, defects: &[Defect]) -> Levels {
        let has = |defect| defects.contains(&defect);
        let is_high = now.wrapping_rem(20) < 10;
        let fixed = |high, low, level| if has(high) { true } else { !has(low) && level };
        Levels {
            codes: Some(match self.accessory {
                Accessory::None | Accessory::Unknown => [true; 4],
                Accessory::Spout => [false, false, true, true],
                Accessory::HotMilk => [false, true, false, false],
                Accessory::ColdMilk => [false, true, false, true],
                Accessory::HotMilkCleaning => [false; 4],
                Accessory::ColdMilkCleaning => [false, false, false, true],
            }),
            pb1:   fixed(Defect::Pressed(true), Defect::Pressed(false), self.unit.is_pressed()),
            pb12:  !self.water.is_full(),
            pb13:  self.water.is_low(),
            pb2:   fixed(Defect::Home(true), Defect::Home(false), !self.unit.is_home()),
            pc6:   has(Defect::TankMissing) && is_high,
            pc7:   has(Defect::ContainerMissing),
            pf1:   !self.is_key,
        }
    }

    /// Get the levels of encoder and flow meter.
    pub fn meters(&self, now: u32, defects: &[Defect]) -> (bool, bool) {
        let noise = defects.iter().find_map(|&defect| if let Defect::Chatter(gap) = defect { Some(gap) } else { None });
        let is_dead = defects.contains(&Defect::MeterDead);
        // nonzero: a gap of 0 has no noise.
        let flow = noise.map_or_else(
            || !is_dead && self.water.level(),
            |gap| now.checked_div(gap).is_some_and(|count| count & 1 != 0),
        );
        (self.unit.encoder(), flow)
    }

    /// Get the properties.
    pub const fn model(&self) -> &Model { &self.model }

    /// Create a machine.
    pub fn new(model: Model) -> Self {
        Self {
            accessory: Accessory::None,
            boiler: Boiler::new(model.boiler, model.degrees),
            currents: Currents::default(),
            is_key: false,
            model,
            unit: Unit::new(model.position, model.empty, model.speed),
            water: Water::new(model.strength, model.meter),
        }
    }

    /// Press the power key or release it.
    pub const fn press(&mut self, is_pressed: bool) { self.is_key = is_pressed; }

    /// Get the pumped volume in ml.
    pub const fn pumped(&self) -> i64 { self.water.total() }

    /// Get the readings of the boiler sensor and of the mains voltage.
    pub fn readings(&self, defects: &[Defect]) -> (u16, u16) {
        let shown =
            defects.iter().find_map(|&defect| if let Defect::Shown(volts) = defect { Some(volts) } else { None });
        let volts = u32::from(shown.unwrap_or_else(|| self.volts(defects).get()));
        // (raw · 285 + 2500) / 1024 V.
        let mains = volts.saturating_mul(1_024).saturating_sub(2_500).saturating_add(284).wrapping_div(285);
        (self.boiler.reading(sensor(defects)), mains.saturating_cast())
    }

    /// Advance by 1 ms and get the flow in nanolitres.
    pub fn step(&mut self, loads: &Loads, pattern: Option<Pattern>, defects: &[Defect]) -> i64 {
        let has = |defect| defects.contains(&defect);
        let Currents { brew, grinder, heater, pump } = self.currents;
        let way = match (loads.up, loads.home) {
            _ if !brew || has(Defect::MotorDead) => None,
            (true, false) => Some(Way::Up),
            (false, true) => Some(Way::Down),
            (false, false) | (true, true) => None,
        };
        self.unit.step(way, has(Defect::Blocked));
        if grinder && !has(Defect::BeansEmpty) {
            self.unit.add(self.model.grinding);
        }
        let resistance =
            if self.unit.is_pressed() && !loads.outlet { self.unit.share(self.model.resisted) } else { 100 };
        let flow = self.water.step(pump && !has(Defect::PumpDead), pattern, resistance);
        let inflow = if loads.boiler { flow } else { 0 };
        let is_open = loads.outlet || loads.boiler && !self.unit.is_pressed();
        let volts = i64::from(self.volts(defects).get());
        let square = if heater { volts.saturating_mul(volts).saturating_mul(1_000) } else { 0 };
        // nonzero: a boiler has a resistance.
        let watts = square.checked_div(self.model.ohms).unwrap_or(0);
        self.boiler.step(watts, inflow, is_open, sensor(defects));
        flow
    }

    /// Get the voltage of the mains.
    fn volts(&self, defects: &[Defect]) -> Volts {
        if defects.contains(&Defect::MainsLost) {
            return Volts::new(0);
        }
        let other =
            defects.iter().find_map(|&defect| if let Defect::Voltage(volts) = defect { Some(volts) } else { None });
        Volts::new(other.unwrap_or(self.model.volts))
    }
}

/// Get the state of the boiler sensor.
fn sensor(defects: &[Defect]) -> Sensor {
    let found =
        defects.iter().find_map(|&defect| if let Defect::Sensor(sensor) = defect { Some(sensor) } else { None });
    found.unwrap_or_default()
}
