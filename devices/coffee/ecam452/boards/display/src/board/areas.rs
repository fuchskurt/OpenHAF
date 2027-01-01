//! Areas of the memory for the surface: what the processor keeps in its caches,
//! and what it must not touch.
#![expect(unsafe_code, reason = "the MPU changes what each access does")]

use cortex_m::{Peripherals, asm, peripheral::MPU};

/// Bits that turn the areas on, with the usual ones outside of them.
const ON: u32 = 5;

/// Number of the area with the pictures, above all others.
#[cfg(feature = "surface")]
const PICTURES: u32 = 4;

/// Pictures in the external flash.
#[cfg(feature = "surface")]
const FLASH: Area = Area { power: 24, start: 0x9000_0000, usage: Use::Constants };

/// Number of the first area with the strip of a film.
#[cfg(feature = "surface")]
const FILM: u32 = 5;

/// Strip of a film up to the mark, where the firmware has its masks.
#[cfg(feature = "surface")]
const FILMS: [Area; 3] = [
    Area { power: 15, start: 0x240B_0000, usage: Use::Strip },
    Area { power: 14, start: 0x240B_8000, usage: Use::Strip },
    Area { power: 13, start: 0x240B_C000, usage: Use::Strip },
];

/// Areas. A later one wins where two overlap.
const AREAS: [Area; 4] = [
    Area { power: 20, start: 0x2400_0000, usage: Use::Plain },
    Area { power: 16, start: 0x240A_0000, usage: Use::Strip },
    Area { power: 18, start: 0x240C_0000, usage: Use::Program },
    Area { power: 28, start: 0x9000_0000, usage: Use::Nothing },
];

/// How the processor uses an area.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    /// Constants that are kept in the cache, without a program.
    #[cfg(feature = "surface")]
    Constants,
    /// No access, also not in advance.
    Nothing,
    /// Memory of the DMA without a cache.
    Plain,
    /// Program with its constants, which nothing changes.
    Program,
    /// Memory whose cache is written back.
    Strip,
}

impl Use {
    /// Get the bits of the attributes: no program, permissions and the kind of
    /// the cache.
    const fn bits(self) -> u32 {
        match self {
            #[cfg(feature = "surface")]
            Self::Constants => 0x160B_0000,
            Self::Nothing => 0x1000_0000,
            Self::Plain => 0x1308_0000,
            Self::Program => 0x060B_0000,
            Self::Strip => 0x130B_0000,
        }
    }
}

/// Area. Its length is a power of 2, and its start a multiple of it.
struct Area {
    /// Length as a power of 2.
    power: u32,
    /// Address.
    start: u32,
    /// Use.
    usage: Use,
}

/// Set an area, or turn it off.
fn set(mpu: &MPU, number: u32, area: Option<&Area>) {
    let (start, bits) =
        area.map_or((0, 0), |own| (own.start, own.usage.bits() | own.power.saturating_sub(1).wrapping_shl(1) | 1));
    asm::dmb();
    // SAFETY: this chooses the area that is set.
    unsafe { mpu.rnr.write(number) }
    // SAFETY: the area is off while its start changes.
    unsafe { mpu.rasr.write(0) }
    // SAFETY: as before.
    unsafe { mpu.rbar.write(start) }
    // SAFETY: each area has the use that the program makes of it.
    unsafe { mpu.rasr.write(bits) }
    asm::dsb();
    asm::isb();
}

/// Turn the areas and both caches on. The external flash is closed.
pub fn set_up(core: &mut Peripherals) {
    for (number, area) in (0..).zip(&AREAS) {
        set(&core.MPU, number, Some(area));
    }
    #[cfg(feature = "surface")]
    for (number, area) in (FILM..).zip(&FILMS) {
        set(&core.MPU, number, Some(area));
    }
    // SAFETY: all memories of the program are in these areas or usual ones.
    unsafe { core.MPU.ctrl.write(ON) }
    asm::dsb();
    asm::isb();
    core.SCB.enable_icache();
    core.SCB.enable_dcache(&mut core.CPUID);
}

/// Forbid each access to the external flash.
#[cfg(feature = "surface")]
pub fn close_flash(mpu: &MPU) { set(mpu, PICTURES, None); }

/// Permit to read the external flash.
#[cfg(feature = "surface")]
pub fn open_flash(mpu: &MPU) { set(mpu, PICTURES, Some(&FLASH)); }
