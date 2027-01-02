# ecam452-display

Programs of the display board, which its [starter](../start/README.md) brings into the RAM: the firmware, and with the feature
`surface` the one with pictures. [docs/display/firmware.md](../../../docs/display/firmware.md) has their tasks, memory and pages, and
[docs/display/hardware.md](../../../docs/display/hardware.md) the pins. [crates/screen](../../../crates/screen/README.md) makes the pages.

| Module           | Contents                                                                                   |
| ---------------- | ------------------------------------------------------------------------------------------ |
| `board/areas`    | Areas of the MPU and the caches                                                            |
| `board/clocks`   | 64 MHz, and 272 MHz for the surface                                                        |
| `board/flash`    | Erasing and writing of the external flash                                                  |
| `board/heat`     | Temperature of the chip                                                                    |
| `board/lamps`    | Backlight, lights of the keys, and the buzzer of the firmware                              |
| `board/link`     | SPI2 to the power board                                                                    |
| `board/memory`   | Places of both pictures, the strips, the blocks, the masks, and the tables for the drawing |
| `board/painter`  | Drawing of a page: `plain` with the DMA2D alone, `rich` in strips, and only what changed   |
| `board/panel`    | Registers of the display, the LTDC and its clock                                           |
| `board/shelf`    | External flash: `bare` only for commands, `open` also as memory with the pictures          |
| `board/tones`    | Buzzer of the surface, whose tones begin and end softly                                    |
| `board/touch`    | Touch controller at I2C3                                                                   |
| `board/transfer` | Registers of the DMA2D for the surface                                                     |
| `board/unit`     | Transfers of the DMA2D                                                                     |
| `logic`          | Tables of a tone, with tests on the host                                                   |
| `tasks`          | One task for each of them, and the supervisor                                              |

Each program has room for 262144 bytes:

```sh
cargo display-binary target/display.update  # starter with the packed firmware, for the radio module
cargo display-surface                       # surface, which tools/pictures puts into the file of the pictures
```
