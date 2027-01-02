# OpenHAF

Open Home Appliance Firmware: free firmware in Rust for appliances at home, which replaces that of the maker and connects them to
[Home Assistant](https://www.home-assistant.io).

**[Try the displays in the browser](https://fuchskurt.github.io/OpenHAF/)**

> **Danger**
> Most appliances switch mains voltage, heaters or motors. Read the documentation of the device before you open one. No firmware
> replaces its thermal fuses and protections.

> **Note**
> OpenHAF is an independent project. It is not affiliated with, endorsed or supported by De'Longhi, IKEA, Jiecang or any other maker.
> Names and trademarks belong to their owners and only tell which appliance is meant. OpenHAF comes without any warranty, and can end that
> of the maker.

## Devices

| Device                                                                                                                                                               | Original controller                   | Display                                                                                                                                                                           |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Coffee**                                                                                                                                                           |                                       |                                                                                                                                                                                   |
| [ecam452](devices/coffee/ecam452)<br>Firmware for the De'Longhi Eletta Explore ECAM452, a coffee machine<br>[What is better](devices/coffee/ecam452/IMPROVEMENTS.md) | De'Longhi AS00010614<br>STM32G070CB   | <a href="https://fuchskurt.github.io/OpenHAF/coffee/ecam452/"><img src="devices/coffee/ecam452/pictures/preview/small.webp" width="480" alt="Try the display of the ECAM452"></a> |
| **Furniture**                                                                                                                                                        |                                       |                                                                                                                                                                                   |
| [mittzon](devices/furniture/mittzon)<br>Firmware for the IKEA MITTZON, an electric standing desk<br>[What is better](devices/furniture/mittzon/IMPROVEMENTS.md)      | Jiecang JCB36NE2A4-230<br>STM32G070CB | —                                                                                                                                                                                 |

## Folders

| Path                        | Contents                                                         |
| --------------------------- | ---------------------------------------------------------------- |
| `devices/<category>/<name>` | All for one device, with its own workspace, version and commands |
| `site`                      | [Page with the devices and their simulations](#site)             |
| `tools`                     | Checks for the source of all devices                             |

The category says what the appliance does, not where it stands. [AGENTS.md](AGENTS.md#categories) has the list and the rules.

A new device gets a folder with the same structure as [ecam452](devices/coffee/ecam452). Code that a second device needs moves to
`crates`.

```sh
cd devices/coffee/ecam452
cargo make check-flash
```

## Site

`site` has the page on [GitHub Pages](https://fuchskurt.github.io/OpenHAF/), in English and German. The first command builds the
simulations from source and puts all together, the second shows it on `http://localhost:8000`:

```sh
sh site/build.sh target/site
python3 -m http.server -d target/site
```

The workflow `Site` publishes the same folder. It is started by hand, and needs the source "GitHub Actions" in the settings of the
repository under Pages. A domain of your own is set there as "Custom domain", and needs a `CNAME` to `fuchskurt.github.io` at its provider.

## Licence

Copyright 2026-2027 the OpenHAF contributors. GPL-3.0-only, see [LICENSE](LICENSE), except the fonts of the display of the ecam452:

| Font        | Files                                                                 | Licence                                                                      |
| ----------- | --------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Inter       | [`pictures/parts/fonts`](devices/coffee/ecam452/pictures/parts/fonts) | [OFL-1.1](devices/coffee/ecam452/pictures/parts/fonts/LICENSE)               |
| DejaVu Sans | [`crates/screen/font`](devices/coffee/ecam452/crates/screen/font)     | [Bitstream Vera and Arev](devices/coffee/ecam452/crates/screen/font/LICENSE) |
