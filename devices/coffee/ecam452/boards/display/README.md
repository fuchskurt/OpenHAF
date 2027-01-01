# ecam452-display

Firmware for the display board. Its [loader](../display-loader/README.md) starts it in the flash of the processor.
[docs/display-firmware.md](../../docs/display-firmware.md) has its tasks, memory and pages, and [docs/display.md](../../docs/display.md) the
pins. [crates/screen](../../crates/screen/README.md) makes the pages.

| Module          | Contents                                                              |
| --------------- | --------------------------------------------------------------------- |
| `board/memory`  | Places of both pictures, the blocks and the masks in the AXI SRAM     |
| `board/painter` | DMA2D, which draws the shapes of a page                               |
| `board/panel`   | Registers of the display, and the LTDC                                |
| `board/touch`   | Touch controller at I2C3                                              |
| `board/link`    | SPI2 to the power board                                               |
| `board/lamps`   | Backlight, lights of the keys and buzzer                              |
| `tasks`         | One task for each of them, and the supervisor                         |

The firmware has room for 98288 bytes.
