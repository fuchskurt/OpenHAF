# mittzon-controller-loader

Starts the firmware, and takes a new one from the remote control, see [docs/update.md](../../../docs/update.md). It is in the first 4 KiB of
the flash, which only a probe writes. The installation protects them against a write by the option bytes of the chip, see
[docs/flashing.md](../../../docs/flashing.md).

It holds both enable lines of the motors low from its first instructions on. It never starts the bootloader in the ROM of the chip, which
raises one of them.
