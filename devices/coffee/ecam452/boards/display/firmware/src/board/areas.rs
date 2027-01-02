//! Areas of the memory for the surface: what the processor keeps in its caches,
//! and what it must not touch.
#![expect(unsafe_code, reason = "the MPU changes what each access does")]

#[cfg(feature = "surface")]
use cortex_m::peripheral::{CPUID, SCB};
use cortex_m::{Peripherals, asm, peripheral::MPU};

/// Bits that turn the areas on, with the usual ones outside of them.
const ON: u32 = 5;

/// Number of the area with the pictures, above all others.
#[cfg(feature = "surface")]
const PICTURES: u32 = 4;

/// Pictures in the external flash.
#[cfg(feature = "surface")]
const FLASH: Area = Area { power: 24, start: 0x9000_0000, usage: Use::Constants };

/// Number of the first area with the second strip.
#[cfg(feature = "surface")]
const SECOND: u32 = 5;

/// Second strip up to the mark, where the firmware has its masks.
#[cfg(feature = "surface")]
const STRIP: [Area; 4] = [
    Area { power: 15, start: 0x240B_0000, usage: Use::Strip },
    Area { power: 14, start: 0x240B_8000, usage: Use::Strip },
    Area { power: 13, start: 0x240B_C000, usage: Use::Strip },
    Area { power: 12, start: 0x240B_E000, usage: Use::Strip },
];

/// Bytes of the cache for the data. To clean all of it takes less time than to
/// clean as many lines one by one.
#[cfg(feature = "surface")]
const ALL: usize = 0x4000;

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

/// Cache for the data.
#[cfg(feature = "surface")]
pub struct Caches {
    /// Size of the caches.
    cpuid: CPUID,
    /// Registers of the caches.
    scb:   SCB,
}

#[cfg(feature = "surface")]
impl Caches {
    /// Forget `bytes` from a `place` on, which the DMA has written.
    ///
    /// # Safety
    ///
    /// The place and the length are whole lines, which the processor has not
    /// written since they were released.
    pub unsafe fn forget(&mut self, place: usize, bytes: usize) {
        if bytes >= ALL {
            // None of these lines has anything to write back.
            self.scb.clean_invalidate_dcache(&mut self.cpuid);
        } else {
            // SAFETY: the caller promises it.
            unsafe { self.scb.invalidate_dcache_by_address(place, bytes) }
        }
    }

    /// Create with the registers.
    pub const fn new(cpuid: CPUID, scb: SCB) -> Self { Self { cpuid, scb } }

    /// Write back and forget `bytes` from a `place` on, which the DMA reads and
    /// writes.
    pub fn release(&mut self, place: usize, bytes: usize) {
        if bytes >= ALL {
            self.scb.clean_invalidate_dcache(&mut self.cpuid);
        } else {
            self.scb.clean_invalidate_dcache_by_address(place, bytes);
        }
    }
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
    for (number, area) in (SECOND..).zip(&STRIP) {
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
