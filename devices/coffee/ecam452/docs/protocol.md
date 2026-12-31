# Protocol

## Frames

| Byte     | Content                                                          |
| -------- | ---------------------------------------------------------------- |
| 0        | Head                                                             |
| 1        | Length of the frame without this first byte                      |
| 2 …      | Content                                                          |
| last     | Check: CRC-16/CCITT with start 0x1D0F, high byte first, or XOR with start 0x55 |

| Head              | Use                                                         | Check |
| ----------------- | ----------------------------------------------------------- | ----- |
| `F0`              | Control board, both directions                              | CRC   |
| `0B`, answer `B0` | Inside of a frame of the control board: a question of its own | CRC |
| `0D`, answer `D0` | Inside of a frame of the control board: a request of the radio module, or a question | CRC |

## Control board

The control board is the master of the SPI. It clocks its request and at the same time the answer to its last request. The exchange ends
after the longer of both frames. Byte 2 of a request is its type:

| Type | Content                                                                     |
| ---- | --------------------------------------------------------------------------- |
| 0, 1 | Poll. Byte 3 is not 0 while somebody uses the machine                       |
| 2    | Command, action, then the recipe as pairs of number and value                |
| 3    | Another frame inside: an answer for the radio module, or a question about settings |

The status frame `F0 11 01` answers types 0 to 2:

| Byte  | Content                                                                    |
| ----- | -------------------------------------------------------------------------- |
| 3     | Function: `00` start, `69` standby, `6A` switching on, `67` ready, `6B` switching off, else the running program |
| 4     | Action of the last command, once                                           |
| 5     | Step, 3 waits for the user                                                 |
| 6–9   | Alarms. Byte 9: bit 2 for a missing radio module, bit 5 for an EEPROM that keeps no changes |
| 10–12 | Inputs                                                                     |
| 13    | Accessory                                                                  |
| 14    | Progress in percent                                                        |
| 15    | Errors of the last recipe, already in the answer with its action. 0x01: a value is invalid, 0x02: the tank may not have enough water, 0x04: no room for the grounds, 0x10: more water than a full tank has |
| 16–24 | Only after action 2: learned coffee, milk and water, each a number and two bytes. They stay until the next recipe or until the machine turns itself off |
| 35     | What the program waits for: 0 nothing, 1 a confirmation, 2 fresh water in the tank, 3 an empty tank, 4 an empty cup, 5 no cup, 6 a full tank and an empty grounds container, 7 coffee, 8 a look at the brew unit behind the tank, 9 tank, grounds container or accessory in its place |

The power board repeats its last answer after an exchange that breaks off or has a wrong check value, for at most
about 1 s. Then it sends its present status. A control board that is silent for
500 ms counts as absent.

Actions of a command:

| Action | Meaning                                      |
| ------ | -------------------------------------------- |
| 1      | Start. Only an invalid recipe is refused     |
| 2      | Start, and let the user end each part        |
| 3      | More of the same                             |
| 4      | Confirm, or end the current part             |
| 5      | Stop                                         |
| 7      | Only check the recipe                        |
| 8      | Start only without the errors 0x01 to 0x04   |
| 9      | Leave the rinse of the brew unit out         |

After a change of settings the power board sends the notice `0C .. EC F0` with a bit for each setting, up to five times every 500 ms,
until the control board answers `EC F0` with the bits that it has seen.

## Radio module

The port has 500000 baud, 8 data bits, no parity and one stop bit. A packet is a body between two zeros:

```
00 <kind> <tag> <content> <CRC-32> 00
```

The body has no zeros: a code byte in front of it and in the place of each zero tells the distance to the next one, or to the end (COBS). The
CRC-32/MPEG-2 covers kind, tag and content. A content has at most 180 bytes. Numbers are little endian. Two packets may follow
each other at once.

The module numbers its requests with the tag, and the answer has the same tag and the kind plus 80.

| Kind | Request | Content                                          | Answer                                                         |
| ---- | ------- | ------------------------------------------------ | -------------------------------------------------------------- |
| 01   | Hello   |                                                  | Version 1 of these messages, version of the firmware (3), cause of the reset: the bits of RCC_CSR2 from 31 downwards |
| 02   | Restart | `B0 07`                                          | Outcome. The loader takes an [update](update.md) afterwards    |
| 03   | Power   | 0 off, 1 on                                      | Outcome                                                        |
| 04   | Read    | First external number (2), number of values, 1 to 40 | First external number (2), values (4 each)                 |
| 05   | Write   | External number (2), value (4)                   | External number (2), outcome                                   |
| 06   | Beans   | 1 if few are left, else 0                        | Outcome                                                        |
| 07   | Display | Operation, data                                  | Outcome, operation and data of the control board               |

| Outcome | Meaning                                                                                     |
| ------- | ------------------------------------------------------------------------------------------- |
| 0       | Done                                                                                        |
| 1       | Refused: not allowed, not valid, or for a restart not in standby or with changes for the EEPROM |
| 2       | Busy: another request waits for the control board                                           |
| 3       | The control board did not answer within 500 ms                                              |

A request that is unknown or has another length gets no answer.

- **Power** only works while remote control is on in the settings, which the module cannot turn on itself.
- **Write** cannot change the identity of the machine, the external numbers 205 to 209.
- **Display** passes an operation with the subcode `F0` on, such as `83` for a recipe, one at a time. `E8`, `E9`, `ED` and `EF` get
  no answer from the control board, so they are done at once.

The power board sends two messages by itself, with the tag 0:

| Kind | Message | Content                                                              |
| ---- | ------- | -------------------------------------------------------------------- |
| 40   | State   | See below. Within 0.1 s after a change of the first 16 bytes, else every second |
| 41   | Notice  | Operation, subcode and data that the control board sent without a request |

| Byte   | Content of the state                                                                         |
| ------ | -------------------------------------------------------------------------------------------- |
| 0      | Accessory                                                                                    |
| 1      | Switches: water spout, brew unit pressed, brew unit not home, grounds container missing, tank missing, -, water low, tank full |
| 2–4    | State, step, progress in percent                                                             |
| 5–8    | Alarms. Byte 8: bit 2 for a missing module, bit 5 for an EEPROM that keeps no changes          |
| 9      | Fault, else the last one                                                                     |
| 10, 11 | Loads that are on: motor up, motor home, boiler, pump, grinder, -, valves 1 and 2, then in the highest bit the auxiliary supply |
| 12–15  | Number that differs after a change of a parameter                                            |
| 16–20  | Power of the boiler in percent, frequency of the mains, flow in 0.1 ml/s while the boiler heats it, last and expected thickness of the coffee |
| 21–24  | Temperature and target of the boiler in 0.1 °C                                               |
| 25–34  | Voltage, position of the brew unit, volume of the pump job, water left in the tank in ml, seconds until the machine turns itself off |
| 35     | What the program waits for: 0 nothing, 1 a confirmation, 2 fresh water in the tank, 3 an empty tank, 4 an empty cup, 5 no cup, 6 a full tank and an empty grounds container, 7 coffee, 8 a look at the brew unit behind the tank, 9 tank, grounds container or accessory in its place |

PC13 is low while the module is on in the settings. A module without a packet for 120 s is an alarm, until its next
packet.

## Beans

The machine has no sensor for its beans. The radio module counts them and tells whether few are left. The ready machine then reports the alarm of byte 6, bit 5, to the control board, which shows a message that the
user can cancel. The value is not stored and holds for 120 s.

## Parameters

The control board writes parameters by their external number with `90 0F`, and reads at most 34 with `95 0F`, `A1 0F` and `A2 0F`. A changed parameter reaches the EEPROM after 0.2 s,
but not while a program or an actuator works.

The original has no counters for these external numbers:

| Number | Content                                                        |
| ------ | -------------------------------------------------------------- |
| 64000  | Energy of the boiler in Wh, calculated from its power          |
| 64001  | Coffee from the grinder in 0.1 g, from the thickness of the coffee |
| 64002  | Minutes in which the machine was on                            |
| 64003  | How often the machine was switched on                          |
| 64004  | Water for rinses and cleaning in pulses of the flow meter      |
| 64005  | Cups that were brewed with cold water                          |
