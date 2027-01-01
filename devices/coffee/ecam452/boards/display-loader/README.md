# ecam452-display-loader

Starts the firmware of the display board, and takes a new one from the radio module through the power board, see
[docs/display-update.md](../../docs/display-update.md). It is in the first 32 KiB of the flash, which only a probe writes.
[crates/display](../../crates/display/README.md) has its steps, and [boards/display-chip](../display-chip/README.md) its drivers.

It changes only the sectors 4 to 15 of the flash. The processor stands still while a sector is erased or a word is written. A word with a
wrong check value is a fault of the bus for a usual read, so the handler of the NMI reads all words, where this fault is ignored.

It holds backlight, buzzer and display off.
