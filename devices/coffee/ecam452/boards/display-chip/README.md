# ecam452-display-chip

Drivers for the display board that its loader and the [program that installs it](../display-install/README.md) use: the link to the power board, the
CRC unit, the clock, the watchdog and the lights. They use the registers of the chip without the drivers of Embassy and without interrupts.
Every wait has a timeout.

The chip runs with its HSI of 64 MHz and the clocks of a reset. The supply of the core stays as the reset leaves it.
