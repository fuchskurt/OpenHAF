# ecam-protocol

Telegrams between the power board, the control board and the radio module.

- `exchange`: full-duplex exchange of two frames with the control board, called for the first two bytes and for the others together
- `link`: handles complete frames of the control board and packets of the radio module, and builds the replies
- `packet`: packets of the radio module and the parser of its port
- `radio`: requests of the radio module, their answers and the message with the state
- `tunnel`: request of the radio module that waits for the control board
- `module`: supervision of the radio module, which is missing after 120 s of silence
- `machine`: state of the machine that the telegrams show
- `frame` and `check`: frames of at most 150 bytes with their check values

The crate has no access to the hardware and no clock: each call gets the time, and `deadline` says when the next one is due.

A command is executed even while a request of the radio module waits, and the next reply always acknowledges it. Load tests are refused.
The radio module can turn the machine on or off only with the permission in the settings, which only the control board can give.
