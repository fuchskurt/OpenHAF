# Link and updates of the display board

The display board and the power board exchange blocks of a fixed length. The loader of the display board uses the same blocks, so that the
radio module can install a firmware on the display board through the power board. Only a [probe](#installation) changes this loader.

## Blocks

The display board is the master of the SPI: mode 3, 2 MHz, no chip select, highest bit first. Each exchange has 192 bytes in both
directions at the same time:

| Byte    | Content                                                                                                    |
| ------- | ---------------------------------------------------------------------------------------------------------- |
| 0       | `E5`                                                                                                       |
| 1       | Version of the blocks, 1                                                                                   |
| 2       | Flags of the display board: bit 0 while somebody touches it, bit 1 for its loader. The power board sends 0 |
| 3       | Kind, 0 for none                                                                                           |
| 4       | Tag: number of a request, which its answer repeats                                                         |
| 5       | Length of the content, 0 to 180                                                                            |
| 6–185   | Content, zeros behind it                                                                                   |
| 186–187 | 0                                                                                                          |
| 188–191 | CRC-32/MPEG-2 of the bytes before, lowest byte first                                                       |

- The display board begins an exchange every 10 ms, and every 4 ms while an update runs. It pauses for at least 2 ms after each one.
- The first exchange after a start comes after 30 ms.
- A damaged block is ignored. The display board pauses for 30 ms after one. The power board starts anew 10 to 15 ms after the last clock of
  an exchange that has begun and stands still, so both are in step again.
- The power board starts the next exchange in the interrupt at the end of a block. An answer that is not ready by the next clock comes one
  exchange later.
- Without an exchange the power board renews its block every 15 ms.
- An answer comes in one of the next exchanges. A request without an answer is repeated with the same tag.
- A display board without a valid block for 500 ms counts as absent. Blocks with the flag of the loader do not count: nothing starts, a
  running program ends after 2.5 s, and the machine is in standby after 10 s. A 07 still passes.
- The power board ignores the requests of the loader and its flag of a touch. The loader only answers.

## Kinds

The display board has the [requests](../protocol.md#requests) of the radio module, and an answer has the kind plus 80. The kinds 07 and 87
pass the power board without a look at their content:

| Kind | Direction               | Content                                                                                                 |
| ---- | ----------------------- | ------------------------------------------------------------------------------------------------------- |
| 07   | Radio module to display | At most 180 bytes. One at a time                                                                        |
| 87   | Display to radio module | At most 179 bytes. The power board adds the outcome in front, 0 for an answer and 3 for none within 1 s |

- The power board gives each 07 a tag of its own, and the 87 has to have the same. The radio module gets the tag of its request.
- A 07 has every second block until its 87 is there or 1 s is over. In between are the other messages of the
  [power board](../protocol.md#display-board), so a display board that always asks still gets it.
- The display board answers each 07 that it gets, also one with the tag of the last. A 07 can come twice, so each of them has the same
  effect when it is done again.
- An 87 with another tag, or with more than 179 bytes, is ignored.
- While a 07 waits, the radio module gets the outcome 2 for another one.

## Flash

Loader and firmware are in the flash of the processor. The external flash has the [pictures](pictures.md) of the firmware, and
the loader never touches it.

| Address                  | Content                                                                                |
| ------------------------ | -------------------------------------------------------------------------------------- |
| 0x08000000 to 0x08007FFF | Loader. The option bytes protect these four sectors, 0 to 3                            |
| 0x08008000 to 0x0801FFEF | Firmware, at most 98288 bytes. The sectors 4 to 15 must have no protection             |
| 0x0801FFF0 to 0x0801FFFF | Seal: length and CRC-32/MPEG-2 of the firmware (4 each), version (3), 0, `4F 48 44 31` |

The seal is one word of the flash. It is erased first and written last, so a firmware that is not whole has none. A firmware is whole if
its seal has the mark, its length is 0x400 to 98288 and a multiple of 16, its CRC-32 is right, its stack pointer is a multiple of 8 from
0x20000008 to 0x20020000 or from 0x24000008 to 0x24100000, and its reset vector is odd and in the firmware behind its first 8 bytes. All
numbers are little endian.

The flash is written by words of 16 bytes with a check value each. A word that lost its supply while it was written can have a wrong one. A
firmware or a seal with such a word is not whole.

## Start

1. The loader starts the watchdog with about 4 s and looks at the firmware.
2. It exchanges blocks. 500 ms after the first valid block of the power board, or 15 s after its start without one, it starts a whole
   firmware. A Hold, Begin, Write or Finish before that keeps it.
3. Without a whole firmware it waits for an update.

After the supply comes on, the first valid block comes only after the 4 s of the [loader of the power board](../update.md#start) and the
read of its EEPROM. No firmware of the power board may need more than 15 s for it, or a firmware of the display board that does not answer
can no longer be replaced.

The lights of all four keys blink together as long as there is no whole firmware. While one is written, each light stands for a
quarter of it, from left to right: it blinks while this quarter comes in, and is on afterwards. Without a request for 10 s all blink
again. They stay off at a usual start. Nothing else shows the state of the loader. Backlight, buzzer and display are off.

The firmware starts with the clocks of a reset (HSI, 64 MHz), all used peripherals reset, interrupts allowed, caches and MPU off, and a
running watchdog. The loader writes nothing to the supply of the core (`PWR_CR3`) and leaves the cause of the reset in `RCC_RSR`.

## Messages of an update

They are the content of a 07 and its 87. The first byte `F5` tells them from all others.

| Command | Request                                      | Meaning                                                                           |
| ------- | -------------------------------------------- | --------------------------------------------------------------------------------- |
| 01      | `F5 01`                                      | Hold: the loader stays for 10 s after the last request. The firmware only answers |
| 02      | `F5 02 B0 07`                                | Restart: the firmware restarts into the loader. The loader only answers           |
| 03      | `F5 03`, length (4), CRC-32 (4), version (3) | Begin: erase the whole room of the firmware, the seal first                       |
| 04      | `F5 04`, offset (4), data                    | Write 16 to 160 bytes, both a multiple of 16                                      |
| 05      | `F5 05`, length (4), CRC-32 (4), version (3) | Finish: check the firmware and write its seal                                     |
| 06      | `F5 06`                                      | Start: leave the loader at once                                                   |

Each answer has the same form:

| Byte | Content                                                                                           |
| ---- | ------------------------------------------------------------------------------------------------- |
| 0    | `F5`                                                                                              |
| 1    | Command plus 80                                                                                   |
| 2    | Result: 0 done, 1 busy and to be asked again, 2 not valid or not possible now, 3 the flash failed |
| 3    | Version of these messages, 1                                                                      |
| 4    | 0 for the loader, 1 for the firmware                                                              |
| 5–7  | Version of the firmware, 0 without a whole one                                                    |
| 8    | 2 with a whole firmware, else 0                                                                   |
| 9–11 | 0, reserved                                                                                       |

- **Begin** erases one sector between two exchanges and answers busy until all twelve are erased. The same Begin again changes nothing as
  long as the flash has not failed.
- **Write** needs a Begin and its erase. Bytes that are there already count as done, so each Write can be repeated. No word is written
  twice, and none after the seal: other bytes there have the result 3.
- **Finish** needs a Begin with the same values. The same Finish again is done. If the firmware is not whole, its result is 2, and the
  missing parts can follow.
- After the result 3 the update has ended, and the next Begin erases again. A Begin after a restart of the loader erases, too.
- **Start** needs a whole firmware. The loader stays for 50 ms more, so that the answer arrives.
- Without a Hold, Begin, Write or Finish for 10 s the loader starts a whole firmware.
- The firmware answers Hold and Start with done, Restart with done and a restart 50 ms later, and all others with not possible.

A firmware that crashes comes back to the loader, whose 500 ms a repeated Hold meets.

## What a loader in a machine fixes

The pins PB13 to PB15, the blocks with version 1, the kinds 07 and 87, the place of the firmware with its seal, the state of the chip at the
start, and version 1 of the messages of an update.

No firmware may change the option bytes: a protection of the sectors 4 to 15 or another boot address ends all updates.

## Installation

```sh
cargo make display-flash
```

This builds the loader and a program that `probe-rs` starts in the RAM of the display board. It erases the whole flash, writes the loader
and tells each step, see [its description](../../boards/display/install/README.md). The factory protects the sectors 0 to 7. The program
leaves only the protection of the sectors 0 to 3, as the loader cannot change the option bytes. Afterwards pull the probe off and turn the
supply off and on: the lights of the four keys blink.

> **Warning**
> The boot program, the recipes and the counters of the factory are gone then. Before the display board is closed for good, check with the
> supply turned off and on that the loader takes an update, starts it, and takes another one.

## File

```sh
cargo make display-ota 1.0.1
```

This sets the version, builds the firmware and writes `display.update` into the component for ESPHome, if its repository is beside this one
as `ecam452-esphome`, and otherwise into this folder. Without a version it keeps the present one. The file has `ECDU`, the version (3
bytes), a zero, the length (4), the CRC-32/MPEG-2 (4) and the firmware, filled up with `FF` to a multiple of 16 bytes.

## What can go wrong

| Event                                 | Effect                                                                                 |
| ------------------------------------- | -------------------------------------------------------------------------------------- |
| Supply is lost during an update       | The loader waits. Install the firmware again                                           |
| Module, power board or cable is lost  | The same once they are back                                                            |
| Firmware crashes                      | It starts again each time. Install another one: the loader takes it between two starts |
| Firmware runs, but does not answer    | Start the installation, then pull the plug and put it in again. It goes on by itself   |
| WLAN is off, or the settings are lost | Updates go on working, as the port of the radio module is always open                  |
| Firmware of another board             | The loader refuses it at its Finish, as its first words do not start this chip         |
