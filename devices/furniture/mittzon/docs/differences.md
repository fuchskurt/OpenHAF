# Differences to the original firmware

The original is the source of pins, limits and values. Its structure, its protocol and its records are not taken over. "8 bits" marks readings
as the original has them.

## Faults that are gone

| Original                                                                                                      | This firmware                                                                        |
| ------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| A crash or a loop without an end leaves the motors on until the watchdog resets the chip, up to 2 s             | A timer turns them off after 10 ms, whatever the processor does                      |
| The motors stay enabled while the flash is erased after a fault                                               | They turn off first, and no erase happens while a movement runs or waits             |
| The search takes any obstacle for the lower end                                                               | Its end is compared with the known height                                            |
| After a key is released, an obstacle still moves the desk back                                                | Not after a stop or a lock                                                           |
| During the search for the reference overcurrent, crooked legs, running time and obstacles are not checked      | Overcurrent, crooked legs and a time limit are                                       |
| A dead Hall sensor looks like the lower end: the search ends with a false reference                            | A leg has to show that its sensors count, or there is no reference                   |
| Invalid voltages of the Hall sensors are ignored                                                              | Fault after 20 ms, also at rest                                                      |
| A jump over a state of the Hall sensors is ignored and can cost four steps                                    | It is counted, and the third one is a fault                                          |
| The speed has no sign: a leg that moves the wrong way only gets more duty                                     | Fault after 1.3 mm                                                                   |
| A record with one of two positions, or with impossible ones, is accepted                                      | Checksum, range and distance of the legs are checked                                 |
| A stall is noticed after the soft start only, 0.8 s to 3.2 s after the start, later within 0.3 s                | 0.1 s once the leg has moved, 0.75 s after the start otherwise                       |
| Moves to a preset or a height go on without the remote control                                                | Every movement stops 0.5 s after the last renewal                                    |
| Weak supply and high temperature share a flag, and each clears the other                                      | Two conditions with their own end                                                    |
| After a weak supply the next dip does not stop a movement down                                                | Each dip does                                                                        |
| Limits are counted in passes of a loop whose time varies                                                      | In time                                                                              |
| A stored fault blocks also the search, and only a hidden command clears it                                    | `Acknowledge` clears any fault, a restart does, too                                  |
| The soft stop goes faster again in between, and a release in the first moment speeds the desk up               | The duty only falls                                                                  |
| The watchdog is fed without a check                                                                           | Only while `lift` and `guard` run                                                    |

## Other protections

| Protection               | Original                                                      | This firmware                                                                   |
| ------------------------ | ------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| Overcurrent              | Mean of ten passes, about 1 ms to 2 ms, 9.4 A or 17.0 A, 215 or 387 (8 bits)    | The same limits, mean of 1.5 ms, and the limit of the converter in hardware     |
| Crooked legs, movement   | Six checks beyond 312 steps                                   | At once beyond 312 steps                                                        |
| Legs that move apart     | Up: the lower leg gets faster. Down: the lower leg gets slower | The leg ahead gets slower, in proportion. The other one may have no reserve      |
| Obstacles                | Off in the last 20 mm, and for the rest of a movement after a dip of the supply | On for the whole way, at the start by a comparison with the last free starts, and against the forces of the last free ways at each height. The limits are wider while the speed changes |
| Obstacles, rules         | Four rules for the sensors, tables for the current            | Three for the sensors: distance to the mean, range left at once, range left for four values. The limits of the current are the same |
| Obstacle, reaction       | Back for 1.5 s, about 61 mm, without a detection              | Back by 60 mm, measured, with the detection                                     |
| Leg that slows down      | No check is known                                             | At the start an obstacle, if the voltage of its motor has not fallen, compared with the last free ways |
| Leg that stands          | Fault                                                         | Within a movement an obstacle, with the way back                                |
| Movement at rest         | No check is known                                             | Fault                                                                           |
| Open line of the thermistor | No check is known                                          | No lifting                                                                      |
| Clamped below a hot desk | 240 s stop any movement                                       | Gives back up to 60 mm of its last way down, once                               |
| Lost position            | Only the search                                               | Also up by 60 mm for each command, with little force                            |
| Weak supply              | Stop below 27.9 V, 151 (8 bits), but not in the first 2 s              | The same                                                                        |
| Hot motors               | 150 s in 20 minutes: 80 % speed. 240 s stop any movement      | 75 s and 120 s, the limit of the type label. They stop lifting, and the desk can always go down. The way back from an obstacle and the search go on at any heat |
| Fault, then              | Always a new search for the reference                         | Only if the fault can have spoilt the position: all but currents, times and flash |

## Control

| Original                                                                | This firmware                                                                          |
| ----------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| 48 MHz                                                                  | 64 MHz, the highest clock of the chip                                                  |
| Loop that polls, and interrupts that all have the same priority         | Embassy: tasks that wait for events, in two executors                                  |
| PWM of 15.97 kHz in 501 parts                                           | 16 kHz in 4000 parts                                                                   |
| PID regulator: the duty changes by the absolute difference of the speed, parts 2, 3, 1 | The desk learns from free ways which duty each leg needs for a speed and for its load, and gives it at once. Only the rest is corrected each 20 ms, by the difference of the speed with its sign, parts 4 and 3. A leg that stands gets evenly more duty until it moves |
| Ten steps for the soft start, twelve for the stop                       | The start changes softly up to 700 steps/s in a second. At the end of a renewal the duty falls to 0 in up to 0.6 s, the slower the desk the sooner, on a curve without corners |
| Half speed for the last 20 mm before a height, motors off 10 steps before it | Slows down over the last 42 mm, less and less at the end, down to 100 steps/s. 6 steps before it the duty falls to 0 in the same way in 0.12 s |
| Each start begins at 0 % duty                                           | It begins with up to 75 % of the duties that have moved both legs the last time, in 60 ms, so that they start sooner and closer together |
| Speed from the number of steps in 20 ms                                 | Speed from the times of the steps                                                      |
| Motors off at the same distance from each height                        | Each leg learns from the last ways how far it runs on, up to 0.8 mm more or 0.4 mm less     |
| One soft stop                                                           | 0.12 s if the user asks for it, a soft curve otherwise                                 |
| A high current or a dip of the supply holds the speed at the start       | It rises slowly up to 6 A for a motor                                                  |
| Fixed speed                                                             | 17 % to 100 %, also during a movement, and a lower one downwards                        |
| The mean of five readings gives the state of the Hall sensors, which can show a state in between that there was not | Four readings in a row, 0.28 ms, have to show the same state. Readings between two states do not count |
| Converter with 10 bits, 3.3 µs for an input                             | 12 bits, 5 µs, mean of two conversions in hardware                                     |

## Parts that are missing

- Handset: keys, display and its protocol. The desk moves only by the remote control.
- Test port at PA0 and PA1
- Mounting upside down, a single motor, inches and changes of the geometry by a command
- Command that turns the obstacle detection or the sleep off

## Remote control and flash

- The [protocol](protocol.md) is new: 500000 instead of 9600 baud, CRC-32 instead of a sum, answers with a tag, tickets, measurements, counts
  and a list of faults. A remote control for the original does not work with it.
- The desk answers also while it sleeps. In the original the first message gets lost.
- The chip does not enter its stop mode. It waits for interrupts instead. The sensors and the converter are off, and `PS` is low.
- The [records](storage.md) are new, and a page takes up to 14 movements before the next one is erased instead of 10. Presets and position of the original
  are not taken over: the desk needs its reference and new presets once.
- A [loader](update.md) in the first 4 KiB installs a firmware that the remote control sends. After each reset, also one by the watchdog, it listens for 0.5 s
  with both enable lines low before the firmware starts, so the desk answers 0.5 s later. It starts a watchdog of 2 s, which runs on in the firmware.
- The chip protects the pages of the loader against a write, by the option bytes that the [installation](flashing.md) sets. Only a probe changes them back.
- The loader checks only the length, the CRC-32, the stack pointer and the reset vector of a firmware. Whoever reaches the serial port can replace it without opening the controller.
- The original drives PB0, PB3, PB4, PA11 and PA12 for parts that are not on this board: an additional consumer and a second watchdog. They stay unused here.
