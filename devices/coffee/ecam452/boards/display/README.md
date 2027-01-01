# ecam452-display

Firmware for the display board. Its [loader](../display-loader/README.md) starts it in the flash of the processor, see
[docs/display-update.md](../../docs/display-update.md).

It shows its version and whether the power board answers, lights the key that is touched, and answers the messages of an update. It sends no
commands to the machine.

It has no tasks: one loop exchanges the blocks and reads the touch panel. Every wait has a timeout, and the watchdog resets a loop that
hangs.

The picture is at the start of the AXI SRAM. Stack and data are in the DTCM.
