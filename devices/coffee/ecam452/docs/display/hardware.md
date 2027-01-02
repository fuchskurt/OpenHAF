# Display board

The board with the display and the touch panel, the control board of this documentation. It has its own
[loader and firmware](update.md), as the original firmware does not work with the power board of this one. Everything here holds
for this board as it leaves the factory.

> **Danger**
> The flat cable connects the board with the power board, which is not isolated from the mains. Never plug in while a probe is connected
> or the board is open.

## Parts

| Part           | Type                                                                                                                                                                                                                                         |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Processor      | STM32H7B0VBT6, LQFP100, 128 KB flash, 1 MB AXI SRAM, 16 MHz crystal at PH0 and PH1                                                                                                                                                           |
| External flash | 16 MB, 3.3 V, SOIC-8 with 208 mil. The factory has an S25FL128L. A W25Q128FV works, but the boot program of the factory cannot start from it. Only the W25Q128FV takes the [pictures](pictures.md)                                           |
| Display        | 480 x 320 in landscape, RGB565, scanned as 320 x 480 by the LTDC. The point x, y is at the place (479 - x) * 320 + y of the picture. The controller takes the commands of an ST7796S. Without its inversion (0x21) the picture is a negative |
| Touch          | maXTouch with the family A6 and the variant 06, I2C address 0x4A                                                                                                                                                                             |

With 3.3 V everything but the backlight works. It needs another supply, whose voltage and contact are not known.

## Pins

| Pin                             | Use                                                                                                             |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| PA4, PC6, PE13, PE14            | LTDC: VSYNC, HSYNC, DE, clock. AF14                                                                             |
| PB0, PA11, PC0, PB1, PE15       | LTDC: R3 to R7. AF14, PB0 and PB1 AF9                                                                           |
| PA6, PE11, PB10, PB11, PC7, PD3 | LTDC: G2 to G7. AF14                                                                                            |
| PD10, PE12, PA3, PB8, PB9       | LTDC: B3 to B7. AF14                                                                                            |
| PD0, PC10, PC11, PD7            | Registers of the display: chip select, clock, data in, data out. 9 bits, the first one is 0 for a command       |
| PA1                             | Reset of the display, active low                                                                                |
| PB5                             | Backlight, on with a high level                                                                                 |
| PB6, PB2, PD11, PD12, PE2, PD13 | OCTOSPI1: chip select (AF10), clock, IO0 to IO3 (AF9)                                                           |
| PB13, PB14, PB15                | SPI2 to the power board: clock, its answers, requests. The display is the master, mode 3, without a chip select |
| PA8, PC9                        | Touch: SCL and SDA                                                                                              |
| PE1                             | Touch: low while a message waits                                                                                |
| PA5                             | Buzzer, TIM2 channel 1, 4 kHz                                                                                   |
| PE4, PE5, PE6, PC13             | LEDs of the touch keys to go, cold, hot and favourites, on with a high level                                    |
| PC12, PB12                      | UART5: TX and RX of the service port                                                                            |
| PE3                             | Speed of the service port, low for 115200 baud, else 921600                                                     |
| PA13, PA14                      | SWDIO, SWCLK                                                                                                    |

## Touch panel

- An address has two bytes, the low one first. A message is read only while PE1 is low, and reading it takes it away.
- Object T100 reports the fingers in landscape: x from 0 to 479, y from 0 to 319, and 0, 0 at the top left.
- Object T15 reports an array of 2 x 4 fields for the four touch keys with report 3: bit 7 of the state while one is touched, then a byte
  with a bit for each field. Each key has two of them: to go 0x10 and 0x40, favourites 0x20 and 0x80, cold 0x01 and 0x04, hot
  0x02 and 0x08. A touch of one key can report either of its fields or both.
- The configuration is in the touch controller. Never write to it without a copy. Bit 3 of the state of T6
  tells that it is damaged.

## Flash of the processor

- The read protection is off. The boot program of the factory is at 0x08000000, and the recipes, profiles and counters of the display are
  from 0x08010000 on. The first 64 KB are write protected, and this boot program protects them again at each start.
- The [installation](update.md#installation) of the loader of this firmware erases all of it, protects the first 32 KB and takes the
  protection of the rest away.
