# ECAM452

![Demo film of the display](pictures/preview/demo-en.webp)

Firmware for the power board of the De'Longhi ECAM452, written in Rust with [Embassy](https://embassy.dev).

**[What is better and what is different](IMPROVEMENTS.md)**

- Works with an ESP32 with [ecam452-esphome](https://github.com/fuchskurt/ecam452-esphome) instead of the radio module
- Needs a new firmware on the display board, too: the original one has another [link](docs/protocol.md#display-board)
- Coffee, hot water, steam and milk, rinsing, cleaning the milk circuit, descaling, water filter and emptying the circuit
- Independent guard for boiler, pump, grinder, motor and valves
- Every load needs a permission that expires, and a pulse of the boiler ends in hardware
- Keeps settings, counters and learned values in the EEPROM, each twice, and spreads the wear over the free pages

> **Danger**
> The board switches 230 V and a boiler with 1400 W. Read [Flashing](docs/flashing.md) and [Protections](docs/safety.md) first. The
> firmware is no replacement for the thermal fuses of the machine.

## Hardware

Power board of the ECAM452.67.G, De'Longhi spare part `AS00010614`, with an STM32G070CB. The [pins](docs/hardware.md) come from the original firmware.

Its [display board](docs/display.md) with an STM32H7B0VB has a [loader](docs/display-update.md) and a [firmware](docs/display-firmware.md) with
German and English pages for drinks, recipes, care and settings. Without this installation the display board keeps its original firmware.

## Display

Pages of the firmware:

![Pages of the display](pictures/preview/en.png)

Pictures and films are in the external flash of the display board, and the radio module [loads them](docs/display-pictures.md#installation) from
the network. Without them all pages are there with plain areas. The same pages in [German](pictures/preview/de.png).

## Building

Run all commands in this folder. `rust-toolchain.toml` installs the toolchain at the first build.

```sh
cargo install --locked flip-link cargo-make
cargo make check-flash    # build and check without a probe
cargo make flash          # all loads including the heater
cargo make flash-mechanics # cold operation
cargo make flash-standby  # no loads
cargo make display-flash  # loader of the display board
cargo make display-ota    # file for an update of the display board
cargo make pictures-ota   # file with the pictures of the display
cargo make release 1.0.1  # all three files for the radio module
```

**Choose one flash command after the [backup](docs/flashing.md#backup).** Each installation erases the entire main flash,
including the bootloader, writes a loader and the firmware, verifies them and programs RDP 1. Afterwards the radio module can install
[updates](docs/update.md) without a probe. Connect a single ST-Link or CMSIS-DAP with SWD
on an isolated bench. Disconnect the probe and cycle board power afterwards. See [Flashing](docs/flashing.md).

`heater` is the default for `cargo image` and `cargo make flash`.
The installer uses the probe-rs library.

## Limits

- Changes in RAM are lost when the machine loses its supply. Descaling waits for the interruption marker in two pages of the EEPROM
  before moving the solution. A factory reset reports completion after verification. Stop leaves the reset screen without undoing
  changes. An unconfirmed write at a storage step returns the machine to standby after 60 seconds.
- An EEPROM that cannot be read completely is not written. The machine then works with defaults, forgets changes and shows the alarm of
  the EEPROM.
- There is no menu of the service and no test of single loads.
- Without a display board that answers no program starts.

## Folders

| Path     | Contents                                                                |
| -------- | ----------------------------------------------------------------------- |
| `boards` | Programs for the power board and the display board, with their loaders |
| `crates` | Crates without hardware, see [Architecture](docs/architecture.md)       |
| `docs`   | [Documentation](docs/README.md)                                         |
| `pictures` | [Sources and parts](pictures/README.md) of the pictures of the display |
| `tools`  | Makes and checks the images and the file with the pictures, and checks a dump of the original |

[AGENTS.md](AGENTS.md) has the rules and checks for changes, beside those of the [repository](../../../AGENTS.md).
