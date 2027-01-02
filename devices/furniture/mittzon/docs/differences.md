# Differences to the original firmware

The page tells what is noticed at the desk and what other parts need to work with it. Protocol, records and structure are new.

## Better

| Original                                                                      | This firmware                                                                     |
| ----------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| The search takes any obstacle for the lower end                               | Its end is compared with the known height                                         |
| After a key is released, an obstacle still moves the desk back                | Not after a stop or a lock                                                        |
| A blocked leg is noticed 0.8 s to 3.2 s after the start, later within 0.3 s   | 0.1 s once the leg has moved, 0.75 s after the start otherwise                    |
| Moves to a preset or a height go on without the remote control                | Every movement stops 0.5 s after the last renewal                                 |
| After a fault the desk always needs a new search for the reference            | Only if the fault can have spoilt the position: all but currents, times and flash |
| A desk that is clamped below while the motors are hot does not move for 240 s | It gives back up to 60 mm of its last way down, once                              |
| A desk that has lost its position only searches                               | It also lifts by 60 mm for each command, with little force                        |

## Protections

[safety.md](safety.md) has all limits.

| Protection                  | Original                                                 | This firmware                                                                                                                                                                           |
| --------------------------- | -------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Overcurrent                 | 9.4 A for a motor, 17.0 A for both                       | The same limits, mean of 1.5 ms, and the limit of the converter in hardware                                                                                                             |
| Obstacles                   | Not detected in the last 20 mm                           | On for the whole way, at the start by a comparison with the last free starts, and against the forces of the last free ways at each height. The limits are wider while the speed changes |
| Obstacle, reaction          | Back for 1.5 s, about 61 mm, without a detection         | Back by 60 mm, measured, with the detection                                                                                                                                             |
| Leg that slows down         | —                                                        | At the start an obstacle, if the voltage of its motor has not fallen, compared with the last free ways                                                                                  |
| Leg that stands             | Fault                                                    | Within a movement an obstacle, with the way back                                                                                                                                        |
| Legs that move apart        | The lower leg changes its speed                          | The leg ahead gets slower, in proportion. The other one may have no reserve                                                                                                             |
| Movement at rest            | —                                                        | Fault                                                                                                                                                                                   |
| Open line of the thermistor | —                                                        | No lifting                                                                                                                                                                              |
| Weak supply                 | Stop below 27.9 V, but not in the first 2 s              | The same, at each dip                                                                                                                                                                   |
| Hot motors                  | 150 s in 20 minutes: 80 % speed. 240 s stop any movement | 75 s and 120 s, the limit of the type label. They stop lifting, and the desk can always go down. The way back from an obstacle and the search go on at any heat                         |

These hold at any time:

- A timer turns the motors off after 10 ms, whatever the processor does, and the watchdog is fed only while `lift` and `guard` run.
- The motors are off before the flash is erased, and no erase happens while a movement runs or waits.
- Overcurrent, crooked legs and a time limit are checked also during the search for the reference.
- A leg has to show that its sensors count, or there is no reference.
- Voltages between the states of the Hall sensors for 20 ms are a fault, also at rest. A jump over a state is counted, and the third one is
  a fault.
- A leg that moves 1.3 mm the wrong way is a fault.
- A position counts only with a right checksum, range and distance of the legs.
- Weak supply and high temperature are two conditions with their own end.
- All limits are times, not counts of a loop.
- `Acknowledge` or a restart clears any fault.

## Control

| Topic                     | This firmware                                                                                                                                                                                                                                                           |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Structure                 | 64 MHz, the highest clock of the chip. Embassy: tasks that wait for events, in two executors                                                                                                                                                                            |
| PWM                       | 16 kHz in 4000 parts                                                                                                                                                                                                                                                    |
| Regulator                 | The desk learns from free ways which duty each leg needs for a speed and for its load, and gives it at once. Only the rest is corrected each 20 ms, by the difference of the speed with its sign, parts 4 and 3. A leg that stands gets evenly more duty until it moves |
| Start                     | The speed changes softly up to 700 steps/s in a second. It begins with up to 75 % of the duties that have moved both legs the last time, in 60 ms, so that they start sooner and closer together                                                                        |
| High current at the start | The speed rises slowly up to 6 A for a motor                                                                                                                                                                                                                            |
| Stop                      | The duty only falls: in 0.12 s if the user asks for it, otherwise at the end of a renewal to 0 in up to 0.6 s, the slower the desk the sooner, on a curve without corners                                                                                               |
| Before a height           | The original has half speed for the last 20 mm. This firmware slows down over the last 42 mm, less and less at the end, down to 100 steps/s. 6 steps before it the duty falls to 0 in the same way in 0.12 s                                                            |
| At a height               | Each leg learns from the last ways how far it runs on, up to 0.8 mm more or 0.4 mm less                                                                                                                                                                                 |
| Speed                     | 17 % to 100 %, also during a movement, and a lower one downwards. The original has one speed                                                                                                                                                                            |
| Measurement               | Speed from the times of the steps. Four readings in a row, 0.28 ms, have to show the same state of the Hall sensors, and readings between two states do not count. Converter with 12 bits, 5 µs, mean of two conversions in hardware                                    |

## Parts that are missing

- Handset: keys, display and its protocol. The desk moves only by the remote control.
- Test port at PA0 and PA1
- Mounting upside down, a single motor, inches and changes of the geometry by a command
- Command that turns the obstacle detection or the sleep off

## Remote control and flash

- The [protocol](protocol.md) is new: 500000 instead of 9600 baud, a CRC-32, answers with a tag, tickets, measurements, counts
  and a list of faults. A remote control for the original does not work with it.
- The desk answers also while it sleeps. In the original the first message gets lost.
- The chip does not enter its stop mode. It waits for interrupts instead. The sensors and the converter are off, and `PS` is low.
- The [records](storage.md) are new, and a page takes up to 14 movements before the next one is erased. Presets and position of the original
  are not taken over: the desk needs its reference and new presets once.
- A [loader](update.md) in the first 4 KiB installs a firmware that the remote control sends. After each reset, also one by the watchdog, it
  listens for 0.5 s with both enable lines low before the firmware starts, so the desk answers 0.5 s later. It starts a watchdog of 2 s,
  which runs on in the firmware.
- The chip protects the pages of the loader against a write, by the option bytes that the [installation](flashing.md) sets. Only a probe
  changes them back.
- The loader checks only the length, the CRC-32, the stack pointer and the reset vector of a firmware. Whoever reaches the serial port can
  replace it without opening the controller.
- PB0, PB3, PB4, PA11 and PA12 stay unused, because their parts are not on this board.
