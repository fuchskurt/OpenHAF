//! Loops that show a hand movement: parts of the machine move in a room that is
//! seen by a parallel camera, so each movement is a shift of a picture.

#[cfg(feature = "surface")] pub mod room;

/// Hand movement.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand {
    /// Fill in beans.
    Beans,
    /// Take the brew unit out, rinse it and put it in.
    BrewUnit,
    /// Place a vessel while the water circuit runs empty.
    Circuit,
    /// Clean the milk container.
    CleanMilk,
    /// Place a cup.
    Cup,
    /// Take the cup away.
    CupAway,
    /// Fill descaler and water into the tank.
    Descaler,
    /// Put the water filter into the tank.
    Filter,
    /// Empty the grounds container.
    Grounds,
    /// Insert the empty grounds container.
    GroundsIn,
    /// Insert the milk container.
    MilkIn,
    /// Fill in ground coffee.
    Powder,
    /// Insert the water spout.
    SpoutIn,
    /// Fill the water tank.
    Tank,
    /// Insert the water tank.
    TankIn,
    /// Take the full water tank out and insert it empty.
    TankOut,
}
