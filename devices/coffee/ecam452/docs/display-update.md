# Link and updates of the display board

The display board and the power board exchange blocks of a fixed length. The loader of the display board uses the same blocks, so that the
radio module can install a firmware on the display board through the power board. Only a probe changes this loader.

## Blocks

The display board is the master of the SPI: mode 3, 2 MHz, no chip select, highest bit first. Each exchange has 192 bytes in both
directions at the same time:

| Byte    | Content                                                                                  |
| ------- | ---------------------------------------------------------------------------------------- |
| 0       | `E5`                                                                                     |
| 1       | Version of the blocks, 1                                                                 |
| 2       | Flags of the display board: bit 0 while somebody touches it, bit 1 for its loader. The power board sends 0 |
| 3       | Kind, 0 for none                                                                         |
| 4       | Tag: number of a request, which its answer repeats                                       |
| 5       | Length of the content, 0 to 180                                                          |
| 6–185   | Content, zeros behind it                                                                 |
| 186–187 | 0                                                                                        |
| 188–191 | CRC-32/MPEG-2 of the bytes before, lowest byte first                                     |

- The display board begins an exchange every 10 ms, and every 4 ms while an update runs. It pauses for at least 2 ms after each one.
- A damaged block is ignored. The display board pauses for 30 ms after one. The power board starts anew after 10 ms without a clock in
  an exchange that has begun, so both are in step again.
- An answer comes in one of the next exchanges. A request without an answer is repeated with the same tag.
- A display board without a valid block for 500 ms counts as absent.

## Kinds

Requests have the kinds of the [radio module](protocol.md#radio-module), and an answer has the kind plus 80. Two of them pass the power
board without a look at their content:

| Kind | Direction                 | Content                                                                            |
| ---- | ------------------------- | ---------------------------------------------------------------------------------- |
| 07   | Radio module to display   | At most 180 bytes. One at a time                                                   |
| 87   | Display to radio module   | At most 179 bytes. The power board adds the outcome in front, 0 for an answer and 3 for none within 1 s |
| 41   | Display to radio module   | At most 180 bytes that nobody asked for                                            |

The power board keeps a 07 until an exchange with a valid block of the display board comes after it was sent, and sends it again until the
answer is there.

## Flash

The external flash of the display board has two places for a firmware. The loader copies one into the RAM and starts it there. The
internal flash has only the loader.

| Address              | Content                                                    |
| -------------------- | ---------------------------------------------------------- |
| 0x000000 to 0x0FFFFF | Place 0: firmware of at most 0xC0000 bytes, seal at 0x0FF000 |
| 0x100000 to 0x1FFFFF | Place 1: the same, seal at 0x1FF000                        |
| 0x200000 and above   | Free for the firmware, such as pictures, fonts and recipes |

The seal has a sector of 4 KiB of its own:

| Offset | Content                                                                                            |
| ------ | -------------------------------------------------------------------------------------------------- |
| 0x000  | `4F 48 44 31`                                                                                      |
| 0x004  | Number, one more than that of the other place                                                      |
| 0x008  | Length of the firmware, 0x400 to 0xC0000 and a multiple of 4                                       |
| 0x00C  | CRC-32/MPEG-2 of the firmware                                                                      |
| 0x010  | Version (3 bytes), 0                                                                               |
| 0x014  | CRC-32/MPEG-2 of the 20 bytes before                                                               |
| 0x100  | Three bytes, `FF` at first. Each start of a firmware that is not confirmed turns the next one to 0 |
| 0x200  | `FF` at first. The firmware turns it to 0 once it works, and is confirmed then                     |

A seal is valid with its mark and its check value. A place can start if its seal is valid, its firmware has the CRC-32, and it is
confirmed or has a start left. All numbers are little endian.

## Start

1. The loader starts the watchdog with about 4 s and looks at both places.
2. It exchanges blocks for 300 ms. A `Hold` in this time keeps it.
3. It takes the place with the higher number that can start, copies it to 0x24000000, checks the CRC-32 of the copy, takes one of its starts
   if it is not confirmed, and jumps into it. The stack pointer has to be in a RAM of the chip and a multiple of 8, and the reset vector odd
   and in the firmware.
4. Without a place that can start it waits for an update.

The firmware starts with the clocks of a reset (HSI, 64 MHz), all used peripherals reset, interrupts allowed, caches and MPU off, and a
running watchdog. It has the whole RAM. It confirms its place after it has exchanged valid blocks for 10 s.

The four lights of the keys tell the state of the loader: one after the other while it waits for an update, more of them with its
progress, and all blinking if the external flash does not answer.

## Messages of an update

They are the content of a 07 and its 87. The first byte `F5` tells them from all others.

| Command | Request                                      | Meaning                                                           |
| ------- | -------------------------------------------- | ----------------------------------------------------------------- |
| 01      | `F5 01`                                      | Hold: the loader stays for 10 s after the last request. The firmware only answers |
| 02      | `F5 02 B0 07`                                | Restart: the firmware restarts into the loader. The loader only answers |
| 03      | `F5 03`, length (4), CRC-32 (4), version (3) | Begin: choose a place, and erase it |
| 04      | `F5 04`, offset (4), data                    | Write 4 to 160 bytes, both a multiple of 4                        |
| 05      | `F5 05`, length (4), CRC-32 (4), version (3) | Finish: check the firmware and write its seal                     |
| 06      | `F5 06`                                      | Start: leave the loader at once                                   |

Each answer has the same form:

| Byte | Content                                                                                       |
| ---- | --------------------------------------------------------------------------------------------- |
| 0    | `F5`                                                                                          |
| 1    | Command plus 80                                                                               |
| 2    | Result: 0 done, 1 busy and to be asked again, 2 not valid or not possible now, 3 the flash failed |
| 3    | Version of these messages, 1                                                                  |
| 4    | 0 for the loader, 1 for the firmware                                                          |
| 5–7  | Version of the running firmware, in the loader that of the place that would start, else 0     |
| 8    | State of place 0: 0 empty or damaged, 1 not confirmed, 2 confirmed, 3 no start left           |
| 9    | State of place 1                                                                              |
| 10–11 | Progress of an erase in 1/1000, else 0                                                       |

- **Begin** takes a place that cannot start, else one that is not confirmed, else the one with the lower number. So a broken update leaves a
  firmware that works. It first erases the seal of the place and then all sectors that the firmware needs and that are not empty. It
  answers busy until all are erased. The same Begin again changes nothing.
- **Write** needs a Begin. Bytes that are there already count as done, so each Write can be repeated.
- **Finish** needs a Begin with the same values. It reads the firmware back. The seal comes last, so a firmware that is not whole has none.
  The same Finish again is done.
- After a Finish and a Start, or without a request for 10 s, the loader goes on with its start. Without a place that can start it stays.

## What a loader in a machine fixes

The pins, the blocks with version 1, the kinds 07 and 87, the two places with their seal, the address in the RAM, the state of the
chip at the start, and version 1 of the messages of an update.

## File

`display.update` has `ECDU`, the version (3 bytes), a zero, the length (4), the CRC-32/MPEG-2 (4) and the firmware.
