# Flashing

> **Danger**
> The board is connected to the mains. Pull the plug before a probe touches it, and never plug in while a probe is connected. Supply the
> board at the bench with 3.3 V from an isolated supply.

Connect SWDIO (PA13), SWCLK (PA14), ground and the probe's voltage reference. NRST is not needed. Connect only one probe.
Check that the type label of the machine says ECAM452.67.G, and the marking STM32G070CB. Its board is the De'Longhi spare part
`AS00010614`. Never flash the board of another model. The device ID and flash size also match other STM32G07/G08 parts.

## Backup

Keep three files of the original: the flash (128 KB), the option bytes and the EEPROM (4 KB). This firmware writes the EEPROM, so read it
before the first start. Check the flash before it is erased:

```sh
cargo original original-flash.bin
```

It has to say `complete`. Read the flash twice and compare both files if there is no backup yet:

```sh
probe-rs read --chip STM32G070CBTx --format binary --output original-flash.bin b8 0x08000000 131072
```

### EEPROM

The EEPROM is a 24C32 or a part like it at address 0x50 of the bus at PB6 (SCL) and PB7 (SDA). Use a programmer for I2C with 3.3 V and a
clip, with the plug pulled and the processor held in reset, so that it does not use the bus. With a programmer that Linux knows as
`/dev/i2c-1`:

```sh
i2cdetect -y 1 0x50 0x50
echo 24c32 0x50 | sudo tee /sys/bus/i2c/devices/i2c-1/new_device
sudo cat /sys/bus/i2c/devices/1-0050/eeprom > original-eeprom.bin
```

Read it twice and compare both files. The file has 4096 bytes, not all of them FF. It contains the serial
number of the machine, so do not publish it.

To write it back:

```sh
sudo dd if=original-eeprom.bin of=/sys/bus/i2c/devices/1-0050/eeprom bs=32
sudo cmp original-eeprom.bin /sys/bus/i2c/devices/1-0050/eeprom
```

## Builds

| Build                                                    | Loads                                                             |
| -------------------------------------------------------- | ----------------------------------------------------------------- |
| `cargo image`                                            | All, including the heater                                         |
| `cargo image --no-default-features`                      | None, standby. The auxiliary supply stays on for the measurements |
| `cargo image --no-default-features --features mechanics` | Brew unit, grinder, pump and valves, cold                         |

Cargo features are additive. Selecting `mechanics` alone leaves the default heater enabled.

`cargo binary` builds loader and firmware with all loads, and writes the content of the flash and the file for an [update](update.md):

```sh
cargo binary flash.bin firmware.update
```

## EEPROM of the original

This firmware reads only its [own format](../crates/settings/README.md), and does not take over the settings, counters and recipes of the
original. With the EEPROM of the original or an erased one it works with defaults, stores nothing and shows the alarm of the EEPROM. This
repository has no program that writes the first content of its own format.

## Protected installation

Run `cargo install --locked flip-link cargo-make` once. Run tasks in `devices/coffee/ecam452`.
The installer uses the probe-rs Rust library and detects a single ST-Link or CMSIS-DAP automatically.
The separate probe-rs CLI is needed for backup, development and recovery commands.

**Every installation erases all 128 KiB of main flash, including the original bootloader.**
Back up first. A protected main flash cannot be backed up over SWD.

```sh
cargo make check-flash     # check the default image without a probe
cargo make flash           # default, including heater, after cold tests
cargo make flash-mechanics # cold operation
cargo make flash-standby   # all loads off
```

Choose one installation command. The installer checks the release image, device family, density and write protection. It needs the option
bits `RAM_PARITY_CHECK`, `nBOOT_SEL` and `nBOOT0` set, as from the factory. It accepts no write protection of other pages than those of the
loader, which it removes. At RDP 0 it requests a mass erase. At RDP 1 it returns to level 0, which erases main flash and the TAMP backup
registers. Neither operation erases the external EEPROM or OTP. The installer checks the erased bank, writes and verifies the image, then
writes RDP 1 (`0xBB`) and the write protection of the pages 0 and 1, and checks the flash controller for errors. The option registers show
the previous values until reload. It never requests permanent level 2.

**Disconnect the probe and fully cycle the isolated 3.3 V supply.** A reset alone is insufficient after setting RDP 1 over SWD. See [RM0454,
section 3.5.1](https://www.st.com/resource/en/reference_manual/rm0454-stm32g0x0-advanced-armbased-32bit-mcus-stmicroelectronics.pdf). To
check the loaded options after power-up, reconnect on the isolated bench and run `cargo make flash-status`. This halts the MCU without
programming. Disconnect and cycle power again before use. If installation fails, keep mains disconnected. The image may be incomplete or
unprotected.

Later versions come over the [radio module](update.md). A probe is only needed for another loader or a build without heater.

## Back to the original

Check the backup. Then use Read Unprotect in STM32CubeProgrammer on the isolated bench, which erases the main flash and the TAMP backup
registers, and set `WRP1A_STRT` to 0x3F and `WRP1A_END` to 0 in its option bytes, which removes the write protection of the loader.

```sh
cargo original original-flash.bin
probe-rs download --chip STM32G070CBTx --verify --binary-format bin --base-address 0x08000000 original-flash.bin
probe-rs reset --chip STM32G070CBTx
```

Before its first start write the [dump of the EEPROM](#eeprom) back, because the original does not know the format of this firmware. The
counters are as old as the dump, so empty the grounds container first.

## First tests

Do one step after the other, and go on only when everything is as expected.

1. **Loads at rest.** Use `cargo make flash-standby`. Measure all [load pins](hardware.md#loads) against ground with a multimeter during
   power-on and reset. None may be above 0.5 V, except PB15.
2. **Machine closed, standby build.** Remove the probe, close the machine, plug it in behind a residual current device. The display board
   needs its own firmware for this [link](protocol.md#display-board), and has to show standby without an error for ten minutes. The radio
   module can read the state in this build: compare tank, grounds container, accessory and the temperature of the boiler with the machine.
3. **Mechanics, cold.** Use `cargo make flash-mechanics`. Switch on, rinse, cold water. Pull the tank and the grounds container during each
   movement: everything has to stop within a second. When they are back, coffee and rinses go on by themselves. So does the grinder, with
   the rest of the dose. Hot water and milk go on, too.
4. **Heater.** Use `cargo make flash`. Stay next to the machine with a hand at the plug, and measure the boiler with a second thermometer.
   Begin with switching on and hot water. Steam comes last. The thermal fuses
   of the thermoblock are the last protection.

Do not leave the machine alone before all steps have passed. Pull the plug if a load is on without a reason, if the boiler gets hotter
in standby or if it smells.
