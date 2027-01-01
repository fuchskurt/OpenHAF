# ecam452-display

Firmware for the display board. Its [loader](../display-loader/README.md) starts it in the flash of the processor, see
[docs/display-update.md](../../docs/display-update.md).

It shows its version and whether the power board answers, lights the key that is touched, and answers the messages of an update. The
backlight is always on.

It has no commands for the machine. The key for the favourites, held for 5 s, turns WLAN and remote control on in the settings, so that the
radio module may start drinks. The display tells when the power board has it.

It has no tasks: one loop exchanges the blocks and reads the touch panel. Every wait has a timeout, and the watchdog resets a loop that
hangs.

The picture is at the start of the AXI SRAM. Stack and data are in the DTCM.
