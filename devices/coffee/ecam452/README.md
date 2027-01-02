# ECAM452

[![Demo film of the display](pictures/preview/demo-en.webp)](https://fuchskurt.github.io/OpenHAF/coffee/ecam452/)

Firmware for the whole electronics of the De'Longhi Eletta Explore ECAM452, written in Rust with [Embassy](https://embassy.dev). It
replaces that of the maker on the power board and on the display, and an ESP32 with ESPHome takes the place of the radio module.

**[What is better and what is different](IMPROVEMENTS.md)**

| Board         | Processor                             | Program                                                                                         |
| ------------- | ------------------------------------- | ----------------------------------------------------------------------------------------------- |
| Power board   | STM32G070CB                           | This repository: all programs, recipes, settings and protections                                |
| Display board | STM32H7B0VB with 16 MB for pictures   | This repository: pages, films, touch and tones                                                  |
| Radio module  | ESP32-C6 in place of the original one | [ecam452-esphome](https://github.com/fuchskurt/ecam452-esphome): Home Assistant and all updates |

**Drinks**

- 50 drinks, hot, cold and to go, in three sizes, with strength, amounts, eight kinds of tea and favourites for four profiles
- Four beans with roast, test espresso and advice for the grinder
- Rinsing, cleaning the milk circuit, descaling, water filter and emptying the circuit, with a film of each hand movement

**Display**

- Films of 21 drinks that fill with the measured amounts, the others light up their picture
- German and English
- Pages that follow the finger, and [gestures](docs/display/firmware.md) from the edges
- Large time with three tiles of Home Assistant in the standby, and up to 15 more beside it

**Smart home**

- Local control with Home Assistant, without a cloud
- Updates of all three boards and of the pictures by WLAN

**Protection**

- Independent guard for boiler, pump, grinder, motor and valves
- Every load needs a permission that expires, and a pulse of the boiler ends in hardware
- Settings, counters and learned values are in the EEPROM twice, and the wear is spread over its free pages

> **Danger**
> The power board switches 230 V and a boiler with 1400 W. Read [Flashing](docs/flashing.md) and [Protections](docs/safety.md) first. The
> firmware is no replacement for the thermal fuses of the machine.

This project is not affiliated with De'Longhi, whose names and trademarks only tell which machine is meant. It comes without any warranty,
and can end that of the maker.

## Hardware

- **Power board** of the ECAM452.67.G, De'Longhi spare part `AS00010614`. [Hardware](docs/hardware.md) has its pins. A
  probe writes the [loader and the first firmware](docs/flashing.md).
- **[Display board](docs/display/hardware.md)**: a probe writes its [loader](docs/display/update.md) once, the
  [firmware](docs/display/firmware.md) comes by WLAN. It needs the new firmware, as the original one has another
  [link](docs/protocol.md#display-board).
- **Radio module**: an ESP32-C6, whose connections are in [ecam452-esphome](https://github.com/fuchskurt/ecam452-esphome).

## Display

Pages of the firmware:

![Pages of the display](pictures/preview/en.png)

Pictures and films are in the external flash of the display board, and the radio module [loads them](docs/display/pictures.md#installation)
from the network. Without them all pages are there with plain areas. The same pages in [German](pictures/preview/de.png).

### In a browser

The whole display can be used [without a machine](https://fuchskurt.github.io/OpenHAF/coffee/ecam452/): `display.html` has the surface as
WebAssembly, its pictures and a simulated machine. It is one file of about 10 MB, which opens with a double click and needs no network. This
command makes it:

```sh
cargo make browser <folder>
```

The panel below the display does what a user does at the machine: water tank, grounds container, beans and accessories. It also
lets the time of the machine pass faster. [ecam452-browser](simulation/README.md) has the details.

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
cargo make browser        # page with the display and a simulated machine
cargo make release 1.0.1  # all three files for the radio module, and the page
```

The flash commands are for the power board. **Choose one of them after the [backup](docs/flashing.md#backup).** Each installation erases the
entire main flash, including the bootloader, writes a loader and the firmware, verifies them and programs RDP 1. Afterwards the radio module
can install [updates](docs/update.md) without a probe. Connect a single ST-Link or CMSIS-DAP with SWD on an isolated bench. Disconnect the
probe and cycle board power afterwards. See [Flashing](docs/flashing.md).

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

| Path         | Contents                                                                                      |
| ------------ | --------------------------------------------------------------------------------------------- |
| `boards`     | `power` and `display`, each with its firmware and its loader                                  |
| `crates`     | Crates without hardware, see [Architecture](docs/architecture.md)                             |
| `docs`       | [Documentation](docs/README.md)                                                               |
| `pictures`   | [Sources and parts](pictures/README.md) of the pictures of the display                        |
| `simulation` | [Page for a browser](simulation/README.md) with the display and a simulated machine           |
| `tools`      | Makes and checks the images and the file with the pictures, and checks a dump of the original |

[AGENTS.md](AGENTS.md) has the rules and checks for changes, beside those of the [repository](../../../AGENTS.md).
