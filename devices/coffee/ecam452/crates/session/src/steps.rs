//! Steps of the programs.

pub mod cleaning;
pub mod coffee;
pub mod descale;
pub mod empty;
pub mod end;
pub mod exercise;
pub mod fill;
pub mod filter;
pub mod flush;
pub mod milk;
pub mod repair;
pub mod water;

use crate::{
    beverage::{Beverage, is_cleaning},
    phase::{Next, Phase},
};
use cleaning::Cleaning;
use coffee::{Coffee, Strength};
use descale::Descale;
use ecam_model::{
    observation::Accessory,
    report::Evaporation,
    thermistor::Reading,
    units::Millilitres,
    view::{Question, Step as Shown, Warmth},
};
use empty::Empty;
use end::End;
use exercise::Exercise;
use fill::Fill;
use filter::Filter;
use flush::{Attempt, Flush, Position, Purpose};
use milk::Milk;
use repair::Repair;
use water::Pour;

/// Most water that may be missing in a cup when the tank is empty. Nothing
/// waits for so little.
const NEGLIGIBLE: Millilitres = Millilitres::new(10);
/// Water that replaces the evaporated one before water for a cup or a rinse.
const REFILL: Millilitres = Millilitres::new(6);
/// The same after steam.
const STEAM_REFILL: Millilitres = Millilitres::new(12);
/// Highest reading of a boiler that is not cooled before hot water, below
/// 106 °C.
const COOL: u16 = 655;

/// What a step is told.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Context {
    /// Accessory at the outlet.
    pub accessory:        Accessory,
    /// Reading of the boiler sensor at the start of the step.
    pub began:            Option<Reading>,
    /// Beverage, empty for the other programs.
    pub beverage:         Beverage,
    /// Reading of the boiler sensor, `None` without one.
    pub boiler:           Option<Reading>,
    /// Evaporated water at the start of the step.
    pub evaporation:      Evaporation,
    /// Whether switching on rinses with water.
    pub has_rinse:        bool,
    /// Whether the part before was milk.
    pub is_after_milk:    bool,
    /// Whether the next part is coffee.
    pub is_before_coffee: bool,
    /// Whether the next part is milk.
    pub is_before_milk:   bool,
    /// Whether coffee was brewed since the last rinse.
    pub is_brewed:        bool,
    /// Whether the coffee is only thrown away.
    pub is_disposing:     bool,
    /// Whether the next rinse is the first one after the filling.
    pub is_first_rinse:   bool,
    /// Whether the brew unit is at its home switch.
    pub is_home:          bool,
    /// Whether the machine turns off after the program.
    pub is_leaving:       bool,
    /// Whether the brew unit is at its upper switch.
    pub is_pressed:       bool,
    /// Whether the machine rinses after switching on.
    pub is_rinse_due:     bool,
    /// Whether the EEPROM takes changes.
    pub is_storable:      bool,
    /// Whether the EEPROM has all changes.
    pub is_stored:        bool,
    /// Whether this coffee was already thrown away for too few beans.
    pub is_thrown:        bool,
    /// Whether the water in the tank is low.
    pub is_water_low:     bool,
    /// Whether the machine measures the empty stroke after switching on.
    pub needs_stroke:     bool,
    /// Position of the brew unit in encoder edges above home.
    pub position:         Option<u16>,
    /// Volume of the current pump job, also before a pause.
    pub pumped:           Millilitres,
    /// Higher target of the last heat-up for steam.
    pub raised:           Option<Reading>,
    /// Milk in tenths of a second before a pause.
    pub served:           u16,
    /// Present target of the steam.
    pub steam:            Reading,
    /// Temperature setting of the coffee.
    pub strength:         Strength,
    /// Learned empty stroke of the brew unit.
    pub stroke:           Option<u16>,
    /// Thickness of the pressed coffee.
    pub thickness:        Option<u16>,
    /// Time in ms from the last mark to the start of the step.
    pub waited:           u32,
    /// Warmth of the machine.
    pub warmth:           Warmth,
}

/// What is missing for a coffee.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Supply {
    /// Beans.
    Beans,
    /// Ground coffee.
    Powder,
}

/// Step of a program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// Cleaning of the milk circuit.
    Cleaning(Cleaning),
    /// Brewing.
    Coffee(Coffee),
    /// Descaling.
    Descale(Descale),
    /// Emptying of the water circuit.
    Empty(Empty),
    /// Early end of a part.
    End(End),
    /// Removal of the brew unit.
    Exercise(Exercise),
    /// First filling.
    Fill(Fill),
    /// Activation of the water filter.
    Filter(Filter),
    /// Water through the brew unit.
    Flush(Flush),
    /// Milk or steam.
    Milk(Milk),
    /// Wait until the user has refilled coffee.
    Refill(Supply),
    /// Repair after a fault.
    Repair(Repair),
    /// Hot water from the spout.
    Water(Pour),
}

impl Step {
    /// Whether the step may go on with the accessory at the outlet.
    pub fn accepts(self, seen: &Context) -> bool {
        let accessory = seen.accessory;
        let has_spout = matches!(accessory, Accessory::Spout);
        match self {
            // Nothing comes from the outlet, or not any more.
            Self::Cleaning(Cleaning::Rest)
            | Self::Coffee(_)
            | Self::Exercise(_)
            | Self::Filter(Filter::Rest)
            | Self::Flush(_)
            | Self::Milk(Milk::Cool | Milk::Drain)
            | Self::Refill(_)
            | Self::Water(Pour::Rest) => true,
            Self::Cleaning(_) => is_cleaning(accessory),
            Self::Descale(step) => !step.needs_spout() || has_spout,
            Self::Empty(step) => !step.needs_spout() || has_spout,
            Self::End(end) => !end.opens_outlet() || !matches!(accessory, Accessory::None | Accessory::Unknown),
            Self::Fill(step) => !step.needs_spout() || has_spout,
            Self::Filter(_) | Self::Water(_) => has_spout,
            Self::Milk(_) => matches!(accessory, Accessory::ColdMilk | Accessory::HotMilk),
            Self::Repair(repair) => !repair.needs_spout() || has_spout,
        }
    }

    /// Whether the coffee in the brew unit falls into the grounds container
    /// from this step on.
    pub const fn ejects(self) -> bool {
        match self {
            Self::Coffee(step) => matches!(step, Coffee::Eject),
            Self::Empty(step) => matches!(step, Empty::Home(Attempt::Second)),
            Self::End(step) => matches!(step, End::Eject),
            Self::Exercise(step) => matches!(step, Exercise::Park),
            Self::Flush(Flush { purpose: Purpose::SwitchOff | Purpose::SwitchOn, step }) => {
                matches!(step, Position::Home(Attempt::Second) | Position::Return)
            },
            Self::Flush(Flush { purpose: _, step }) => matches!(step, Position::Home(Attempt::Second)),
            Self::Cleaning(_)
            | Self::Descale(_)
            | Self::Fill(_)
            | Self::Filter(_)
            | Self::Milk(_)
            | Self::Refill(_)
            | Self::Repair(_)
            | Self::Water(_) => false,
        }
    }

    /// Get what follows if the reserve of the tank is used up, `None` if the
    /// step then ends as with all of its water.
    pub fn exhausted(self) -> Option<Self> {
        match self {
            Self::Descale(step) => step.exhausted().map(Self::Descale),
            Self::Fill(step) => step.unfinished().map(Self::Fill),
            Self::Milk(step) => step.exhausted().map(Self::Milk),
            Self::Repair(Repair::Prime) => Some(Self::Repair(Repair::Ask)),
            Self::Cleaning(_)
            | Self::Coffee(_)
            | Self::Empty(_)
            | Self::End(_)
            | Self::Exercise(_)
            | Self::Filter(_)
            | Self::Flush(_)
            | Self::Refill(_)
            | Self::Repair(_)
            | Self::Water(_) => None,
        }
    }

    /// Whether the user has done what the step waits for.
    pub const fn is_prepared(self, seen: &Context) -> bool {
        match self {
            Self::Descale(step) => step.is_prepared(seen),
            Self::Empty(step) => step.is_prepared(seen),
            Self::Fill(step) => step.is_prepared(seen),
            Self::Cleaning(_)
            | Self::Coffee(_)
            | Self::End(_)
            | Self::Exercise(_)
            | Self::Filter(_)
            | Self::Flush(_)
            | Self::Milk(_)
            | Self::Refill(_)
            | Self::Repair(_)
            | Self::Water(_) => true,
        }
    }

    /// Whether the step pumps the water of a coffee, which goes on after a
    /// refill.
    pub const fn is_watered(self) -> bool {
        matches!(
            self,
            Self::Coffee(Coffee::Brew(_) | Coffee::Infuse(_) | Coffee::Prime(_))
                | Self::Flush(Flush { purpose: Purpose::Dilution, step: Position::Pump })
        )
    }

    /// Whether the step waits for the refill of an empty tank.
    pub fn needs_refill(self, seen: &Context) -> bool {
        match self {
            Self::Coffee(step) => step.needs_refill(seen),
            Self::Flush(step) => step.needs_refill(seen),
            Self::Cleaning(_)
            | Self::Descale(_)
            | Self::Empty(_)
            | Self::End(_)
            | Self::Exercise(_)
            | Self::Fill(_)
            | Self::Filter(_)
            | Self::Milk(_)
            | Self::Refill(_)
            | Self::Repair(_)
            | Self::Water(_) => false,
        }
    }

    /// Get what follows the step.
    pub fn next(self, seen: &Context) -> Next<Self> {
        match self {
            Self::Cleaning(step) => step.next().map(Self::Cleaning),
            Self::Coffee(step) => step.next(seen).map(Self::Coffee),
            Self::Descale(step) => step.next().map(Self::Descale),
            Self::Empty(step) => step.next(seen).map(Self::Empty),
            Self::End(step) => step.next(seen.thickness, seen.boiler).map(Self::End),
            Self::Exercise(step) => step.next().map(Self::Exercise),
            Self::Fill(step) => step.next(seen).map(Self::Fill),
            Self::Filter(step) => step.next().map(Self::Filter),
            Self::Flush(step) => step.next(seen).map(Self::Flush),
            Self::Milk(step) => step.next(seen).map(Self::Milk),
            Self::Refill(_) => Next::Go(Self::Coffee(Coffee::Home)),
            Self::Repair(step) => step.next(seen).map(Self::Repair),
            Self::Water(step) => step.next(seen).map(Self::Water),
        }
    }

    /// Get the demand of the step.
    pub fn phase(self, seen: &Context) -> Phase {
        match self {
            Self::Cleaning(step) => step.phase(),
            Self::Coffee(step) => step.phase(seen),
            Self::Descale(step) => step.phase(),
            Self::Empty(step) => step.phase(),
            Self::End(step) => step.phase(),
            Self::Exercise(step) => step.phase(),
            Self::Fill(step) => step.phase(),
            Self::Filter(step) => step.phase(),
            Self::Flush(step) => step.phase(seen),
            Self::Milk(step) => step.phase(seen),
            Self::Refill(_) => Phase::ASK,
            Self::Repair(step) => step.phase(seen),
            Self::Water(step) => step.phase(seen),
        }
    }

    /// Get what a step that waits for the user asks for.
    pub const fn question(self) -> Question {
        match self {
            Self::Descale(Descale::Finish) | Self::Empty(Empty::Finish) => Question::Done,
            Self::Descale(Descale::Refill(_) | Descale::Refresh(_)) | Self::Fill(_) => Question::FillTank,
            Self::Empty(Empty::Ask) => Question::EmptyTank,
            Self::Flush(Flush { purpose: _, step: Position::Ask }) => Question::PlaceCup,
            Self::Flush(Flush { purpose: _, step: Position::Drawer }) => Question::Refresh,
            Self::Flush(Flush { purpose: _, step: Position::Remove }) => Question::TakeCup,
            Self::Refill(_) => Question::Coffee,
            Self::Repair(Repair::Fit) => Question::BrewUnit,
            Self::Cleaning(_)
            | Self::Coffee(_)
            | Self::Descale(_)
            | Self::Empty(_)
            | Self::End(_)
            | Self::Exercise(_)
            | Self::Filter(_)
            | Self::Flush(_)
            | Self::Milk(_)
            | Self::Repair(_)
            | Self::Water(_) => Question::Confirm,
        }
    }

    /// Get what the step does for the state.
    pub fn shown(self, seen: &Context) -> Shown {
        match self {
            Self::Cleaning(step) => step.shown(),
            Self::Coffee(step) => step.shown(seen),
            Self::Descale(step) => step.shown(),
            Self::Empty(step) => step.shown(),
            Self::End(_) => Shown::Finish,
            Self::Exercise(step) => step.shown(),
            Self::Fill(step) => step.shown(),
            Self::Filter(step) => step.shown(),
            Self::Flush(step) => step.shown(),
            Self::Milk(step) => step.shown(),
            Self::Refill(_) => Shown::Wait,
            Self::Repair(step) => step.shown(),
            Self::Water(step) => step.shown(),
        }
    }
}

/// Get the reading down to which water cools a boiler that is too hot: `share`
/// thirty-seconds of what it is above the limit stay. `None` for a boiler that
/// is cool enough.
pub fn cooling_goal(seen: &Context, share: u16) -> Option<Reading> {
    let above = seen.boiler.map_or(0, |shown| shown.get().saturating_sub(COOL));
    (above > 0).then(|| Reading::new(COOL.saturating_add(above.saturating_mul(share).wrapping_shr(5))))
}

/// Get the water that a rinse or water for a cup needs in addition.
pub const fn refill(evaporation: Evaporation) -> Millilitres {
    match evaporation {
        Evaporation::None => Millilitres::ZERO,
        Evaporation::Steam => STEAM_REFILL,
        Evaporation::Water => REFILL,
    }
}
