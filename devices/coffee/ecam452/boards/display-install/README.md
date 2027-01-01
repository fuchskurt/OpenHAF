# ecam452-display-install

Writes the [loader](../display-loader/README.md) into the first 32 KiB of the flash of the display board. A probe starts this program in the
RAM, and it tells each step in German. `cargo make display-flash` builds the loader and this program and runs it, see
[docs/display-update.md](../../docs/display-update.md#installation).

1. It checks the chip, the read protection, the boot address and that no other change of the option bytes waits.
2. It takes the write protection of the sectors 0 to 3 away.
3. It erases them, writes the loader and compares it. The first 16 bytes come last.
4. It protects these sectors again and checks the option bytes.
5. It looks for the external flash, and only reads it.

It changes only the bits of these sectors in the write protection. It can be stopped at any time and started again while the probe is
connected.
