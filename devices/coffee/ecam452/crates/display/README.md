# ecam-display

What the display board, its loader and the power board share, see [docs/display-update.md](../../docs/display-update.md). It knows no chip:

| Module       | Contents                                                          |
| ------------ | ----------------------------------------------------------------- |
| `checksum`   | CRC-32 in parts                                                   |
| `exchange`   | Blocks between both boards, and their times                       |
| `firmware`   | What a firmware owes to its loader: answers and a restart         |
| `loader`     | Loader, which starts the firmware and takes a new one             |
| `seal`       | Room for the firmware in the flash of the processor, and its seal |
| `trial`      | Which program runs after a reset, and its mark                    |
| `unpack`     | Unpacking of the firmware in the starter                          |
| `update`     | Messages of an update                                             |

Its constants are the layout of the flash for the loader, the firmware and `tools/image`. Both `memory.x` repeat it, and a test compares
them.

> **Warning**
> A loader in a machine never changes. Each later firmware and module must keep the blocks, the room with its seal and the messages.
