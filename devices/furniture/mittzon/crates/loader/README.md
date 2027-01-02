# mittzon-loader

Checks the firmware at the start and takes a new one from the remote control, see [docs/update.md](../../docs/update.md).
`boards/controller/loader` runs it on the chip.

Its constants are the layout of the flash for the loader, the firmware and `tools/image`. Both `memory.x` repeat it, and an assertion
compares their numbers.

> **Warning**
> An update never replaces the loader. Each later firmware and remote control must keep what a loader in a desk has: `BAUD`, the start of
> the firmware at `MEMORY + FIRMWARE`, its `ROOM` with the `SEAL` at the end, and the version of the messages.
