# Remote control

USART1 at PB6 (to the remote control) and PB7, 3.3 V, 500000 baud, 8 data bits, no parity, 1 stop bit. PB6 is open drain: the resistor on
the board has to raise the line within a fraction of the 2 µs of a bit.

## Frame

```
00 <body in COBS> 00        body = <kind> <tag> <content, 0 to 48 bytes> <CRC-32 of all before it>
```

- Numbers are little endian. The CRC-32 is that of zlib.
- COBS replaces each zero of the body, so a zero always ends a frame, and a damaged frame costs only itself.
- The remote control chooses a tag from 1 to 255, and the answer has the same one. Messages with the tag 0 are not answers.
- Heights are in 0.1 mm, 65535 means "none". Positions are in steps, 156 are 10 mm.

## Movements

1. A start is answered with `Started` and a ticket.
2. The remote control sends `Renew` with this ticket at least every 0.5 s, better every 0.1 s. Without it the desk stops.
3. `Status` has the ticket and the outcome. The desk sends it after each change, at most every 50 ms, and with each streamed `Diagnosis`.

A start replaces the running movement. Shifts add up, so send each only once. A renewal with another ticket does nothing, so an old remote
control cannot keep a new movement going. An answer `Started` does not mean that the desk moves: a refusal is the outcome of the ticket.

Without a reference, `Toward` upwards and a positive `Shift` lift the desk by at most 60 mm and end with "Stopped by the desk: no
reference". A desk that is too hot or whose supply was weak gives back at most 60 mm of its last way down, once, and ends with that reason.

## Requests

| Kind | Name           | Content                                                                                                           | Answer                          |
| ---- | -------------- | ----------------------------------------------------------------------------------------------------------------- | ------------------------------- |
| 01   | Identify       |                                                                                                                   | Identity                        |
| 02   | Status         |                                                                                                                   | Status                          |
| 03   | Settings       |                                                                                                                   | Settings                        |
| 04   | Diagnose       |                                                                                                                   | Diagnosis                       |
| 05   | Metrics        |                                                                                                                   | Metrics                         |
| 06   | Incident       | Number, 0 for the last fault, up to 7                                                                             | Incident                        |
| 07   | Stream         | Interval in ms (2 bytes), at least 20, 0 for never                                                                | Done, then Status and Diagnosis |
| 10   | Stop           |                                                                                                                   | Done                            |
| 11   | Acknowledge    | Stops, too                                                                                                        | Done                            |
| 12   | Renew          | Ticket (2)                                                                                                        | Done                            |
| 13   | Home           | Search for the reference                                                                                          | Started                         |
| 14   | Toward         | 0 down, 1 up                                                                                                      | Started                         |
| 15   | Go             | Height (2)                                                                                                        | Started                         |
| 16   | Recall         | Preset 0 to 3                                                                                                     | Started, Invalid if empty       |
| 17   | Shift          | Way in 0.1 mm (2, signed), from the height of a running `Go`, `Recall` or `Shift`, otherwise from the present one | Started                         |
| 20   | Store          | Preset, height (2), 65535 for the present one                                                                     | Done, then Settings             |
| 21   | Forget         | Preset                                                                                                            | Done, then Settings             |
| 22   | SetRange       | Lowest, highest height (2 each), 65535 for the end                                                                | Done, then Settings             |
| 23   | SetSensitivity | 1 most force to 3 least force, the default                                                                        | Done, then Settings             |
| 24   | Lock           | 0 open, 1 locked, which stops the desk                                                                            | Done, then Settings             |
| 25   | SetSpeed       | 17 to 100 percent, also during a movement                                                                         | Done, then Settings             |
| 27   | SetDescent     | 17 to 100 percent, the highest speed downwards if it is lower than that of `SetSpeed`                             | Done, then Settings             |
| 30   | Restart        | Only at rest                                                                                                      | Done, then a reset              |
| 31   | ForgetTime     | Clears the time of the motors in 20 minutes, which protects them from heat                                        | Done                            |
| 32   | ForgetLessons  | Clears all that the desk has learned from its ways                                                                | Done                            |
| 33   | Reset          | Only at rest. Clears position, settings, presets, counts, times and all that is learned                           | Done, then a reset              |

`Invalid` answers an unknown request and values that are not possible.

## Answers

| Kind | Name      | Content                                                                                                                                                                                                                                                          |
| ---- | --------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 80   | Done      |                                                                                                                                                                                                                                                                  |
| 81   | Invalid   |                                                                                                                                                                                                                                                                  |
| 82   | Started   | Ticket (2)                                                                                                                                                                                                                                                       |
| 83   | Identity  | Version of the protocol, firmware (3), lowest and highest height (2 each), flags of the last reset                                                                                                                                                               |
| 84   | Status    | Activity, fault, flags, height (2), ticket (2), outcome                                                                                                                                                                                                          |
| 85   | Settings  | Lock, sensitivity, speed, lowest and highest height (2 each), presets (4 times 2), speed downwards                                                                                                                                                               |
| 86   | Diagnosis | Time in ms (4), positions (2 times 2, signed), speeds in steps/s (2 times 2, signed), duties of 4000 (2 times 2), readings, seconds of the motors in 20 minutes (2), seconds until the desk may lift (2)                                                         |
| 87   | Metrics   | Uptime in s (4), movements (4), way in mm (4), seconds of the motors (4), obstacles, faults, searches (2 each), highest currents (2 times 2), lowest supply (2), highest temperature (2), largest distance of the legs (2), valid frames (4), damaged frames (2) |
| 88   | Incident  | Number, fault, or 0 for none. With a fault: time in s (4), and height (2) and readings of the measurement that showed it                                                                                                                                         |

The readings are currents, obstacle sensors (2 times 2 each), supply and temperature (2 each). Currents are in mA, the supply is in mV, the
temperature is in 0.1 °C (signed), and the obstacle sensors are readings with 12 bits, 16 times those with 8 bits. All are 65535 while the
desk sleeps and its converter is off. The desk may lift now if its last number is 0, and 65535 means that the time is not known. A supply
that is still weak starts it again. While the desk sleeps, the number is up to 30 s old. The desk sends `Identity` without a request after
its start. The flags of the reset are the highest byte of `RCC_CSR`: 02 option bytes, 04 any reset, 08 power, 10 software, 20 internal
watchdog.

| Activity | Meaning          | Outcome     | Meaning             | Reason | Meaning           |
| -------- | ---------------- | ----------- | ------------------- | ------ | ----------------- |
| 0        | Sleeping         | 0           | No movement yet     | 1      | Already there     |
| 1        | Resting          | 1           | Running             | 2      | Fault             |
| 2        | Moving down      | 2           | Arrived             | 3      | Hot               |
| 3        | Moving up        | 3           | Stopped             | 4      | Locked            |
| 4        | Backing off down | 4           | Not renewed         | 5      | No reference      |
| 5        | Backing off up   | 5           | Obstacle            | 6      | Sensors not ready |
| 6        | Search           | 6           | Failed              | 7      | Supply weak       |
|          |                  | 10 + reason | Refused             |        |                   |
|          |                  | 20 + reason | Stopped by the desk |        |                   |

Bit 0 of the flags of `Status`: the desk may not lift until it has rested. Bit 1: the supply or a motor has slowed down the last movement.

| Fault  | Meaning                  | Fault  | Meaning              |
| ------ | ------------------------ | ------ | -------------------- |
| 1, 2   | Current of motor 1, 2    | 12, 13 | Position of leg 1, 2 |
| 3      | Current of both motors   | 14     | Legs too far apart   |
| 4, 5   | Leg 1, 2 stands          | 15     | Search took too long |
| 6, 7   | Leg 1, 2 too fast        | 16     | Converter            |
| 8, 9   | Leg 1, 2 the wrong way   | 17     | Flash                |
| 10, 11 | Hall sensors of leg 1, 2 | 18     | Firmware too late    |

Kinds, outcomes and reset flags are in hexadecimal numbers, faults in decimal ones.
