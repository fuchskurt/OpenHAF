//! What a touch of an area or of a key does.

use crate::topic::Topic;
#[cfg(feature = "surface")]
use crate::{advice::Taste, tone::Tone};
use ecam_messages::{
    drink::{Drink, Page as Deck},
    recipe::{Key as Recipe, Profile, Size, Tea},
    request::Act,
    setting::Place,
    state::Function,
};
#[cfg(feature = "surface")]
use ecam_talk::tile::Place as Spot;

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
    /// Get the drinks that it shows.
    pub(crate) const fn filter(self) -> Filter {
        match self {
            Self::Cold => Filter::Deck(Deck::Cold),
            Self::Favourites => Filter::Favourites,
            Self::Hot => Filter::Deck(Deck::Hot),
            Self::ToGo => Filter::Deck(Deck::ToGo),
        }
    }
}

/// Which drinks are shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Filter {
    /// All.
    All,
    /// Those of a key.
    Deck(Deck),
    /// Favourites of the profile.
    Favourites,
}

impl Filter {
    /// Get the key whose light is on.
    pub(crate) const fn key(self) -> Option<Key> {
        match self {
            Self::All => None,
            Self::Deck(Deck::Cold) => Some(Key::Cold),
            Self::Deck(Deck::Hot) => Some(Key::Hot),
            Self::Deck(Deck::ToGo) => Some(Key::ToGo),
            Self::Favourites => Some(Key::Favourites),
        }
    }
}

/// Page that the user has chosen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Page {
    /// All alarms.
    Alarms,
    /// Amounts of a drink.
    Amounts(Drink),
    /// Question before a program.
    Ask(Function),
    /// Choice of the beans.
    Beans,
    /// What beans change.
    Blend(Place),
    /// Programs for the care.
    Care,
    /// Recipes that the user has changed.
    Changes,
    /// What the user does at the machine.
    Chore(Chore),
    /// Question before beans are deleted.
    Discard(Place),
    /// Drinks of a key.
    Drinks,
    /// Versions and counters.
    Information,
    /// Keyboard for a name.
    Letters(Owner),
    /// Menu.
    Menu,
    /// Settings that are changed often.
    Panel,
    /// Choice of the profile.
    Profiles,
    /// Question whether the display can show 60 pictures for a second.
    #[cfg(feature = "surface")]
    Quick,
    /// Recipe of a drink.
    Recipe(Drink),
    /// Question before a changed recipe goes back to that of the firmware.
    Revert(Recipe),
    /// Settings.
    Settings,
    /// Each tone.
    #[cfg(feature = "surface")]
    Sounds,
    /// Question before a tile switches something.
    #[cfg(feature = "surface")]
    Switch(Spot),
    /// Kinds of tea.
    Teas(Drink),
    /// Test espresso of beans.
    #[cfg(feature = "surface")]
    Test(Place),
    /// Setting.
    Topic(Topic),
}

impl Page {
    /// Get the page to go back to.
    pub(crate) const fn parent(self) -> Self {
        match self {
            Self::Alarms | Self::Drinks | Self::Menu | Self::Panel | Self::Recipe(_) => Self::Drinks,
            #[cfg(feature = "surface")]
            Self::Quick => Self::Topic(Topic::Rate),
            #[cfg(feature = "surface")]
            Self::Sounds => Self::Topic(Topic::Tones),
            #[cfg(feature = "surface")]
            Self::Switch(_) => Self::Drinks,
            #[cfg(feature = "surface")]
            Self::Test(place) => Self::Blend(place),
            Self::Ask(Function::Restore) | Self::Changes | Self::Topic(_) => Self::Settings,
            Self::Ask(_) => Self::Care,
            Self::Chore(_) => Self::Information,
            Self::Amounts(drink) | Self::Teas(drink) => Self::Recipe(drink),
            Self::Beans | Self::Care | Self::Information | Self::Profiles | Self::Settings => Self::Menu,
            Self::Blend(_) => Self::Beans,
            Self::Revert(_) => Self::Changes,
            Self::Discard(place) | Self::Letters(Owner::Beans(place)) => Self::Blend(place),
            Self::Letters(Owner::User(_)) => Self::Profiles,
        }
    }
}

/// What the user does at the machine without a program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Chore {
    /// Empty the grounds container.
    Grounds,
    /// Fill the water tank.
    Tank,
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
    /// Temperature that the beans want.
    BeanHeat(Place),
    /// Roast of the beans.
    BeanRoast(Place),
    /// Strength that the beans change.
    BeanShift(Place),
    /// Coffee of a recipe.
    Coffee,
    /// Dial of the grinder for the beans.
    Dial(Place),
    /// Milk or water of a recipe.
    Extra,
    /// Strength of a recipe.
    Strength,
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
    /// Take the advice for the beans.
    #[cfg(feature = "surface")]
    Adopt,
    /// Go back.
    Back,
    /// Change a value.
    Change(Value, Way),
    /// Choose beans, or none.
    Choose(Option<Place>),
    /// Close the page of an update.
    Close,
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
    /// Choose the one with this number for a setting.
    Pick(Topic, u8),
    /// Play a tone.
    #[cfg(feature = "surface")]
    Play(Tone),
    /// Switch what a tile shows.
    #[cfg(feature = "surface")]
    Press(Spot),
    /// Keep 60 pictures for a second.
    #[cfg(feature = "surface")]
    Quick,
    /// Restart the display with the new pictures.
    Renew,
    /// Go back to the recipe of the firmware.
    Revert(Recipe),
    /// Start a program.
    Run(Function),
    /// Choose the size.
    Size(Size),
    /// Make the drink of the recipe.
    Start,
    /// Tell how the test espresso tasted.
    #[cfg(feature = "surface")]
    Taste(Taste),
    /// Choose the kind of a tea.
    Tea(Tea),
    /// Make a test espresso.
    #[cfg(feature = "surface")]
    Test(Place),
    /// Use the keyboard.
    Type(Letter),
    /// Tell that the water filter was taken out.
    Unfit,
    /// Choose a profile.
    User(Profile),
    /// Show one large drink, or six small ones.
    #[cfg(feature = "surface")]
    View,
}
