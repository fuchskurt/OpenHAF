# Radio module and display

The firmware of the display board and the radio module talk through the [kinds 07 and 87](update.md#kinds). The power board passes them
without a look. Only the radio module asks. `crates/talk` has the types.

The first byte of a content tells whom it is for:

| Byte | For                                                                                                                                               |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| `F5` | [Update](update.md#messages-of-an-update) of the firmware. Loader and firmware answer. It never changes                                           |
| `F6` | The firmware and the surface, this page. The loader gives no answer, and neither does a firmware up to 0.3.0: the outcome of the power board is 3 |

An update goes first: while one runs, the radio module sends no `F6`. After three requests without an answer it asks again after 60 s, or
after 5 s if the display has answered since the start of the radio module. A restart of a board lets it ask at once.

## Requests

Numbers are little endian. Each request has the same effect when it comes twice.

| Command | Request                                                                                        | Meaning                                              |
| ------- | ---------------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| 01      | `F6 01`, press (1), connected (1), minutes since midnight (2), weekday (1), day (1), month (1) | [Look](#look)                                        |
| 02      | `F6 02`, place (1), [tile](#tiles)                                                             | What a tile shows                                    |
| 03      | `F6 03`, four [entries](#news) (8 each)                                                        | Versions and updates                                 |
| 04      | `F6 04`, first sector (2), count (1)                                                           | Get the check values of 1 to 42 sectors              |
| 05      | `F6 05`, sector (2), distance (2), 1 to 174 bytes                                              | Keep a part of a packed sector                       |
| 06      | `F6 06`, sector (2), length (2), CRC-32 (4)                                                    | Unpack the sector, check and write it                |
| 07      | `F6 07`                                                                                        | Restart in the next standby, to use the new pictures |

| Byte of an answer | Content                                                                                                                        |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| 0                 | `F6`                                                                                                                           |
| 1                 | Command plus 80                                                                                                                |
| 2                 | Result: 0 done, 1 busy and to be asked again, 2 not valid or not possible now, 3 the external flash is not there or has failed |
| 3                 | Version of these messages, 1                                                                                                   |
| 4 on              | Only for the commands 01 and 04                                                                                                |

## Look

The radio module sends a Look every 2 s, and every 0.2 s while the tiles are on the display or the last answer had a press.

- **Press:** number of the last press that the radio module has done, or 0 after its start.
- **Connected:** 1 while Home Assistant is connected, else 0. Without it the display shows no tiles.
- **Time:** in the time zone of the user, Monday is the weekday 0. Minutes of `FFFF` stand for an unknown time, and the display shows none.
  Between two Looks it counts on by itself for at most 10 minutes.

| Byte of the answer | Content                                                                                                            |
| ------------------ | ------------------------------------------------------------------------------------------------------------------ |
| 4                  | Program: 0 surface with 272 MHz, 1 surface with 64 MHz, 2 firmware                                                 |
| 5                  | Bit 0: the tiles are on the display. Bit 1: the pictures are whole. Bit 2: 272 MHz need the plug to be pulled once |
| 6–8                | Version of the pictures, 0 without whole ones                                                                      |
| 9                  | Number of the oldest press that the radio module has not taken, 1 to 255 and then 1 again, 0 for none              |
| 10                 | Place of its tile                                                                                                  |

The display repeats a press until a Look has its number. The radio module does each number once. A press that nobody has taken within 5 s is
forgotten and shown as failed with all later ones, so that no lamp turns on much later. Each tile has at most one press that waits, and
all together have six. One more has failed at once.

## Tiles

The user chooses them in Home Assistant: the radio module has a text for each of the 18 places, which takes the name of an entity such as
`light.kitchen`. It keeps them in its flash and asks Home Assistant for their states, so no new firmware is needed.

| Bytes | Content of a tile                                                                                                                                                                                                                                                                                    |
| ----- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0     | Touch: 0 does nothing, 1 switches, 2 switches after a question                                                                                                                                                                                                                                       |
| 1     | Bit 0: it is on. Bit 1: the state is not the newest one                                                                                                                                                                                                                                              |
| 2     | Symbol: 0 lamp, 1 socket, 2 window, 3 door, 4 temperature, 5 humidity, 6 washing machine, 7 scene, 8 blind, 9 fan, 10 energy, 11 person, 12 motion, 13 others, 14 sun, 15 sun and clouds, 16 clouds, 17 rain, 18 snow or hail, 19 fog or wind, 20 thunderstorm. An unknown number is shown as others |
| 3 on  | Name, value and unit, each with its length (1) in front: at most 24, 16 and 8 bytes of UTF-8 without control characters                                                                                                                                                                              |

- A tile without these bytes is an empty place. After each restart of the display, which the number of the press and the program tell, all
  18 come again, and later each one that changes.
- **Places:** 0 to 2 are below the large time, 3 to 8 are the second page, row by row, 9 to 14 the third and 15 to 17 the last one. Firmware
  up to 0.4.3 has the places 0 to 5 and answers the others with the result 2, which the radio module takes as told. A radio module with six
  places never sends the others.
- **Switch:** switch, light, scene, script and cover. **Only shown:** sensor and binary sensor. Locks and alarm systems are refused.
- **Question:** a `?` behind the name lets the display ask first. A cover that is a door, a garage or a gate always asks.
- **Symbol:** it follows the icon of the entity in Home Assistant, then its device class, then its kind.
- **Words and numbers:** the word for on and off comes from the display if the value is `on` or `off`, in its language. The radio module has
  the words for a cover, for windows, doors and other device classes of a binary sensor, and for scenes and scripts. It gives a number at
  most two decimals below 10 and one above, with the sign of the language. All other texts are shown as they come.
- A scene or a script that was never used has no state in Home Assistant, and can be started all the same.
- The permission for remote control of the machine has nothing to do with the tiles. Home Assistant has to allow actions of this device.

## News

An entry for the radio module, the power board, the display board and the pictures, in this order. They come after the first answer of the
display, after each change, and once for each percent.

| Byte | Content of an entry                                                                      |
| ---- | ---------------------------------------------------------------------------------------- |
| 0    | 0 nothing, 1 a newer version waits, 2 the update begins now, 3 it runs, 4 done, 5 failed |
| 1    | Progress in percent for 3, else 0                                                        |
| 2–4  | Version that runs, 0 if it is not known                                                  |
| 5–7  | Version that the radio module offers, 0 for none                                         |

Before the radio module restarts a board for its update it sends a 2 and waits for the answer, at most 1 s. Without an answer the update
begins all the same. After 2 the power board or the radio module may be silent for 2 minutes until the display tells a fault.

## Pictures

- **Check values:** the answer to 04 has the CRC-32/MPEG-2 of each sector (4 each), read from the flash.
- **Parts:** a part follows the last one without a gap. Another sector, or the distance 0, begins anew. Another order has the result 2.
- **Write:** 06 checks the packed length and the CRC-32 of the unpacked content. Its result is 1 while this or another sector is being
  written, 0 once the sector is in the flash, and 2 if its bytes have to come again. A sector that has this content already is done at once.
- While one sector is being written the parts of the next one can come.
- The result 3 ends an installation. So does another program, which a Look tells: the next 04 begins it again.
