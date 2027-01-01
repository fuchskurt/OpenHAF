//! Supply of the chip, see `docs/display-firmware.md`.

use core::hint;
use embassy_stm32::pac::PWR;

/// Lowest byte of the supply register for the LDO alone, which is the only
/// supply of a chip without a step-down converter.
const LDO: u32 = 2;

/// Looks at the supply until the wait has failed, 1 ms at least.
const LOOKS: u32 = 50_000;

/// Choose the supply, and wait until it is right. Returns whether it is the LDO
/// alone, without which there are no 272 MHz. A register that is locked with
/// another one keeps it until the supply is lost.
#[inline]
#[must_use = "272 MHz need this supply"]
pub fn set_up() -> bool {
    PWR.cr3().modify(|supply| {
        supply.set_bypass(false);
        supply.set_ldoen(true);
        supply.set_sden(false);
    });
    let is_right = (0..LOOKS).any(|_| {
        hint::spin_loop();
        PWR.csr1().read().actvosrdy()
    });
    is_right && PWR.cr3().read().0 & 0xFF == LDO
}
