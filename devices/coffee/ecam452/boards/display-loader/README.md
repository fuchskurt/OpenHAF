# ecam452-display-loader

Starts the firmware of the display board, and takes a new one from the radio module through the power board, see
[docs/display-update.md](../../docs/display-update.md). It is in the first 32 KiB of the flash, which only a probe writes.
[crates/display](../../crates/display/README.md) has its steps, and [boards/display-chip](../display-chip/README.md) its drivers.

It holds backlight, buzzer and display off. Stack and data are in the DTCM, so that the whole AXI SRAM is free for the firmware.
