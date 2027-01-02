# Flashing

A probe writes the loader and the first firmware. Later ones come by the [remote control](update.md).

> **Danger**
> Unplug the controller before a probe touches it, and supply it at the bench with 3.3 V from an isolated supply. Disconnect the motors for
> the first start.
>
> Never supply a chip with an empty flash while the motors are connected. It starts the bootloader of its ROM, which uses PB14 as an output
> of SPI2 and pulls it to 3.3 V, measured at the board. That is the enable line up, and the released PWM lines turn both motors on.
>
> A chip whose flash was empty when its supply came starts this bootloader also after a reset with a written flash, until `EMPTY` (bit 16 of
> `FLASH_ACR`, 0x40022000) is cleared or its supply was off. The tasks below clear it. `probe-rs download` and `probe-rs reset` do not:
> write the flash only with the tasks.

Connect SWDIO (PA13), SWCLK (PA14), ground and the voltage reference of the probe. Check the type label `JCB36NE2A4-230`
and the marking STM32G070CB. Never flash a controller with another type.

## Backup

The installation replaces the original firmware. `cargo make flash` makes no backup. Read it twice before and compare both files:

```sh
probe-rs read --chip STM32G070CBTx --format binary --output original-flash.bin b8 0x08000000 131072
```

If the chip does not answer because the original firmware sleeps, use OpenOCD, whose `reset halt` works without `NRST`:

```sh
openocd -f interface/stlink.cfg -f target/stm32g0x.cfg -c init -c "reset halt" -c "dump_image original-flash.bin 0x08000000 0x20000" -c shutdown
```

A chip with read protection refuses this. Removing the protection erases the flash, and the original firmware is then lost.

## Installation

> **Warning**
> The installation erases the whole flash: the firmware that is there, the position of the desk, its presets and its settings.

Install the tools once:

```sh
cargo install --locked flip-link cargo-make
```

Connect one ST-Link or CMSIS-DAP probe. `NRST` is not needed. If the chip does not answer, switch its supply off and
on and repeat the command at once. Then:

```sh
cargo make check-flash
cargo make flash
```

| Task                        | Effect                                                                                                                                                             |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `cargo make check-flash`    | Builds and checks loader and firmware without a probe                                                                                                              |
| `cargo make flash`          | Builds both, erases the flash, writes, verifies, protects the pages of the loader against a write and starts them                                                  |
| `cargo make flash-keep`     | Builds both, erases, writes and verifies the pages of the firmware, and those of the loader if it is another one, protects the pages of the loader and starts them |
| `cargo make restore <file>` | Erases the flash, writes a backup of the whole flash, verifies and starts it, without a protected page                                                             |
| `cargo make flash-status`   | Halts the chip, and tells its read protection, `FLASH_OPTR`, protected pages and whether it is empty                                                               |

`cargo make flash-keep` keeps the last three pages with position, presets, settings and all that the desk has learned. Records of a firmware
with another layout do not count. It refuses a chip with read protection. It neither erases nor writes the pages of a loader that is the
same as the built one.

The tasks that write refuse a chip whose option bytes `nBOOT_SEL`, `nBOOT0` or `RAM_PARITY_CHECK` (bits 24, 26 and 22 of `FLASH_OPTR`,
0x40022020) are not set, as they are from the factory. Without them it can start the bootloader in its ROM, or lacks the RAM that the
firmware needs. `cargo make flash-status` names the bits that are not set. Set them in the option bytes with a tool for them, such as
STM32CubeProgrammer, and switch the supply off and on.

A chip with read protection (RDP 1) loses it by `cargo make flash` or `cargo make restore`, which erases its flash, too, and removes the
protection of the pages of the loader in the same step. If the installation fails, repeat it before the motors are connected.

> **Danger**
> Disconnect the motors before the read protection is removed. Its end erases the flash, and the chip then loads its option bytes by a reset
> with an empty flash. Nothing halts the chip for certain between that reset and the new connection of the tool 0.5 s later, and with an
> empty flash it starts the bootloader of its ROM with PB14 at 3.3 V.

The tasks that write refuse a chip whose `FLASH_SR` (0x40022010) has `OPTVERR` (bit 15), the error of the loaded option bytes, after the
reset by the probe. They refuse it before they erase, write or protect anything, because they do not change option bytes with this error.
`cargo make flash-status` tells the error.

### Protected pages

`cargo make flash` and `cargo make flash-keep` protect the pages of the loader, 0x08000000 to 0x08000FFF, against an erase and a write: the
option bytes get the pages 0 to 1 in `FLASH_WRP1AR` (0x4002202C): `WRP1A_STRT` 0 from its bit 0 on, and `WRP1A_END` 1 from its bit 16 on,
the value 0x00010000. `FLASH_WRP1BR` (0x40022030) keeps no page: its first page is behind its last one. `cargo make flash-status` tells
whether the pages of the loader are protected, and both registers.

- An update by the remote control writes only the pages behind the loader and never needs the protection changed.
- `cargo make flash` and `cargo make restore` remove the protection before they erase. `cargo make flash-keep` removes it only for another
  loader. `cargo make restore` sets none.
- A probe removes the protection as long as the read protection is not RDP 2, which no task sets.
- A change of the option bytes resets the chip. The tasks change the protected pages only while the flash has a whole program: before the
  erase, and after the new content is verified. Nothing halts the chip for certain between that reset and the new connection of the tool 0.5
  s later: it can run this program meanwhile. The tool then halts it, checks the protected pages and starts it once more. The end of a read
  protection is different, see above.
- A task that breaks off leaves a chip without protected pages or with those of the loader. Repeat the task: it goes on from both.
- The tasks that write refuse a chip with other protected pages, and a chip whose pages of the loader are protected while its flash is
  empty. They read a page number with 6 and with 7 bits, and refuse a chip whose registers tell other pages with one of both.

To remove a protection by hand, set the first page of the range behind its last one with a tool for option bytes, such as
STM32CubeProgrammer: `WRP1A_STRT` 0x3F and `WRP1A_END` 0x00, and the same for `WRP1B`. The tool resets the chip for it: disconnect the
motors before, because a chip with an empty flash starts the bootloader of its ROM.

`cargo binary mittzon.bin firmware.update` builds both and writes the content of the flash for 0x08000000 and the file for the remote
control. It needs no probe.

## First tests

Do one step after the other, and go on only when everything is as expected.

1. **Bench, motors disconnected, 3.3 V.** The remote control connects, and `Metrics` counts no damaged frames. If it does, look at the
   rising edge of PB6 with an oscilloscope, and lower `BAUD` in `crates/protocol/src/lib.rs` and in `crates/loader/src/lib.rs` and the baud
   rate of ESPHome (`BAUD_RATE` in `__init__.py` and the YAML file) if it is too slow. The rate has to divide 16 MHz by at least 16 without
   a remainder. Then install by the probe again: only a probe changes the rate of the loader.
2. **Outputs at rest.** PB14 and PB15 are low during power-on, reset and at rest, and for the whole time of an update that is broken off by
   pulling the supply and goes on after it. PA8, PA10, PC6 and PC7 are high.
3. **Desk with its own supply, motors disconnected.** The desk sleeps after 10 s: `Acknowledge` wakes it each time. The supply reads about
   36 V, and the temperature rises when NT1 gets warm. Turn a motor by hand: the position of its leg counts in steps of one, up when the leg
   gets longer. Otherwise swap the legs or the windows in `boards/controller/firmware/src/profile.rs`.
4. **`Home` with motors disconnected.** One enable line rises 2 ms after the PWM lines have fallen, and the desk ends with a `Stall`. Stop
   the core with the probe while an enable line is high: it falls within 10 ms.
5. **Motors connected, nothing above or below the desk, a hand at the plug.** `Home`. Then 10 mm up and down with `Shift`.
6. **Remote control.** Pull its plug during a movement: the desk stands within 1.1 s.
7. **Obstacle.** Hold against the desk with something soft in both directions. Never use a hand.
8. **Loads.** Whole travel with the usual load. Watch currents, supply and the distance of the legs in the measurements.

## Back to the original

```sh
cargo make restore original-flash.bin
```

The backup contains the position of the desk from the day it was made. Let the original firmware look for its reference before the first
movement, or the desk runs against its ends: erase the page 0x0801F000 of the backup with 0xFF before writing it.
