# Architecture

## Layout

| Path                         | Contents                                                                                                                    |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `crates/model`               | Units, commands, faults, settings and the state of the desk                                                                 |
| `crates/control`             | Movements, speed, obstacles, search for the reference and the guard                                                         |
| `crates/protocol`            | Frames and messages of the remote control                                                                                   |
| `crates/app`                 | Tasks, channels, records in the flash and the traits of the board                                                           |
| `crates/loader`              | Check and installation of the firmware, see [Updates](update.md)                                                            |
| `crates/simulator`           | Desk with motors, sensors, obstacles and defects for tests on the PC                                                        |
| `boards/controller/firmware` | `mittzon-controller`: drivers, start and the profile of the desk                                                            |
| `boards/controller/loader`   | `mittzon-controller-loader`: start, serial port, flash and the jump to the firmware, in the first 4 KiB                     |
| `tools/image`                | Checks the ELF files, makes the image of the flash and the file for an [update](update.md), and writes the flash by a probe |

The crate in `crates/model` is `mittzon-model`, and so on. The library crates do not access the hardware. They are tested on the host.

## From the sensors to the motors

1. The converter runs all the time. Its DMA wakes `lift` for each frame: four scans of eight inputs, 0.37 ms.
2. `Sensors` counts the steps of both legs and filters currents, supply and temperature.
3. `Desk` decides what happens: a movement, the search for the reference, a retreat or nothing.
4. `Run` turns a movement into duties. `Pace` gives the speed of each leg, `Regulator` its duty from what it has learned, `Detector` looks
   for obstacles.
5. `Stage` puts the outputs into the order that the power stage needs.
6. `Motors` writes them and starts the pulse of the enable line again.
7. `guard` judges the same frame by itself and renews the permit, without which `Desk` turns the motors off.

## Design

- Nothing polls. Tasks wait for the DMA, the serial port, a line, the flash, a channel or a timer.
- There are two executors. The one in an interrupt has `lift`, `guard` and `current`, the one in the thread everything else. A remote
  control or a flash that hangs therefore cannot stop the guard.
- Each peripheral has one owner. Only `Motors` writes the pins of the power stage.
- A movement has a ticket and goes on only while the remote control renews it. A renewal starts nothing.
- Settings take the same way to the desk as commands, so a movement always finds the settings that were sent before it.
- The desk hands numbered notes to `keeper`. The motors start only after the flash holds the note "position unknown" with the right number,
  and an erase follows only a note of a resting desk.
- After 10 s without a use the sensors and the converter turn off. The serial port stays awake, so no command gets lost.

## Hardware instead of software

| Work                         | Hardware                                                                    |
| ---------------------------- | --------------------------------------------------------------------------- |
| Enable lines of the motors   | TIM15 in one-pulse mode, 10 ms                                              |
| Duties                       | TIM1 and TIM3, 16 kHz, taken over at the end of a period                    |
| Readings of eight inputs     | Converter with a mean of two conversions, circular DMA                      |
| Current beyond the converter | Analog watchdog of the converter                                            |
| Serial port                  | USART1 with DMA in both directions, its idle line wakes the task            |
| Checksums                    | CRC unit                                                                    |
| Time                         | TIM17, 1 µs. It wakes the processor only for the next alarm and every 65 ms |
| Watchdog                     | IWDG                                                                        |

## Tasks

`crates/app/src/channels/wiring.rs` connects the tasks. Each state has one writer.

| State          | Written by | Read by |
| -------------- | ---------- | ------- |
| `acknowledged` | lift       | guard   |
| `evidence`     | lift       | guard   |
| `experience`   | lift       | keeper  |
| `fault`        | guard      | lift    |
| `note`         | lift       | keeper  |
| `permit`       | guard      | lift    |
| `report`       | lift       | remote  |
| `settings`     | remote     | keeper  |
| `status`       | lift       | remote  |
| `stored`       | keeper     | lift    |

| Command    | From        | To         |
| ---------- | ----------- | ---------- |
| `commands` | remote      | lift       |
| `counts`   | lift, guard | supervisor |

The board adds `current`, the watch over the converter's limit.
