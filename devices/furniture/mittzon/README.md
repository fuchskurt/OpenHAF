# DeskShift

Firmware for the controller of the IKEA MITTZON, a standing desk with two motors, written in Rust with [Embassy](https://embassy.dev).

**[What is better and what is different](IMPROVEMENTS.md)**

- Moves to a height, to a preset, by a distance or to an end, with a soft start and stop
- Keeps both legs level, and finds its reference by a command
- Backs off from obstacles
- Independent guard, and a timer that turns the motors off if the firmware hangs
- Protocol of its own for the remote control, with settings, measurements, counts and a list of faults

> **Danger**
> A desk crushes what is between it and a fixed object. The protections are no replacement for a person who watches the desk move.
> Read [Flashing](docs/flashing.md) and its first tests before the motors are connected.

This project is not affiliated with IKEA or Jiecang, whose names and trademarks only tell which desk is meant. It comes without any
warranty, and can end that of the maker.

## Hardware

Jiecang `JCB36NE2A4-230`, and no other type: STM32G070CB with the [pins](docs/hardware.md) of the original firmware. The handset is not supported: only the remote control moves the
desk.

## Building

Run all commands in this folder. `rust-toolchain.toml` installs the newest nightly at the first build.

```sh
cargo install --locked flip-link cargo-make
cargo make check-flash # build and check without a probe
cargo make flash       # erase the whole flash and write it by a probe
cargo make flash-keep  # write it by a probe and keep position, presets and settings
cargo make ota 1.0.1   # set the version and build the file for an update by the remote control
```

**Read [Flashing](docs/flashing.md) and make a [backup](docs/flashing.md#backup) before the first installation.** It erases the original firmware. After
`cargo make flash` the desk needs its reference and new presets: send `Home`, the button "Find Reference" of the component for ESPHome.

Later firmwares come by the remote control and keep position, presets and settings, see [Updates](docs/update.md).

## Folders

| Path     | Contents                                                          |
| -------- | ----------------------------------------------------------------- |
| `boards` | Firmware of the controller with its drivers, and its loader       |
| `crates` | Crates without hardware, see [Architecture](docs/architecture.md) |
| `docs`   | [Documentation](docs/README.md)                                   |
| `tools`  | Makes and checks the image                                        |

[Differences](docs/differences.md) lists what this firmware does otherwise than the original. [AGENTS.md](AGENTS.md) has the rules and
checks for changes, beside those of the [repository](../../../AGENTS.md).
