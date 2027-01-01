# OpenHAF

Open Home Appliance Firmware: free firmware in Rust for appliances at home, which replaces that of the maker and connects them to
[Home Assistant](https://www.home-assistant.io).

> **Danger**
> Most appliances switch mains voltage, heaters or motors. Read the documentation of the device before you open one. No firmware
> replaces its thermal fuses and protections.

## Devices

| Category  | Device                               | Appliance                                        | Original controller    | Processor   | What is better                                            | Display                                                                                                 |
| --------- | ------------------------------------ | ------------------------------------------------ | ---------------------- | ----------- | --------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Coffee    | [ecam452](devices/coffee/ecam452)    | De'Longhi Eletta Explore ECAM452, coffee machine | De'Longhi AS00010614   | STM32G070CB | [Improvements](devices/coffee/ecam452/IMPROVEMENTS.md)    | <img src="devices/coffee/ecam452/pictures/preview/small.webp" width="240" alt="Display of the ECAM452"> |
| Furniture | [mittzon](devices/furniture/mittzon) | IKEA MITTZON, electric standing desk             | Jiecang JCB36NE2A4-230 | STM32G070CB | [Improvements](devices/furniture/mittzon/IMPROVEMENTS.md) | —                                                                                                       |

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
