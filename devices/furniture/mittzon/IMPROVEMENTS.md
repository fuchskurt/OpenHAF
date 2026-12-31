# What is better and what is different

This firmware compared with the original of the IKEA MITTZON. [Differences](docs/differences.md) has all details.

## Original controller

| What       | Designation                                                                                        |
| ---------- | -------------------------------------------------------------------------------------------------- |
| Appliance  | IKEA MITTZON, electric desk for sitting and standing                                               |
| Controller | Jiecang `JCB36NE2A4-230`, on its type label                                                        |
| Processor  | STM32G070CB                                                                                        |
| Not for    | Any other type label, also of the same family, such as `JCB36N2` or `JCB36NE2` with another ending |

## Better

| Topic           | Original                                            | OpenHAF                                                           |
| --------------- | --------------------------------------------------- | ----------------------------------------------------------------- |
| **Safety**      |                                                     |                                                                   |
| Protection      | Part of the movements                               | Independent guard with its own measurements                       |
| Processor hangs | Motors on for up to 2 s                             | A timer turns them off after 10 ms                                |
| Obstacles       | Not detected in the last 20 mm                      | Detected on the whole way                                         |
| Way back        | 1.5 s without a detection                           | 60 mm, measured, with the detection                               |
| Blocked leg     | Noticed after up to 0.3 s                           | After 0.1 s                                                       |
| Sensor fails    | Invalid voltages are ignored                        | Fault after 20 ms, also at rest                                   |
| Connection lost | A move to a preset goes on                          | Stops after 0.5 s                                                 |
| Hot motors      | Stop after 240 s in 20 minutes, also downwards      | Stop lifting after 120 s, the limit of the type label. Down works |
| **Movement**    |                                                     |                                                                   |
| Start and stop  | Ten and twelve steps                                | Curves without corners                                            |
| Speed           | Fixed                                               | 17 % to 100 %, also during a movement                             |
| Regulator       | Corrects the error of the speed                     | Learns the duty that each leg needs, and corrects only the rest   |
| Level           | The lower leg changes its speed                     | The leg ahead gets slower, which always has a reserve             |
| Height          | Motors off at the same distance each time           | Each leg learns how far it runs on                                |
| **Operation**   |                                                     |                                                                   |
| After a fault   | Always a new search for the reference               | Only if the position can be wrong                                 |
| Position        | Impossible records are accepted                     | Checked by checksum, range and distance of the legs               |
| **Smart home**  |                                                     |                                                                   |
| Connection      | 9600 baud, the first message in the sleep gets lost | Local, with ESPHome and Home Assistant                            |
| Measurements    | —                                                   | Height, speed, currents, supply, temperature and a list of faults |
| Updates         | —                                                   | By WLAN, and a broken update can be repeated                      |

## Different

- The desk needs its reference and new presets once after the first installation.
- The remote control has to renew each movement, or it stops after 0.5 s.
- After a reset the desk answers 0.5 s later, because the loader listens for an update first.

## Missing

- **The handset does not work:** no keys and no display. The desk moves only by the remote control.
- Mounting upside down, a single motor and inches
- Commands that turn the obstacle detection or the sleep off
