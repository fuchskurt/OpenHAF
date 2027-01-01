//! Symbols, which the build draws in the order of their numbers.

/// Symbol of a line, 24 points high.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Sign {
    /// Arrow to the left.
    Back,
    /// Coffee bean.
    Bean,
    /// Outline of a coffee bean.
    BeanEmpty,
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
