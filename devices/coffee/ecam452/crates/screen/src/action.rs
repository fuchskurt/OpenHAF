//! What a touch of an area or of a key does.

use ecam_messages::{
    drink::{Drink, Page as Deck},
    recipe::{Profile, Size},
    request::Act,
    setting::Place,
    state::Function,
};

/// Key beside the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    /// Cold drinks.
    Cold,
    /// Favourites.
    Favourites,
    /// Hot drinks.
    Hot,
    /// Drinks to go.
    ToGo,
}

impl Key {
    /// Get the page of its drinks, `None` for the favourites.
    pub(crate) const fn deck(self) -> Option<Deck> {
        match self {
            Self::Cold => Some(Deck::Cold),
            Self::Favourites => None,
            Self::Hot => Some(Deck::Hot),
            Self::ToGo => Some(Deck::ToGo),
        }
    }

    /// Get the key with all touched `fields`, `None` without one or for fields
    /// of several keys. Each key has two fields.
    pub(crate) const fn touched(fields: u8) -> Option<Self> {
        match fields {
            0x01 | 0x10 | 0x11 => Some(Self::Cold),
            0x02 | 0x20 | 0x22 => Some(Self::Hot),
            0x04 | 0x40 | 0x44 => Some(Self::ToGo),
            0x08 | 0x80 | 0x88 => Some(Self::Favourites),
            _ => None,
        }
    }
}

/// Page that the user has chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Page {
    /// All alarms.
    Alarms,
    /// Question before a program.
    Ask(Function),
    /// Choice of the beans.
    Beans,
    /// What beans change.
    Blend(Place),
    /// Programs for the care.
    Care,
    /// Drinks of a key.
    Drinks,
    /// Versions and counters.
    Information,
    /// Keyboard for a name.
    Letters(Owner),
    /// Menu.
    Menu,
    /// Choice of the profile.
    Profiles,
    /// Recipe of a drink.
    Recipe(Drink),
    /// Settings.
    Settings,
}

impl Page {
    /// Get the page to go back to.
    pub(crate) const fn parent(self) -> Self {
        match self {
            Self::Alarms | Self::Drinks | Self::Menu | Self::Recipe(_) => Self::Drinks,
            Self::Ask(Function::Restore) => Self::Settings,
            Self::Ask(_) => Self::Care,
            Self::Beans | Self::Care | Self::Information | Self::Profiles | Self::Settings => Self::Menu,
            Self::Blend(_) => Self::Beans,
            Self::Letters(Owner::Beans(place)) => Self::Blend(place),
            Self::Letters(Owner::User(_)) => Self::Profiles,
        }
    }
}

/// What a name belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owner {
    /// Beans at a place.
    Beans(Place),
    /// Profile.
    User(Profile),
}

/// Direction of a change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Way {
    /// Less.
    Less,
    /// More.
    More,
}

/// Value that the user changes step by step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Value {
    /// Time until the machine turns itself off.
    AutoOff,
    /// Temperature that the beans want.
    BeanHeat(Place),
    /// Strength that the beans change.
    BeanShift(Place),
    /// Brightness of the display.
    Brightness,
    /// Coffee of a recipe.
    Coffee,
    /// Dial of the grinder for the beans.
    Dial(Place),
    /// Milk or water of a recipe.
    Extra,
    /// Water hardness.
    Hardness,
    /// Permission of the radio module.
    Radio,
    /// Energy saving.
    Saving,
    /// Strength of a recipe.
    Strength,
    /// Temperature of a tea.
    Tea,
    /// Temperature of the coffee.
    Temperature,
    /// Tones.
    Tones,
}

/// Key of the keyboard.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Letter {
    /// Letter, digit or sign.
    Add(char),
    /// Take the last one away.
    Erase,
    /// Show the other characters.
    Other,
    /// Large or small letters.
    Shift,
}

/// What a touch does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    /// Tell the running program something.
    Act(Act),
    /// Go back.
    Back,
    /// Change a value.
    Change(Value, Way),
    /// Choose beans, or none.
    Choose(Option<Place>),
    /// Free the place of beans.
    Delete(Place),
    /// Add the drink of the recipe to the favourites, or take it away.
    Favour,
    /// Tell that the hopper is full.
    Filled,
    /// Show a page.
    Go(Page),
    /// Keep the recipe.
    Keep,
    /// Keep the name.
    Name,
    /// Show the next part of the page.
    Next,
    /// Go back to the recipe of the firmware.
    Original,
    /// Show the part of the page before.
    Previous,
    /// Start a program.
    Run(Function),
    /// Choose the size.
    Size(Size),
    /// Make the drink of the recipe.
    Start,
    /// Use the keyboard.
    Type(Letter),
    /// Tell that the water filter was taken out.
    Unfit,
    /// Choose a profile.
    User(Profile),
}
