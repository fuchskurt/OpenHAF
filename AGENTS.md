# OpenHAF

Firmware for home appliances. [README.md](README.md) has the devices, and each one has an `AGENTS.md` with its own rules and checks.

## Structure

- **Devices:** everything for one appliance is in `devices/<category>/<name>`. No device uses a file of another one. The table
  [below](#folders-of-a-device) has its folders.
- **Workspaces:** each device has its own workspace with `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` and `.cargo/config.toml`, as the
  processors need other targets. There is no workspace for all devices.
- **Shared crates:** a crate goes to `crates` of the repository only when two devices use it. It is `no_std`, knows no device and no
  processor, and the devices take it by `path`. After a change run the checks of each device that uses it.
- **Versions:** each device has its own version. A release has a tag such as `ecam452-v0.2.0`.
- **Categories:** each device is in one of the [categories](#categories). A category has no files of its own, and gets its folder with its
  first device.
- **Site:** a device gets an `article` in `site/index.html` and in `site/de/index.html` under its category with the heading "Firmware for
  the ...", and a picture below 1 MB in `site/pictures`. One with a simulation has the link `<category>/<name>/`, and `site/build.sh` builds
  its page, which is never committed.
- **Names of folders:** a device has the short name of its model, which no other device has in any category.

### Folders of a device

| Path                      | Contents                                                                                                          |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| `boards/<board>/firmware` | Program for a board of the appliance, with its drivers                                                            |
| `boards/<board>/loader`   | Its loader. Further programs and drivers for the same board are beside it                                         |
| `crates/<topic>`          | Crates without hardware                                                                                           |
| `docs`                    | One page for each topic. The pages of a second board are in `docs/<board>`                                        |
| `pictures`                | Sources and parts of the pictures of a display                                                                    |
| `simulation`              | Page with the simulated device for a browser                                                                      |
| `tools/<tool>`            | Tools for the computer, each with a workspace of its own, also `image`, which makes, checks and writes the images |

`boards`, `crates`, `docs` and `tools/image` are in each device, the others only where they are needed.

### Improvements

Each device has an `IMPROVEMENTS.md` beside its `README.md`. It tells a user in a minute what this firmware does better and otherwise than
the original:

- **Original controller:** a table with the model of the appliance, maker and type of the controller as on its label, the processor and
  similar types that this firmware is not for. A number from a list of spare parts is named as such. What nobody has read from a controller
  is given as not recorded, never as a guess.
- **Better:** a table with topic, original and OpenHAF. A row has one fact in a few words, with a number if there is one, and a dash where
  nothing is known about the original or only its inside differs.
- **Different:** what the user notices or has to do otherwise, one line each.
- **Missing:** what the original can and this firmware cannot, one line each. Never leave a loss out.

It has no names of code and fits on one page. All details are in `docs/differences.md`. A commit that changes the behaviour of a device
changes both pages. The `README.md` of the device and the list of the devices link to it, and the list has the type of the controller.

### Commits

The subject begins with the place of the change, then a colon and what the commit does, in lower case and without a period:

| Place               | Change                                                        | Example                                          |
| ------------------- | ------------------------------------------------------------- | ------------------------------------------------ |
| `<category>/<name>` | A device, also its workflow                                   | `coffee/ecam452: count the energy of the boiler` |
| `crates/<name>`     | A shared crate, with the changes that the devices need for it | `crates/loader: take a longer page`              |
| `tools/<name>`      | A shared tool                                                 | `tools/arith-check: read the manifest`           |
| `site`              | The page with the devices, also its workflow                  | `site: add the desk`                             |
| `all`               | The rest, such as the rules and the list of the devices       | `all: add the category garden`                   |

A commit changes one place. A change of two devices is two commits.

### Categories

A category says what the appliance does, not where it stands. Never sort devices by room, maker or processor.

| Category    | Appliances                                    |
| ----------- | --------------------------------------------- |
| `coffee`    | Coffee machines and grinders                  |
| `cooking`   | Ovens, hobs, hoods and small kitchen machines |
| `cooling`   | Refrigerators and freezers                    |
| `cleaning`  | Washing machines, dryers, dishwashers, robots |
| `climate`   | Heating, ventilation, humidity and air        |
| `furniture` | Desks and beds with motors                    |
| `lighting`  | Lamps and dimmers                             |

A device that fits none gets a new category with one word in lower case, which is added to this list in the same commit. A device that
fits several is in that of its main purpose.

## Rules

- **Hardware first:** what a peripheral can do is not done in software: timers, DMA, the CRC unit
- **Types:** make wrong states impossible to write. Quantities have types of their own, states are enums
  with their data, a direction is one value and not two flags, a pin or peripheral has one owner, and a permission is a value that
  only its guard makes. No `bool` parameter whose meaning the call does not show, no magic number without a named constant.
- **Async:** the firmware runs on Embassy. Tasks wait for interrupts, channels or timers and never block or poll in a loop. Only
  slow inputs without an interrupt are sampled, by a `Ticker`. Every wait for hardware has a timeout.
- **Panics:** no `unwrap`, `expect`, indexing or `panic!` outside of tests. In a release a panic is an undefined
  instruction, and the handler of the HardFault turns all loads off and resets.
- **Lints:** all Clippy groups are errors, `restriction` included.
- **Arithmetic:** no integer operators, `<<` and `>>` included. Use `checked_*` to reject input, `saturating_*` for quantities
  and `wrapping_*` for modular counts. `strict_*` is allowed in constants and tests, elsewhere with `// strict: <why>`. A
  divisor that is not evidently nonzero needs `// nonzero: <why>`. A reason covers one call on its own or the
  next line.
- **Languages:** no assembly and no C, also not through dependencies in the manifests.
- **Unsafe:** only the crates in `boards` and `simulation` of a device have `unsafe` code. All other crates forbid it.
- **Toolchain:** the newest nightly, never a pinned date. Adapt the code to a changed compiler or lint.
- **Dependencies:** the embedded crates come from their main branches. After every change to the code run `cargo update`,
  build the image and run all checks. Adapt the code to a changed dependency instead of pinning an old revision. Commit
  `Cargo.lock` with the change.
- **Original firmware:** it belongs to its maker, and a dump has the serial number of the machine. Never commit a dump, and copy nothing of
  it into code, tests or documentation. The folder `dumps` of a device is ignored. Pages, comments and tests tell of it only what a user
  notices or what another part needs to work with this firmware, never how it works inside, and always as a neutral fact.
- **Names of makers:** they are plain text and only tell which appliance the firmware is for, as in "Firmware for the ...". No logo, and no
  name of a feature, an app or a drink of the maker for an own function.
- **Comments:** one short line for each module and item. `# Errors`, `# Safety` and `# Panics` have one sentence each,
  `// SAFETY:` has at most two lines.
- **Text:** each sentence states a fact that a reader needs. No test status, history, guesses or justification in comments, READMEs
  or pages. Keep facts that protect people, hardware or stored data: limits, pin levels, required order, errata.
- **Output:** tools, installers, logs and Home Assistant speak English. Only the display of a device has the language of its user.
- **Tests:** a failing check is a fault of the code. Never switch off a lint or a check, and never loosen a limit of a guard to
  pass one. Say in a report what was only tested on the host and not on the machine.
- **CI:** it runs by hand only. Do not add triggers.
- **Names:** a crate has the name of its device in front, such as `ecam-model` in `crates/model`. Files of one topic share a folder.

## Checks

The checks of a device are in its `AGENTS.md`. For `tools/arith-check`, in its folder:

```sh
cargo fmt --check
cargo clippy --locked --all-targets
cargo test --locked
```
