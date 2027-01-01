# OpenHAF

Open Home Appliance Firmware: free firmware in Rust for appliances at home, which replaces that of the maker and connects them to
[Home Assistant](https://www.home-assistant.io).

> **Danger**
> Most appliances switch mains voltage, heaters or motors. Read the documentation of the device before you open one. No firmware
> replaces its thermal fuses and protections.

## Devices

| Device                                                                                                                                            | Original controller                   | Display                                                                                                 |
| ------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| **Coffee**                                                                                                                                        |                                       |                                                                                                         |
| [ecam452](devices/coffee/ecam452)<br>De'Longhi Eletta Explore ECAM452, coffee machine<br>[What is better](devices/coffee/ecam452/IMPROVEMENTS.md) | De'Longhi AS00010614<br>STM32G070CB   | <img src="devices/coffee/ecam452/pictures/preview/small.webp" width="480" alt="Display of the ECAM452"> |
| **Furniture**                                                                                                                                     |                                       |                                                                                                         |
| [mittzon](devices/furniture/mittzon)<br>IKEA MITTZON, electric standing desk<br>[What is better](devices/furniture/mittzon/IMPROVEMENTS.md)       | Jiecang JCB36NE2A4-230<br>STM32G070CB | —                                                                                                       |

## Folders

| Path                        | Contents                                                         |
| --------------------------- | ---------------------------------------------------------------- |
| `devices/<category>/<name>` | All for one device, with its own workspace, version and commands |
| `tools`                     | Checks for the source of all devices                             |

The category says what the appliance does, not where it stands. [AGENTS.md](AGENTS.md#categories) has the list and the rules.

A new device gets a folder with the same structure as [ecam452](devices/coffee/ecam452). Code that a second device needs moves to
`crates`.

```sh
cd devices/coffee/ecam452
cargo make check-flash
```

## Licence

GPL-3.0-only, see [LICENSE](LICENSE).
