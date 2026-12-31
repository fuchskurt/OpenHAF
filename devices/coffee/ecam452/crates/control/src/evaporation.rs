//! Water of the boiler that evaporates, the rule 0x0800D176 of the original
//! firmware.

use ecam_model::{
    report::Evaporation,
    units::{Millilitres, Temperature},
};

/// Whole degrees from which the water of an open boiler evaporates.
const BOILING: Temperature = Temperature::from_degrees(106);
/// Whole degrees from which the boiler is empty after steam.
const STEAMING: Temperature = Temperature::from_degrees(121);
/// Volume above which the boiler is full again.
const FILLED: Millilitres = Millilitres::new(5);
/// Distance below the empty stroke from which the brew unit lets steam out, in
/// encoder edges.
const OPEN: u16 = 90;

/// Empty stroke of a brew unit that has none yet, the least one that a brew
/// unit can learn.
const SHORTEST: u16 = 345;

/// What the rule sees.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seen {
    /// Volume of the present pump job, `None` while nothing is pumped.
    pub dispensed:    Option<Millilitres>,
    /// Empty stroke of the brew unit.
    pub empty_stroke: Option<u16>,
    /// Whether the machine makes milk or steam.
    pub is_steaming:  bool,
    /// Position of the brew unit.
    pub position:     Option<u16>,
    /// Calculated temperature, or that of the sensor.
    pub temperature:  Option<Temperature>,
}

/// Get the evaporated water after `before`.
pub fn follow(before: Evaporation, seen: Seen) -> Evaporation {
    let Seen { dispensed, empty_stroke, is_steaming, position, temperature } = seen;
    if let Some(volume) = dispensed {
        return if volume > FILLED && !is_steaming { Evaporation::None } else { before };
    }
    let is_open = position.unwrap_or(0) < empty_stroke.unwrap_or(SHORTEST).saturating_sub(OPEN);
    let is_above = |least| is_open && temperature.is_some_and(|present| present >= least);
    match before {
        _ if is_steaming && is_above(STEAMING) => Evaporation::Steam,
        Evaporation::None if is_above(BOILING) => Evaporation::Water,
        Evaporation::None | Evaporation::Steam | Evaporation::Water => before,
    }
}

#[cfg(test)]
mod tests {
    use super::{Seen, follow};
    use ecam_model::{
        report::Evaporation,
        units::{Millilitres, Temperature},
    };

    #[test]
    fn an_open_boiler_loses_its_water() {
        let open = Seen {
            dispensed:    None,
            empty_stroke: Some(470),
            is_steaming:  false,
            position:     Some(379),
            temperature:  Some(Temperature::new(10_600)),
        };
        for (seen, expected) in [
            (open, Evaporation::Water),
            (Seen { position: Some(380), ..open }, Evaporation::None),
            (Seen { empty_stroke: None, ..open }, Evaporation::None),
            (Seen { empty_stroke: None, position: Some(0), ..open }, Evaporation::Water),
            (Seen { temperature: Some(Temperature::new(10_599)), ..open }, Evaporation::None),
            (Seen { temperature: Some(Temperature::from_degrees(130)), ..open }, Evaporation::Water),
            (Seen { is_steaming: true, ..open }, Evaporation::Water),
            (Seen { is_steaming: true, temperature: Some(Temperature::new(12_100)), ..open }, Evaporation::Steam),
            (Seen { dispensed: Some(Millilitres::ZERO), ..open }, Evaporation::None),
        ] {
            assert_eq!(follow(Evaporation::None, seen), expected, "{seen:?}");
        }
        let water = |volume| Seen { dispensed: Some(Millilitres::new(volume)), ..open };
        assert_eq!(follow(Evaporation::Steam, water(5)), Evaporation::Steam, "5 ml do not fill it");
        assert_eq!(follow(Evaporation::Steam, water(6)), Evaporation::None, "6 ml do");
        let steam = Seen { is_steaming: true, ..water(60) };
        assert_eq!(follow(Evaporation::Steam, steam), Evaporation::Steam, "the water of the steam does not");
        assert_eq!(follow(Evaporation::Steam, open), Evaporation::Steam, "it stays lost");
    }
}
