# ecam452-display-chip

Drivers for the display board that its loader, the [program that installs it](../display-install/README.md), the
[starter](../display-start/README.md) and its [programs](../display/README.md) use. They use the registers of the chip without the drivers of
Embassy and without interrupts. Every wait has a timeout.

- **Loader and installer:** the link to the power board, the CRC unit, the clock, the watchdog and the lights. The chip runs with its HSI of
  64 MHz and the clocks of a reset. The supply of the core stays as the reset leaves it.
- **Starter and programs:** the CRC unit, the external flash at OCTOSPI1, the supply, and the mark of the last start.
