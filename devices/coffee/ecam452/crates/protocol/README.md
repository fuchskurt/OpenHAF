# ecam-protocol

Messages between the power board, the display board and the radio module.

- `link`: handles the blocks of the display board and the packets of the radio module, and builds the replies
- `message`: requests of both boards, their answers and the message with the state
- `passage`: request of the radio module that waits for the display board
- `recipe`: recipe of a command and its errors
- `packet`: packets of the radio module and the parser of its port
- `module`: supervision of the radio module, which is missing after 120 s of silence
- `machine`: state of the machine that the messages show

The crate has no access to the hardware and no clock: each call gets the time. The blocks are in `ecam-display`.

A request of the display board is done once for its tag, and its answer is repeated while the request comes. Load tests do not exist.
The radio module can control the machine only with the permission in the settings, which only the display board can give. Updates need no permission.
