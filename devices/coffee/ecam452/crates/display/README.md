# ecam-display

What the display board, its loader and the power board share, see [docs/display-update.md](../../docs/display-update.md). It knows no chip:

| Module     | Contents                                                                 |
| ---------- | ------------------------------------------------------------------------ |
| `checksum` | CRC-32 in parts                                                          |
| `exchange` | Blocks between both boards, and their times                              |
| `firmware` | What a firmware owes to its loader: answers, confirmation and restart    |
| `flash`    | External flash, and a write that checks itself                           |
| `loader`   | Loader, one step at a time                                               |
| `place`    | Place for the firmware with its seal and its starts                      |
| `time`     | Clock that begins anew                                                   |
| `update`   | Messages of an update                                                    |

> **Warning**
> A loader in a machine never changes. Each later firmware and module must keep the blocks, the place with its seal and the messages.
