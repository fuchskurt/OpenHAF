# Protocol

The display board and the radio module send the same requests to the power board and get the same answers. They differ in the way of the
bytes and in what they may do.

## Display board

The display board is the master of the SPI, and both boards exchange [blocks](display-update.md#blocks) of 192 bytes. A block has one
message with a kind, a tag and a content.

- The display board repeats a request in each block until it has the answer. The next request has another tag.
- The power board does the request of a tag once and repeats its answer while the blocks have the request. A Hello is never a repetition, and
  after it every tag is a new one. So it is the first request of a display board that has started.
- A request that is unknown or has another length gets no answer.
- It may write all parameters, also the permission for remote control and the identity of the machine. Power and Command need no
  permission. Restart is refused.

Each block of the power board has the first of these that is due:

1. the answer to the last request, while the display board still sends it,
2. a [07](display-update.md#kinds) of the radio module that waits for its answer,
3. the [state](#state) with the kind 40.

A 07 that waits has at least every second block, and the others share the rest.

The valid blocks of the firmware of the display board are its sign of life. Without one for 500 ms nothing starts, see
[Protections](safety.md#limits-of-the-guard). The flag of a touch counts as a user for as long.

## Radio module

The port has 500000 baud, 8 data bits, no parity and one stop bit. A packet is a body between two zeros:

```
00 <kind> <tag> <content> <CRC-32> 00
```

The body has no zeros: a code byte in front of it and in the place of each zero tells the distance to the next one, or to the end (COBS). The
CRC-32/MPEG-2 covers kind, tag and content. A content has at most 180 bytes. Two packets may follow each other at once.

The module numbers its requests with the tag. Each packet is done, also one with the tag of the last. A request that is unknown or has
another length gets no answer.

- **Power** and **Command** only work while the module and remote control are on in the settings. The module cannot turn remote control on
  itself. [A key of the display](../boards/display/README.md) does it.
- **Write** cannot change the identity of the machine, the external numbers 205 to 209.
- **Display** (07) passes up to 180 bytes on to the display board, one request at a time. The answer 87 has the outcome and then up to 179
  bytes of the display board.

The power board sends the [state](#state) with the kind 40 and the tag 0 within 0.1 s after a change of its first 16 bytes, else every second.
It passes each [41](display-update.md#kinds) of the display board on with the tag 0.

PC13 is low while the module is on in the settings. The port stays open while it is off, so that updates of both boards always work. A
module that is on and sends no packet for 120 s is an alarm, until its next packet.

## Requests

An answer has the tag of its request and the kind plus 80. Numbers are little endian, except in a recipe.

| Kind | Request | Content                                          | Answer                                                         |
| ---- | ------- | ------------------------------------------------ | -------------------------------------------------------------- |
| 01   | Hello   |                                                  | Version 2 of these messages, version of the firmware (3), cause of the reset: the bits of RCC_CSR2 from 31 downwards |
| 02   | Restart | `B0 07`                                          | Outcome. The loader takes an [update](update.md) afterwards    |
| 03   | Power   | 0 off, 1 on                                      | Outcome                                                        |
| 04   | Read    | First external number (2), number of values, 1 to 40 | First external number (2), values (4 each)                 |
| 05   | Write   | External number (2), value (4)                   | External number (2), outcome                                   |
| 06   | Beans   | 1 if few are left, else 0                        | Outcome                                                        |
| 07   | Display | Only from the radio module, up to 180 bytes      | Outcome, answer of the display board                           |
| 08   | Command | Function, action, then the recipe as pairs of number and value | Outcome, action, errors of the last recipe       |

| Outcome | Meaning                                                                                     |
| ------- | ------------------------------------------------------------------------------------------- |
| 0       | Done. A command has reached the program                                                     |
| 1       | Refused: not allowed, not valid, or for a restart not in standby or with changes for the EEPROM |
| 2       | Busy: another request waits for the display board                                           |
| 3       | The display board did not answer within 1 s                                                 |

### Commands

The function is the number of the beverage or program, below `7A`. Numbers 1, 9 and 15 of a recipe have values of two bytes, the high one first,
all others have one byte.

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

| Error | Meaning                                       |
| ----- | --------------------------------------------- |
| 0x01  | A value of the recipe is invalid              |
| 0x02  | The tank may not have enough water            |
| 0x04  | No room for the grounds                       |
| 0x10  | The recipe needs more water than a full tank has |

Only the actions 7 and 8 look for the errors above 0x01. The outcome is 0 also with errors. They tell why nothing starts.

A client turns the machine on with the function `6A` and action 1, and off with `6B` and action 1. Function `69` with action 4 is the
deep standby: the auxiliary supply at PB15 turns off after 10 s, until the key for the power or a request to turn on.

## State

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

For the display board more bytes follow, and the alarm for few beans is set while the machine is ready and the
[count](#beans) is low:

| Byte   | Content                                                                                      |
| ------ | -------------------------------------------------------------------------------------------- |
| 36     | Function: `00` start, `69` standby, `6A` switching on, `67` ready, `6B` switching off, `73` needs service, else the running program |
| 37     | Step, 3 waits for the user                                                                   |
| 38     | 1 after action 2, until the next recipe or until the machine turns itself off, else 0        |
| 39–44  | With 1 in byte 38: coffee in ml, milk in 0.1 s and water in ml of this beverage (2 each), else 0 |

## Beans

The machine has no sensor for its beans. The radio module counts them and tells whether few are left. The ready machine then reports the alarm
of byte 5, bit 5, to the display board. The value is not stored and holds for 120 s.

## Parameters

A changed parameter reaches the EEPROM after 0.2 s, but not while a program or an actuator works. Bytes 12 to 15 of the state tell
both boards that a parameter has changed.

The original has no counters for these external numbers:

| Number | Content                                                        |
| ------ | -------------------------------------------------------------- |
| 64000  | Energy of the boiler in Wh, calculated from its power          |
| 64001  | Coffee from the grinder in 0.1 g, from the thickness of the coffee |
| 64002  | Minutes in which the machine was on                            |
| 64003  | How often the machine was switched on                          |
| 64004  | Water for rinses and cleaning in pulses of the flow meter      |
| 64005  | Cups that were brewed with cold water                          |
