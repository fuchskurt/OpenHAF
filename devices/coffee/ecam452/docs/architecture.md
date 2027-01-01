# Architecture

## Layout

| Path               | Contents                                                                     |
| ------------------ | ---------------------------------------------------------------------------- |
| `crates/model`     | Units, measurements, demands, reports and faults                             |
| `crates/settings`  | Settings in the EEPROM                                                       |
| `crates/display`   | Blocks between the display board and this board                               |
| `crates/protocol`  | Messages with the display board and the radio module                         |
| `crates/control`   | Filters, actuators, boiler control and the guard                             |
| `crates/display`   | Blocks between both boards, and the loader and the updates of the display    |
| `crates/session`   | Programs of the machine                                                      |
| `crates/loader`    | Checks the firmware at the start and takes a new one                         |
| `crates/simulator` | Runs programs, actuators and guard on the PC with a simulated machine        |
| `boards/power`     | Tasks and drivers for the STM32G070CB                                        |
| `boards/loader`    | The loader on the STM32G070CB                                                |
| `boards/display*`  | Firmware, loader, installer and drivers for the STM32H7B0VB                  |
| `tools/image`      | Makes the content of the flash and the update, checks a dump of the original |

The crate in `crates/model` is `ecam-model`, and so on. The library crates do not access the hardware. They are tested on the host.

## Design

- The display board, also called control board, asks for a beverage. This board builds the program and runs it.
- Display board and radio module have the same requests. `Link` in `crates/protocol` knows what each may do, and passes messages between them.
- `Session` alone decides what the machine does. It writes a `Demand` and reads a `Report`.
- `Machinery` turns the demand into `Outputs` and knows the rules between the actuators.
- `Guard` measures by itself and gives a `Permit` for 300 ms. It cannot turn anything on.
- `power` alone owns the loads. It applies the outputs that the permit allows, half wave by half wave.
- `Heater` calculates the temperature of the boiler from power, water and losses, and corrects it with the slow sensor. For water its
  power is the heat that the flow takes, 100 W for each kelvin and what the model has learned to be missing. For steam a second
  observer knows the heat that the boiling water takes, and adds 80 W for each kelvin. It also ends the heat-up for steam, which waits for
  the first rise of the sensor. While water flows it gets at most 180 W more than it takes, and steam 120 W, or 300 W in
  its first 12 s. Without a pulse of the flow
  meter for 2 s steam gets no heat.
- There are two executors. The one in an interrupt has loads, guard and measurements, the one in the thread everything else. A program
  that hangs therefore cannot stop the guard.
- `storage` alone uses the EEPROM. `Session` and `Machinery` hand it their changes as `Record`, messages change the parameters
  directly. `Writer` writes a changed group to a free page, reads it back and then writes a second page. It pauses
  while the brew unit moves.
- The supervisor feeds the watchdog only while all critical tasks run.

## Tasks

`boards/power/src/wires.rs` connects the tasks. Each state has one writer.

| State          | Written by | Read by        |
| -------------- | ---------- | -------------- |
| `acknowledged` | control    | guard          |
| `asked`        | control    | power, guard   |
| `boiler`       | converter  | guard, office  |
| `encoder`      | encoder    | control        |
| `fault`        | guard      | control        |
| `flow`         | flow meter | control, guard |
| `half_wave`    | power      | control, guard |
| `heard`        | office     | control        |
| `inputs`       | switches   | control, guard |
| `measured`     | converter  | control, guard |
| `permit`       | guard      | power          |
| `snapshot`     | control    | office, storage |
| `supplied`     | control    | power, office  |
| `switched`     | power      | guard          |

`asked`, `inputs` and `measured` expire after 300 ms. An expired demand turns all loads off, and expired inputs count as an open machine.
Loads need `supplied` for 100 ms.

| Event or queue     | From           | To             |
| ------------------ | -------------- | -------------- |
| `arrival`          | switches       | control        |
| `changed`          | office         | storage        |
| `commands`         | office         | control        |
| `configured`       | office         | radio          |
| `radio`            | office         | radio          |
| `records`          | control        | storage        |
| `settings`         | office         | control        |
| `written`          | office         | control        |
