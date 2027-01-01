# ecam452-display

Firmware for the display board. Its [loader](../display-loader/README.md) copies it from the external flash into the RAM and starts it, see
[docs/display-update.md](../../docs/display-update.md).

It shows its version, whether the power board answers, and the state of its place in the flash. It lights the key that is touched, answers
the messages of an update, and confirms itself after 10 s with valid blocks. It sends no commands to the machine.

It has no tasks: one loop exchanges the blocks and reads the touch panel. Every wait has a timeout, and the watchdog resets a loop that
hangs.

The RAM from 0x24000000 on has the program, which nothing changes while it runs, and from 0x240B5000 on the picture. Stack and data are in
the DTCM.
