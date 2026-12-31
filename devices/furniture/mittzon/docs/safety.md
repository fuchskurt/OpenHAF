# Protections

## Layers

1. **Pulse of the enable line.** TIM15 pulls the enable lines low 10 ms after the firmware has started the pulse for the last time. A
   processor that hangs, a crash or a lock of the interrupts cannot keep a motor on. Both lines are never high together.
2. **Limit of the converter.** A current at the end of the converter's range for 0.6 ms turns the motors off without the desk or the guard.
3. **Permit.** Without a judgement of the guard for 5 ms the motors turn off.
4. **Guard.** A task that judges each frame by itself and latches the first fault. It can only withdraw permission.
5. **Renewal.** A movement ends 0.5 s after the last renewal by the remote control, with a soft stop of up to 0.6 s. `Stop`, `Acknowledge` and a lock take the duty away in 0.12 s.
6. **Desk.** Ends of the travel, obstacles, supply, temperature and the time of the motors.
7. **Watchdog.** The supervisor feeds it only while `lift` and `guard` run, or it resets the chip after 0.25 s. The board has no watchdog outside of the chip.
   The [loader](update.md) starts it with 2 s, so it runs before the firmware does.

A reset, a panic and a fault of the processor pull both enable lines low first. After a reset the loader drives them low before anything else, and
they stay low while it waits for a firmware or installs one.

## Faults

A fault stops both motors at once. It stays until `Acknowledge` or a restart, and nothing starts by itself afterwards. After the faults with
a star the position counts as lost, and the desk needs its reference.

| Fault             | Limit                                                                                         |
| ----------------- | --------------------------------------------------------------------------------------------- |
| `Overcurrent`     | More than 9.4 A for a motor, mean of 1.5 ms                                            |
| `CombinedCurrent` | More than 17.0 A for both motors, or 11.2 A for one, the end of the converter's range      |
| `Stall` *         | At most 1 step in 100 ms with the motor on, once the leg has moved, or from 0.75 s on. Also 0.75 s of work without a step over several short movements in which the other leg moves more than 20 steps |
| `Speed` *         | 91 steps in 100 ms, 58 mm/s, also without a duty. Any movement 0.75 s after the duty has ended, and more than 20 steps in 100 ms at rest |
| `WrongWay` *      | More than 20 steps, 1.3 mm, against the motor                                                 |
| `Sensor` *        | No valid voltage of the Hall sensors for 20 ms, also at rest                                  |
| `Position` *      | A third jump over a state of the Hall sensors                                                 |
| `Crooked` *       | Legs more than 312 steps, 20 mm, apart, also at rest. During the search 468 steps, counted over all searches |
| `Converter` *     | No frame for 5 ms while a movement runs, or for 0.25 s at rest                                 |
| `HomingTime`      | A part of the search takes more than 60 s                                                     |
| `Storage`         | The flash does not take the note before a movement                                            |
| `Lapse`           | The pulse of the enable line ended during a movement                                          |

## Without a fault

| Condition         | Effect                                                                                                      |
| ----------------- | ----------------------------------------------------------------------------------------------------------- |
| Obstacle          | Stop at once, 80 ms rest, 60 mm back, within the heights of the user. An obstacle on the way back stops the desk. After a stop or a lock the desk stays where it is. Until its first window is full, 1.1 s to 1.6 s after the start, the desk compares the sensors and the currents with its last three free starts in this direction at the same speed, and with the same load on its sensors. It remembers 24 starts in each direction, for some speeds and loads. Only starts of ways that are long enough for the full speed count. It has to make three again for a new speed or load and after an obstacle in such a start, and four at first, because the first one begins without the duties of the last one. The flash keeps the last speed and load of each direction over a restart. In the same time a leg that loses 100 steps/s more than on the last three free ways, although its motor pushes no less, shows an obstacle. This is learned again after such an obstacle. A leg that needs 22.5 % more duty for 40 ms than on the last four free ways shows an obstacle, too, on the whole way. What a leg needs is learned only from ways that ended free at their height, never within a way. After three free ways to their end at the same speed the desk also knows the currents and the sensors at each 4 cm, and stops when they leave them by more than a single rise, so that it notices a force that grows slowly. It allows for another load at the start of the way. A restart or `ForgetLessons` clears the course, and `ForgetLessons` all else that the desk has learned. Until then only a leg that makes at most 2 steps in 90 ms after its first 20, which counts as an obstacle, and `Overcurrent` stop it there. After `Overcurrent` it does not move back. On the way back a leg that is 80 steps ahead waits for the other one, which may carry more. If the leg that stood makes no step on it, its sensors are dead: `Stall`, on a way down as soon as the other one waits. Until it makes one, the position does not count. While the desk speeds up or slows down, as in the last 42 mm before a height, an obstacle needs more force |
| Supply weak       | Below 27.9 V: stop at once, but not in the first 2 s of a movement. No lifting until it was at least 31.4 V for 120 s |
| Desk hot          | Power stage from 111 °C on: soft stop, but not of the way back from an obstacle, of the search or of a lift without a reference. No lifting until 52 °C                                                 |
| Temperature unknown | An open line of the thermistor, which reads below -20 °C: soft stop of a movement up, no lifting. A lift without a reference that has begun goes on |
| Motors hot        | 75 s in 20 minutes: lift at 80 % speed. 120 s, the limit of the type label: soft stop, no lifting. `ForgetTime` clears the time, a restart does not        |
| Motors strained   | The desk speeds up no more while a motor has the highest duty of the first 3 s. It speeds up only slowly, or no more from 6 A for a motor on, the limit of the type label, or gets slower. After 2 s with a clear spare it gets faster again. `Status` tells it until the next movement                                     |

Going down stays possible in all of these. A desk that has come down and may not lift gives back up to 60 mm of this way, once, so that nobody stays below it.

A restart ends the wait after a weak supply and the one until 52 °C. Both limits act again.

## Without a reference

The desk only searches for it, or lifts by up to 60 mm for each command, with at most 40 % duty and half speed, to free what is below it before the search. A leg that is 80 steps ahead waits for the other one, and one that is 20 mm higher does, too. It does not
know the upper end then: `Stall` and the limits of the currents stop it there. A very heavy desk needs more force and ends with `Stall`, too.

## Search for the reference

The remote control starts it with `Home` and renews it like any movement. Keep the space below the desk free: the firmware cannot tell a box
from the lower end of a leg.

A desk that knows its height first goes down to 20 mm above the lowest height with at most 40 % duty and the obstacle detection. If something stops it there,
it backs off and forgets its height, and the next search begins with step 1.

1. Up by 10 mm, which shows that the Hall sensors count
2. Down with at most 40 % duty and half speed, until each leg stands or its current rises
3. Rest of 0.3 s. A leg that never moved more than 40 steps is a fault, not a reference
4. Up to the lowest height, 620 mm. The heights of the user do not count here

A desk that knew its height compares the end with it, also after a fault. If a leg stops more than 20 mm away, or without a fault before it the tilt differs by more than 2.5 mm, something is in the way: the search ends with `Obstacle`, the desk
backs off, and the next search takes any end. After a `Crooked` fault free the legs, acknowledge it and search
again without a restart: the desk then knows its tilt and levels itself. If a search after a restart ends with `Crooked`, the legs are nearly level, and one more
restart makes the desk forget the wrong tilt.

## Heights of the user

The lowest and the highest height are stored in the desk and are within its travel. A movement to a height, a preset or an end stops there at the latest, and a
running movement to a place outside of new limits stops.

## What the firmware cannot do

- It cannot turn off a shorted transistor of the power stage. Only pulling the plug can.
- It has no key of its own, because the handset is not supported. The remote control stops the desk, and a
  push button at the ESP32 does so without Wi-Fi. Neither helps against a shorted power stage.
- It does not know the forces: the limits are those of the original firmware, without a unit.
- It cannot tell who sends a firmware. The [loader](update.md) installs and starts any firmware with a right length, CRC-32, stack pointer and reset vector that comes over the serial port,
  in the 0.5 s after each reset, and a resting desk restarts on `Restart`. No key and no mark of the board is checked. All limits of this page are in the firmware,
  so another firmware has others or none. Whoever reaches the connector of the remote control or can program the ESP32 can replace it: give the ESP32 a key for
  its API and a password for its updates.
