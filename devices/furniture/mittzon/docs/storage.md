# Records in the flash

The last three pages of 2 KiB hold one journal, from 0x1E800 to 0x1FFFF, outside of the firmware. An [installation by a probe](flashing.md)
with `cargo make flash` or `cargo make restore` erases them, `cargo make flash-keep` keeps them.

A record has 144 bytes, and a page has 14 of them:

| Bytes      | Contents                                                             |
| ---------- | -------------------------------------------------------------------- |
| 0 to 23    | Position and counts                                                  |
| 24 to 41   | Settings                                                             |
| 42 to 125  | What the desk has learned                                            |
| 126, 127   | Not used                                                             |
| 128 to 135 | Sequence number and the CRC-32 of all before it                      |
| 136 to 143 | Mark: erased while the position counts, 0 after a movement has begun |

All is little endian. The valid record with the highest number counts. A record is never overwritten, and a page is erased only when the
next one is needed, so the last record outlasts a loss of the supply at any moment. The mark is written once, in a double word of its own.

An [update](update.md) keeps all three pages, and the next firmware reads the records of the last one. Only the settings have a version, and
settings of another version give way to the defaults. Position, counts and what the desk has learned have none: a record with a valid
checksum counts, whatever firmware wrote it. A firmware with another layout of them must make the records of the other layout fail its
check, in both directions, so that the desk searches for its reference and learns again.

## Position and counts

| Bytes    | Contents                                                                |
| -------- | ----------------------------------------------------------------------- |
| 0 to 3   | Position of leg 1 and 2 in steps above the reference, -32768 if unknown |
| 4 to 9   | Obstacles, faults and searches for the reference                        |
| 10, 11   | Seconds of the motors in the last 5 minutes, and in the 5 before        |
| 12 to 14 | Movements                                                               |
| 15       | Seconds of the motors 10 to 15 minutes ago                              |
| 16 to 19 | Way in mm                                                               |
| 20 to 22 | Seconds of the motors                                                   |
| 23       | Seconds of the motors 15 to 20 minutes ago                              |

Before a movement the desk marks the last record, which costs 8 bytes. When both legs have not moved for 0.1 s, it writes a record with
their positions. A supply that is lost in between leaves a desk that knows that it does not know its height. At the start a position counts
only if it is within the travel and both legs are at most 20 mm apart.

The seconds of the last 20 minutes move on by a new record at rest. The desk does not know how long it was without a supply, so that time
does not count. The seconds of a movement that a restart interrupts are lost.

## Settings

| Bytes   | Contents                                                             |
| ------- | -------------------------------------------------------------------- |
| 0       | Version, 1                                                           |
| 1       | Lock                                                                 |
| 2       | Sensitivity, 1 to 3                                                  |
| 3       | Speed in percent                                                     |
| 4 to 7  | Lowest and highest height in 0.1 mm, 65535 for the end of the travel |
| 8 to 15 | Presets in 0.1 mm, 65535 for none                                    |
| 16      | Highest speed downwards in percent, 0 for no other one               |

## What the desk has learned

Each value first for the way down and then for the way up, for leg 1 and then for leg 2.

| Bytes    | Contents                                                                                                                                                                                                                                                  |
| -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0 to 43  | Free starts, 22 bytes for each direction: highest speed in steps per second, 0 for none, duties of 4000 that have moved the legs, obstacle sensors at rest, and for each leg the highest current and most of its sensor above and below its value at rest |
| 44 to 67 | For each leg: duty of 4000 for its load, duty for 256 steps per second, free ways                                                                                                                                                                         |
| 68 to 75 | Free ways and the highest loss of speed at the start                                                                                                                                                                                                      |
| 76 to 83 | Steps that each leg runs on more than usual                                                                                                                                                                                                               |

The desk writes them at rest with the position. An obstacle in a start clears the free start of its direction.
