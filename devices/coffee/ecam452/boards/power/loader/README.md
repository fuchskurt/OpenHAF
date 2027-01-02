# ecam452-loader

Starts the firmware, and takes a new one from the radio module, see [docs/update.md](../../../docs/update.md). It is in the first 4 KiB of
the flash, which only a probe writes.

It holds the pins of all loads low from its first instructions on. It never starts the bootloader in the ROM of the chip.
