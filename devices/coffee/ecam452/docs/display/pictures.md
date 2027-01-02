# Pictures of the display

Pictures, films, large fonts and the program of the [surface](firmware.md#programs) are in the external flash at OCTOSPI1. The radio
module fetches them from the network and writes them through the power board and the display. The loader of the display never uses this
flash, and everything works without them, only plainly. `crates/pictures` has all types of this page, and `tools/pictures` makes the file.

## External flash

| What    | Value                                                                                                                                                             |
| ------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Type    | W25Q128FV, answer to `9F`: `EF 40 18`. The program uses no other one                                                                                              |
| Lines   | Clock mode 0. Commands on one line, reading with `EB` on four: 24 bits of address, the byte `FF`, 4 empty clocks                                                  |
| Before  | `66`, `99` and 30 µs: an interrupted write or another mode ends. Then the bit QE in the status register 2 is set if it is not                                     |
| Reading | As memory from `90000000` on                                                                                                                                      |
| Writing | Sector of 4096 bytes: erase `20`, 45 ms and at most 400 ms, then 16 times `02` with 256 bytes, 0.7 ms and at most 3 ms. The interface waits for the end by itself |
| Wear    | 100000 times for each sector                                                                                                                                      |

## Layout

The flash has 4096 sectors with 4096 bytes each. A part begins with a sector and takes whole ones.

| Sectors | Content                                   |
| ------- | ----------------------------------------- |
| 0 to 7  | Index                                     |
| 8 on    | Parts, in no order. `FF` behind their end |

The index has 32 bytes for its head and for each of up to 1023 entries, which are in the order of their numbers. All numbers are little
endian.

| Bytes of the head | Content                                                                           |
| ----------------- | --------------------------------------------------------------------------------- |
| 0–3               | CRC-32/MPEG-2 of all bytes behind it, up to the last entry                        |
| 4–7               | `OHP1`                                                                            |
| 8–10              | Version. The [starter](firmware.md#start) takes the surface only with its own one |
| 11                | 0                                                                                 |
| 12, 13            | Number of entries                                                                 |
| 14–31             | 0                                                                                 |

| Bytes of an entry | Content                                                                                                     |
| ----------------- | ----------------------------------------------------------------------------------------------------------- |
| 0, 1              | Number of the part: family in the highest 4 bits, place in the list of its names below                      |
| 2                 | [Format](#formats)                                                                                          |
| 3                 | 0                                                                                                           |
| 4–7               | Distance of its first byte from the begin of the flash                                                      |
| 8–11              | Length                                                                                                      |
| 12–15             | CRC-32/MPEG-2                                                                                               |
| 16–19             | Width and height of a picture in points of the display (2 each)                                             |
| 20, 21            | Pictures of a loop                                                                                          |
| 22, 23            | Colours of its table                                                                                        |
| 24–27             | Place on the display from the left and from the top, with a sign (2 each), 0 for a part without a fixed one |
| 28–31             | 0                                                                                                           |

The families are 0 program, 1 drinks with four sizes each, 2 films, 3 fonts, 4 keys, 5 small symbols, 6 discs with a symbol and 7 tables.
`crates/pictures/src/names.rs` has the names. A name never changes its place, and a new one comes at the end, so that an older program finds
what it knows.

## Formats

| Format | Content                                                                                                                                              |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0      | Colours with 4 bytes each: blue, green, red, alpha. Then a byte for each point                                                                       |
| 1      | The same with colours that are already multiplied with alpha                                                                                         |
| 2      | Alpha with 4 bits for a point, the first one in the low bits. A line begins with a new byte                                                          |
| 3      | Alpha with a byte for a point                                                                                                                        |
| 4      | Depth with a byte for a point: `(depth + 38) * 3`, a unit is 0.33 cm, 255 is empty                                                                   |
| 5      | Font: number of characters (2), height of a line (2), then 12 bytes for each character in the order of their codes, then their masks in the format 2 |
| 6      | Program of the surface for `240C0000`, with its table of vectors first                                                                               |
| 7      | Table. Its name tells what the bytes mean                                                                                                            |

- **Turned:** a line of the memory is a column of the display from the top down, and the first line is the rightmost column. So the DMA2D
  copies a picture without turning it.
- **Loops:** the pictures of a loop follow each other without a gap, each as long as the others.
- **Not packed:** everything is read from the flash as it is. So no page waits for an unpacked picture, and none needs room in the RAM.
- **Fixed places:** the vessels of the films with their contents, surfaces and levels, the order of the scale, the height of the ice and the
  parts of the machine have their place in the index, from the left and from the top of the display. All others have 0.
- **Brew unit:** the parts `b_...` have no depth, as their order is always the same. Their place is that of a unit at home, and the firmware
  moves them by 1.72 points for each mm upwards. The parts behind another one end where that one covers them. `b_bed` is loose and then
  pressed coffee, without what the front of the chamber covers.
- **Bowl:** below its surface it has the picture `bowl_low` with little water, `bowl_full` with much, and both between them.
- **Rings:** in the format 2, where 0 to 6 are black, 7 is clear and 8 to 14 are white, the stronger the farther from 7. They fill their
  picture to its edges and are scaled to the level.
- **Character:** code (2), width, height, left, top, advance (1 each), 0, distance of its mask behind the table (4).

### Keys

A key is never scaled. It is made of the four corners of its picture, each up to the middle of the key, so the picture has the largest size
and looks the same in all columns and lines around its middle. Its place in the index is that of its upper left point from the upper left
corner of the key: below 0 for a shadow around it.

| Name                         | Largest key | Content                                                                                           |
| ---------------------------- | ----------- | ------------------------------------------------------------------------------------------------- |
| `stop`                       | 464 x 60    | Pill of black metal. Its red light has its middle 32 points from the left                         |
| `start`, `done`              | 464 x 60    | Pill of copper                                                                                    |
| `side`                       | 464 x 60    | Pill of black metal                                                                               |
| `round`                      | 60 x 60     | Disc of black metal                                                                               |
| `round-small`                | 44 x 44     | The same for the head of a page                                                                   |
| `choice`                     | 464 x 56    | Groove for a choice                                                                               |
| `choice-chosen`              | 464 x 50    | Copper in the groove, 3 points smaller at each side                                               |
| `slider`                     | 464 x 8     | Groove of a slider and of a bar                                                                   |
| `slider-light`               | 464 x 8     | Line of light in this groove. Its window begins at the left and has the share as its width        |
| `knob`                       | 28 x 28     | Copper knob of a slider                                                                           |
| `switch-off`, `switch-on`    | 72 x 40     | Switch                                                                                            |
| `tile`, `tile-active`        | 464 x 200   | Tile, also a cap of the keyboard and a notice, and one with a line of light at its edge           |
| `badge`                      | 120 x 28    | Copper for one short word                                                                         |
| `ring`                       | 180 x 180   | Line of light in the groove of a large disc, whose middle is at 358, 160 on the page of an update |
| `ring-order`                 | The same    | Format 3: when a point of the ring is lit, from 1 at the top clockwise to 250, 255 beside it      |
| `gauge`                      | 110 x 110   | Disc of black metal with a groove for a ring. A disc of the family 6 lies on it                   |
| `gauge-light`, `gauge-order` | 100 x 100   | The same as `ring` and `ring-order` for its groove                                                |

A disc of the family 6 is 84 points wide. `module`, `board`, `display` and `pictures` have 160, and the groove for the ring is around them
in the same picture. The symbols of the family 5 are 28 points wide, `star-small` 16.

### Vessels

The table `vessels` has 430 bytes for each vessel, in the order `esp`, `cap` with the surfaces `cam`, `tall`, `cof`, `togo`, `water`, `fw`,
`cold`, `bowl`. Numbers without a unit are 1/16 of a point of the display with 2 bytes.

| Bytes  | Content                                                                                                          |
| ------ | ---------------------------------------------------------------------------------------------------------------- |
| 0–7    | Edge of the vessel: middle from the left and from the top, half of its width and of its height                   |
| 8–19   | Places where the first and the second stream of coffee and one of milk land, each from the middle of the surface |
| 20–39  | Number of the surfaces, then for each of 9 the share of the volume in 1/1024, 1024 for one that is not there     |
| 40–429 | For the shares 0 to 64 of 64: middle of the surface from the top, half of its width and of its height            |

## Room

| Content                            | Sectors of 4096 bytes |
| ---------------------------------- | --------------------: |
| Films, 282 parts                   | 2317                  |
| Drinks, 41 in four sizes           | 1312                  |
| Keys, symbols, fonts and the table | 368                   |
| Index                              | 8                     |
| Surface, at most                   | 64                    |
| Left                               | 27                    |

## Parts

`pictures/parts` has the finished parts, a PNG for each, or its bytes for a font and a table. The PNG is upright, its loops are below each
other, and its text `part` has the kind, the number of pictures and the place. The [scripts](../../pictures/README.md) beside it make them.
The tool makes the file from them and the program of the surface:

```sh
cargo make pictures-ota 1.0.1 <folder>
```

The display uses only pictures of its own version. If the folder has a file already, its parts keep their places, so that the radio module
sends less. `cargo make release 1.0.1 <folder>` builds the files of the power board and the display, too. The steps of the command are:

```sh
cargo display-surface --locked -Zunstable-options --artifact-dir <folder>
cargo run --locked --release --manifest-path tools/pictures/Cargo.toml -- \
    <pictures.update> <version> --surface <folder>/ecam452-surface --last <last.update>
```

It checks the file by unpacking it, and names the parts that are missing.

## File

The file is made for reading in pieces, so the radio module needs no room for it. It is beside the other files of a release:

| Bytes      | Content                                                                                                                           |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------- |
| 0–3        | `ECPU`                                                                                                                            |
| 4–6, 7     | Version, 0                                                                                                                        |
| 8, 9       | Number of sectors n, from the sector 0 on                                                                                         |
| 10, 11     | 0                                                                                                                                 |
| 12–15      | CRC-32/MPEG-2 of the table with its last line                                                                                     |
| 16 on      | Table with 8 bytes for each sector: CRC-32/MPEG-2 of its content (4), distance of its packed bytes from the begin of the file (4) |
| 16 + 8 × n | The same 8 bytes with the CRC-32 0 and the length of the file                                                                     |
| behind it  | Packed sectors in their order                                                                                                     |

Each sector is a block of LZ4 of its own. One that gets longer by it is there as it is, with 4096 bytes. The tool gets the index of the last
file and leaves each part whose length has not grown at its place, so that only sectors with another content differ.

## Installation

1. The radio module reads the table and asks the display for the [check values](module.md#pictures) of its sectors.
2. It fetches and sends only sectors that differ, **the sectors 7 to 0 as the last ones, in this order**.
3. The display erases the sector 0 before it writes the first other one. From then on it has no pictures and draws plainly.
4. The sector 0 makes the index whole. The display checks it and restarts in the next standby with the new surface.

| Event                                   | Effect                                                                                                                                                         |
| --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Supply, network or a board is lost      | The index is not whole, so the pages stay plain. The next installation goes on with the sectors that differ                                                    |
| A sector is damaged on its way          | Its check value is wrong. It is not written and comes again                                                                                                    |
| A sector does not keep its bytes        | The display reads it back and tries twice. Then the installation ends with a fault                                                                             |
| A part gets damaged later               | Its check value is wrong. Only this part is drawn plainly. "Repair Display Pictures" in Home Assistant finds and writes the sector, also with the same version |
| The surface is damaged or does not work | The firmware runs instead, see [Start](firmware.md#start)                                                                                                      |

A drink can be made during the installation. All of it is about 6.9 MB.
