//! Sectors of the external flash, the smallest parts that change.

/// Bytes of a sector.
pub const LENGTH: usize = 4096;

/// [`LENGTH`] as a distance.
pub const LENGTH_U32: u32 = LENGTH.saturating_cast();

/// Sectors of the flash with its 16 MB.
pub const COUNT: u16 = 4096;

const _: () = assert!(LENGTH_U32.saturating_cast::<usize>() == LENGTH, "a distance has the length of a sector");

/// Content of a sector.
pub type Content = [u8; LENGTH];

/// Number of a sector.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Sector(u16);

impl Sector {
    /// First one, which has the begin of the index.
    pub const FIRST: Self = Self(0);

    /// Get the distance of its first byte from the begin of the flash.
    #[inline]
    #[must_use = "the place is only read"]
    pub fn address(self) -> u32 { u32::from(self.0).saturating_mul(LENGTH_U32) }

    /// Get the number.
    #[inline]
    #[must_use = "the number is only read"]
    pub const fn get(self) -> u16 { self.0 }

    /// Create from a `number`, `None` behind the end of the flash.
    #[inline]
    #[must_use = "the sector is only made"]
    pub fn new(number: u16) -> Option<Self> { (number < COUNT).then_some(Self(number)) }
}

#[cfg(test)]
mod tests {
    use super::Sector;

    #[test]
    fn sectors_end_with_the_flash() {
        assert_eq!(Sector::new(4_095).map(Sector::address), Some(0xFF_F000), "the last one");
        assert_eq!(Sector::new(4_096), None, "behind it");
    }
}
