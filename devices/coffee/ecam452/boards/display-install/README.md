# ecam452-display-install

Writes the [loader](../display-loader/README.md) into the first 32 KiB of the flash of the display board, and erases the rest. A probe starts
this program in the RAM, and it tells each step in German. `cargo make display-flash` builds the loader and this program and runs it, see
[docs/display-update.md](../../docs/display-update.md#installation).

1. It checks the chip, the read protection, the boot address and that no other change of the option bytes waits.
2. It takes the write protection of all sectors away.
3. It erases all sectors, the last one first, so that nothing looks like the seal of a firmware.
4. It writes the loader, the first 16 bytes last, and compares the whole flash.
5. It protects the sectors 0 to 3 and checks the option bytes. The sectors 4 to 15 stay without protection, as the loader writes the firmware
   there.

It changes no option but the write protection. It can be stopped at any time and started again while the probe is connected.
