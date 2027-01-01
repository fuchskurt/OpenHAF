//! Symbols, which the build draws in the order of their numbers.

/// Symbol of a tile, 48 points high.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Picture {
    /// Coffee beans.
    Beans,
    /// Brew unit.
    BrewUnit,
    /// Cup of coffee.
    Coffee,
    /// Grounds container.
    Container,
    /// Drop with a check mark.
    Descale,
    /// Check mark in a circle.
    Done,
    /// Small cup.
    Espresso,
    /// Water filter.
    Filter,
    /// Gear.
    Gear,
    /// Glass with ice.
    Ice,
    /// Letter i in a circle.
    Info,
    /// Glass with coffee and milk.
    Latte,
    /// Cable that is torn.
    Link,
    /// Milk container.
    Milk,
    /// Mug with a lid.
    Mug,
    /// Jug.
    Pot,
    /// Symbol of a switch.
    Power,
    /// Drops of a rinse.
    Rinse,
    /// Water tank.
    Tank,
    /// Cup with a bag of tea.
    Tea,
    /// Head and shoulders.
    User,
    /// Glass of water.
    Water,
}

/// Symbol of a line, 24 points high.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Sign {
    /// Arrow to the left.
    Back,
    /// Check mark.
    Check,
    /// Erases a letter.
    Erase,
    /// Three lines.
    Menu,
    /// Less.
    Minus,
    /// Arrow to the right.
    Next,
    /// Pencil.
    Pencil,
    /// More.
    Plus,
    /// Large letters.
    Shift,
    /// Star.
    Star,
    /// Outline of a star.
    StarEmpty,
    /// Triangle with an exclamation mark.
    Warning,
}
