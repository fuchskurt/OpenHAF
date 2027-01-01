# ecam-protocol

Messages between the power board, the display board and the radio module. [Protocol](../../docs/protocol.md) has their contents, and
`ecam-messages` their types.

- `link`: handles the blocks of the display board and the packets of the radio module, and builds the replies
- `client`: what each of both gets: the answer to its last request, and changed values until it has acknowledged them
- `check`: whether water and grounds container are enough for a recipe
- `machine`: state of the machine for both
- `module`: supervision of the radio module, which is asked for a sign of life after 60 s and is missing after 120 s
- `packet`: packets of the radio module and the parser of its port
- `passage`: request of the radio module that waits for the display board

The crate has no access to the hardware and no clock: each call gets the time. The blocks are in `ecam-display`.

Both clients have the same requests. The display board cannot restart the chip, and the radio module controls the machine only with the
permission in the settings, which only the display board can give. Updates need no permission.
