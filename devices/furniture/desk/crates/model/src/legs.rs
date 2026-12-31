//! Values that both legs have.

use crate::units::Steps;

/// Value of each leg.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Legs<T> {
    /// Leg of motor 1.
    pub one: T,
    /// Leg of motor 2.
    pub two: T,
}

/// Leg of the desk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leg {
    /// Leg of motor 1.
    One,
    /// Leg of motor 2.
    Two,
}

impl Leg {
    /// Get the other leg.
    #[inline]
    #[must_use = "the leg is only read"]
    pub const fn other(self) -> Self {
        match self {
            Self::One => Self::Two,
            Self::Two => Self::One,
        }
    }
}

impl<T> Legs<T> {
    /// Whether both values satisfy `test`.
    #[inline]
    #[must_use = "the values are only tested"]
    pub fn all<F>(&self, test: F) -> bool
    where
        F: Fn(&T) -> bool,
    {
        test(&self.one) && test(&self.two)
    }

    /// Use one value for both legs.
    #[inline]
    #[must_use = "the values are only made"]
    pub const fn both(value: T) -> Self
    where
        T: Copy,
    {
        Self { one: value, two: value }
    }

    /// Get the first leg whose value satisfies `test`.
    #[inline]
    #[must_use = "the leg is only read"]
    pub fn find<F>(&self, test: F) -> Option<Leg>
    where
        F: Fn(&T) -> bool,
    {
        if test(&self.one) { Some(Leg::One) } else { test(&self.two).then_some(Leg::Two) }
    }

    /// Convert both values.
    #[inline]
    #[must_use = "the values are only made"]
    pub fn map<U, F>(self, mut convert: F) -> Legs<U>
    where
        F: FnMut(T) -> U,
    {
        Legs { one: convert(self.one), two: convert(self.two) }
    }

    /// Put the values of the same leg together.
    #[inline]
    #[must_use = "the values are only made"]
    pub fn zip<U>(self, other: Legs<U>) -> Legs<(T, U)> {
        Legs { one: (self.one, other.one), two: (self.two, other.two) }
    }
}

impl Legs<Steps> {
    /// Get by how many steps leg 1 is ahead of leg 2.
    #[inline]
    #[must_use = "the difference is only computed"]
    pub const fn difference(self) -> i32 { self.one.get().saturating_sub(self.two.get()) }
}
