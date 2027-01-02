# Protocol

The power board is the centre of the machine: it has the recipes, profiles, beans, favourites and settings. The display board and the radio
module are two clients with the same requests, answers and messages. `crates/messages` has their types and codings.

- A client sends **requests**, and the power board answers each one.
- The power board sends the **state** and **changed values** by itself. No client reads anything again and again.
- The power board passes the kinds 07 and 87 on without a look: updates of the display board, and its [talk](display/module.md) with the
  radio module.

## Display board

The display board is the master of the SPI, and both boards exchange [blocks](display/update.md#blocks) of 192 bytes. A block has one
message with a kind, a tag and a content. The display board repeats its request in each block until it has the answer.

Each block of the power board has the first of these that is due. The one that the last block had waits if another one is due:

1. the answer to the request in the last block,
2. a [07](display/update.md#kinds) of the radio module that waits for its answer, in every second block,
3. [changed values](#changed-values) that have not been sent, or not been acknowledged for 200 ms,
4. the [state](#state).

The valid blocks of the firmware of the display board are its sign of life, once it has acknowledged changed values after its Hello. So a
display board with other messages counts as silent, and so does one whose touch panel does not answer, as it says no Hello. Without a sign
of life for 500 ms nothing starts, see [Protections](safety.md#limits-of-the-guard). Updates and switching off always work. The flag of a
touch counts as a user for as long.

## Radio module

The port has 2000000 baud, 8 data bits, no parity and one stop bit. A packet is a body between two zeros:

```
00 <kind> <tag> <content> <CRC-32> 00
```

The body has no zeros: a code byte in front of it and in the place of each zero tells the distance to the next one, or to the end (COBS).
The CRC-32/MPEG-2 covers kind, tag and content. A content has at most 180 bytes. Two packets may follow each other at once.

The [loader](update.md#messages) of the power board and the firmware with version 2 of these messages have 500000 baud. The module looks for
a firmware with a Hello at both rates in turn, 60 ms each, 2000000 baud first. It does so after its start and after 5 s without a state.
The first packet of the power board gets a Hello at once, as the loader of the display board listens only for 500 ms after the start.
For an update it sends the Restart at the rate of the firmware and everything for the loader at 500000 baud, and then looks for the firmware
again. A firmware with another version in its answer to Hello gets only the requests 01, 02 and 07, which never change.

A request without an answer for 200 ms is repeated with the same tag, at most five times. A 07 has its answer after 1 s at the latest, and a
repeated one has a new tag.

PC13 is low from the start on, while the module is on in the settings, and for 90 s after the start or after it was turned off there. A
module that loses its supply within 60 s after an update of its own goes back to its old firmware. The port stays open while it is off, so
that updates of both boards always work.

## Requests

An answer has the tag of its request and the kind plus 80. Numbers are little endian. `crates/messages/src/request.rs` has them as types.

| Kind | Request | Content                                                       | Answer                                                                                                               |
| ---- | ------- | ------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| 01   | Hello   |                                                               | Version 1 of these messages, version of the firmware (3), cause of the reset: the bits of RCC_CSR2 from 31 downwards |
| 02   | Restart | `B0 07`                                                       | Outcome. The loader takes an [update](update.md) afterwards                                                          |
| 03   | Run     | [Program](#functions)                                         | Outcome                                                                                                              |
| 04   | Act     | 1 confirm or end the current part, 2 more of the same, 3 stop | Outcome                                                                                                              |
| 05   | Set     | Number of the first [value](#settings) (2), values (4 each)   | Outcome                                                                                                              |
| 06   | Beans   | 1 if few are left, else 0                                     | Outcome                                                                                                              |
| 07   | Display | Only from the radio module, up to 180 bytes                   | Outcome, answer of the display board                                                                                 |
| 08   | Brew    | [Key](#recipes) (2), or a whole recipe (4)                    | Outcome                                                                                                              |
| 09   | Recipe  | Key (2)                                                       | Outcome, and with outcome 0 the recipe (4)                                                                           |
| 0A   | Keep    | Recipe (4), or a key (2) for the recipe of the firmware       | Outcome                                                                                                              |

| Outcome | Meaning                                                                               |
| ------- | ------------------------------------------------------------------------------------- |
| 0       | Done. A Run, Act or Brew has reached the program                                      |
| 1       | Not allowed. For a Restart: not in standby, or with changes for the EEPROM            |
| 2       | Another 07 waits for the display board                                                |
| 3       | The display board did not answer within 1 s                                           |
| 4       | A value is not valid                                                                  |
| 5       | No room for another changed recipe                                                    |
| 6       | The machine is not ready for it                                                       |
| 7       | The drink or the program needs another accessory                                      |
| 8       | The tank may not have enough water                                                    |
| 9       | The grounds container has no room                                                     |
| 10      | The ready machine had a fault. It is acknowledged now, and the next request can start |

- **Tags:** the power board does a request of a client once for its tag and repeats the answer while the same tag comes, so a repeated
  Brew makes one drink. A Hello and a 07 are done each time. After a Hello every tag is a new one.
- **Unknown requests:** a request with an unknown kind or another length gets no answer.
- **Display board:** it may do everything but Restart, 07 and a Beans with 1, which are refused. A Beans with 0 tells that somebody has
  filled the hopper up: it ends the alarm of few beans and is counted in the [state](#state).
- **Radio module:** Run, Act and Brew need the permission for remote control, and it cannot give this permission itself. Hello, Restart and
  07 always work.
- **Run:** 6A needs the standby, 6B only a machine that is on, and all others the ready machine. 6E needs a milk container in the cleaning
  position.
- **Act:** it needs a running program, or a fault of the ready machine, which it acknowledges: alarm 6, 9 or 12.
- **Fault of the ready machine:** a Run or Brew has the outcome 10 and acknowledges the fault, so that the next one starts. With a fault
  that only the plug clears it has the outcome 6.
- **Brew:** the first outcome that applies is 4, 6, 7, 8 or 9. Water and grounds count as in
  [the check](../crates/protocol/src/check.rs). A recipe that needs more than a full tank starts and asks for water. An unfinished
  descaling goes on instead of a drink.
- **Display:** its content is an [update of the display board](display/update.md#messages-of-an-update) or a
  [request to its firmware](display/module.md), one at a time.

## State

The state has the kind 40. The radio module gets it within 0.1 s after a change of its first 14 bytes, else every second, and the display
board in each block without another message. Its tag is 1 if this client has said Hello since the start of the power board, else 0. A client
that gets the tag 0 says Hello. The power board forgets the Hello of a display board that is silent for 500 ms, and of a module that is
missing.

| Byte  | Content of the state                                                                                                                                                                                |
| ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0     | [Function](#functions)                                                                                                                                                                              |
| 1     | Number of the [drink](#drinks) that runs, else 0                                                                                                                                                    |
| 2     | Step                                                                                                                                                                                                |
| 3     | Progress in percent. In the descaling 50 is the end of the solution                                                                                                                                 |
| 4     | Question                                                                                                                                                                                            |
| 5     | Accessory: 0 none, 1 water spout, 2 hot milk, 4 hot milk in the cleaning position, 5 not recognised, 6 cold milk, 7 cold milk in the cleaning position                                              |
| 6     | Switches: tank in place, grounds container in place, water low, tank full, brew unit home, brew unit pressed                                                                                        |
| 7     | [Fault](#faults) that is present or not acknowledged, else 0. The value 60 has the last one                                                                                                         |
| 8–11  | Alarms                                                                                                                                                                                              |
| 12    | Loads that are on: motor up, motor home, boiler, pump, grinder, auxiliary supply, valves 1 and 2                                                                                                    |
| 13    | Display board: 0 silent, 1 its loader answers, 2 its firmware answers                                                                                                                               |
| 14–18 | Power of the boiler in percent, frequency of the mains in Hz, flow in 0.1 ml/s while the boiler heats it, last and expected thickness of the coffee                                                 |
| 19–22 | Temperature and target of the boiler in 0.1 °C                                                                                                                                                      |
| 23–32 | Mains voltage in V, position of the brew unit, water of the pump job, water in the tank in ml with the 160 ml below the low level, 0 if it is not known, seconds until the machine turns itself off |
| 33–38 | Coffee in ml, milk in 0.1 s and water in ml of this drink. They stay until the next one starts                                                                                                      |
| 39–42 | Damaged blocks of the display board and damaged packets of the radio module since the start, both wrapping                                                                                          |
| 43    | How often the hopper was filled up at the display since the start, wrapping                                                                                                                         |
| 44–49 | Coffee in ml, milk in 0.1 s and water in ml that the drink that runs gets, 0 for what it does not have. A power board before 0.4.0 does not send them                                               |

Bits begin with the lowest one, and words have two bytes. A later version may add bytes at the end.

### Functions

| Code | Function                                                                            | Run |
| ---- | ----------------------------------------------------------------------------------- | --- |
| `00` | Waits for the mains                                                                 |     |
| `01` | Makes a drink                                                                       |     |
| `67` | Ready                                                                               |     |
| `69` | Standby                                                                             |     |
| `6A` | Switches on, also while the auxiliary supply starts                                 | yes |
| `6B` | Switches off                                                                        | yes |
| `6C` | First filling                                                                       |     |
| `6D` | Rinse                                                                               | yes |
| `6E` | Cleaning of the milk container                                                      | yes |
| `6F` | Descaling                                                                           | yes |
| `70` | Way out of a blocked brew unit                                                      |     |
| `71` | New water filter                                                                    | yes |
| `72` | Settings of the factory. Recipes, profiles and beans are erased, too. Counters stay | yes |
| `73` | Way out of a missing brew unit                                                      |     |
| `74` | Emptying of the water circuit                                                       | yes |
| `75` | Way out of a circuit without water                                                  |     |
| `79` | Removal of the brew unit                                                            | yes |

### Steps

| Step | Meaning                          | Step | Meaning                                                |
| ---- | -------------------------------- | ---- | ------------------------------------------------------ |
| 0    | No program runs                  | 8    | Water rinses or fills the machine                      |
| 1    | The boiler heats up              | 9    | The solution works against the limescale               |
| 2    | The grinder works                | 10   | The pump blows water out, or the boiler dries          |
| 3    | The brew unit moves              | 11   | The pressure falls, the brew unit goes home            |
| 4    | The first water soaks the coffee | 12   | Waits for the user, see the question                   |
| 5    | Coffee flows                     | 13   | The last amount has flowed, and Act 2 gives more of it |
| 6    | Milk flows                       | 14   | The EEPROM takes the changes                           |
| 7    | Water for the cup flows          |      |                                                        |

### Questions

| Question | The program waits for                                                                                        | Act 1 |
| -------- | ------------------------------------------------------------------------------------------------------------ | ----- |
| 0        | Nothing                                                                                                      |       |
| 1        | A confirmation, also after a pause of descaling, emptying and filter                                         | yes   |
| 2        | Fresh water in the tank. A coffee that waits for it goes on by itself                                        | yes   |
| 3        | An empty tank                                                                                                | yes   |
| 4        | An empty cup under the outlet                                                                                | yes   |
| 5        | No cup                                                                                                       | yes   |
| 6        | A full tank and an empty grounds container                                                                   |       |
| 7        | Coffee: beans, or ground coffee                                                                              | yes   |
| 8        | The brew unit, which is behind the tank                                                                      |       |
| 9        | Tank, grounds container or accessory in its place. The program goes on by itself, or asks question 1, 2 or 3 |       |
| 10       | A look at the end of a program that is done                                                                  | yes   |

### Alarms

| Bit | Alarm                       | Bit | Alarm                                |
| --- | --------------------------- | --- | ------------------------------------ |
| 0   | Water low                   | 9   | Brew unit does not move as it should |
| 1   | Grounds container full      | 12  | No water flows                       |
| 2   | Descaling due               | 13  | Tank missing                         |
| 3   | Water filter used up        | 14  | Milk container has to be cleaned     |
| 4   | Coffee ground too fine      | 16  | Tank not full, the usual state       |
| 5   | Few beans                   | 19  | Brew unit missing                    |
| 6   | Service needed              | 20  | Program waits for coffee             |
| 7   | Boiler or its sensor broken | 26  | Radio module silent for 120 s        |
| 8   | Too much coffee             | 29  | EEPROM keeps no changes              |
| 15  | Grounds container missing   |     |                                      |

The machine has no sensor for its beans. The radio module counts them and sends Beans after each Hello and each change. The alarm of few
beans is set for both clients while the machine is ready, until the next report, until somebody has filled the hopper up at the display, or
until the module is missing. The module begins its count anew when byte 43 grows.

### Faults

| Code       | Fault                                             | Code       | Fault                                   |
| ---------- | ------------------------------------------------- | ---------- | --------------------------------------- |
| `01`       | Brew unit missing                                 | `15`, `16` | No water flows                          |
| `02`       | Brew unit blocked                                 | `17`       | Tank empty                              |
| `07`, `08` | Brew unit went too far, or moved too long         | `29`       | Boiler sensor                           |
| `09`       | Brew unit at both ends                            | `2A`       | Boiler does not heat as expected        |
| `0B`, `0C` | Brew unit does not move, or needed too many tries | `40`       | A load was on for too long              |
|            |                                                   | `41`       | Tank is full and empty at the same time |

## Changed values

The power board sends values with the kind 42. Its content has records without a pause between them:

| Bytes  | Content of a record             |
| ------ | ------------------------------- |
| 2      | Number of the first value       |
| 1      | Count                           |
| 4 each | Values with consecutive numbers |

- Each client gets each changed value, also a change that it has asked for itself. After a Hello it gets all values once.
- The tag numbers the messages of a client from 1 to 255 and then from 1 again. The client acknowledges each message with the kind C2, the
  same tag and no content.
- One message at a time waits for its acknowledgement. After 200 ms it comes again with the same tag and the present values, until it is
  acknowledged or the power board forgets the Hello. The client acknowledges and takes each one that it gets.
- A message without a record asks for a sign of life. The radio module gets one after 60 s without a packet of it. A module that is on
  and silent for 120 s is an alarm until its next packet.

All 413 values together have about 1830 bytes, which are 11 or 12 messages.

### Settings

A Set has all values of one row. Another number, count or value has the outcome 4, and nothing changes. The values reach the EEPROM after
0.2 s, but not while a program or an actuator works.

| Number             | Content                                                                                                                                                                                                                      |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 5                  | Water hardness, 0 soft to 3 hard                                                                                                                                                                                             |
| 16                 | Temperature of the coffee, 0 low to 2 high                                                                                                                                                                                   |
| 17                 | Time until the machine turns itself off: 0 for 15 min, 1 for 30 min, 2 for 1 h, 3 for 3 h                                                                                                                                    |
| 18                 | Switches: bit 2 tones, bit 4 saves energy, bit 7 a water filter in the tank. A Set has only these bits, and the others stay. The program for a new filter sets bit 7, and a client clears it for a filter that was taken out |
| 27                 | Radio module: 0 off, 1 on, 3 on with remote control                                                                                                                                                                          |
| 9000               | Byte 0: active profile, 0 to 3. Byte 1: active beans, 1 to 4, or 0 for none. Byte 2: brightness of the display, 10 to 100 %, or 0 for 100 %. Byte 3: [display](#settings)                                                    |
| 9048 + 6 × profile | Name (4 values), favourites (2 values). One profile after the other, each in six values                                                                                                                                      |
| 9072 + 6 × place   | Name (4 values), what the beans change, good cup. Four places for beans, each in six values                                                                                                                                  |

- A **name** has up to 16 bytes of UTF-8 without control characters, zeros behind them. The first byte is the lowest one of the first value.
  A profile without a name shows its number, and beans without a name are a free place, which cannot stay active.
- The **favourites** have a bit for each drink, drink 1 in bit 0 of the first value and drink 33 in bit 0 of the second one.
- **Beans change:** byte 0 is the dial of the grinder, 1 to 7, or 0 for none. Nothing but the user turns this dial. Byte 1 is the
  temperature of the coffee plus 1, or 0 for that of the settings. Byte 2 is the change of the strength: 0 none, 1 one step stronger, 2 one
  step weaker. Byte 3 is the roast, which changes no recipe: 0 not known, 1 light, 2 medium, 3 dark.
- The **good cup** is the last test espresso that the user has liked: time in which its 40 ml flowed in 0.1 s without the first water (2),
  thickness of the pressed coffee as in the state (1), 0. All four are 0 without one.
- **Display**, byte 3 of the value 9000:

| Bits | Content                                                                                                             |
| ---- | ------------------------------------------------------------------------------------------------------------------- |
| 0    | 1 for English, 0 for German                                                                                         |
| 1    | Soft tones. The bit 2 of the value 18 turns all tones off                                                           |
| 2    | Free                                                                                                                |
| 3, 4 | Time until the display is dark in the standby: 0 for 15 s, 1 for 30 s, 2 for 1 min, 3 for 5 min                     |
| 5–7  | Brightness in the standby: 0 as by day, 1 to 7 for 10, 15, 20, 30, 40, 60 and 80 %, but never above that of the day |

A client keeps all bits and bytes that it does not change. In a machine that has never stored them roast, good cup and byte 3 are 0.

The values 9001 to 9047 are the [changed recipes](#recipes) in no order, 0 for a free place. Only Keep writes them. After a change a client
asks for the recipe that it shows.

### Counters and shares

These values can only be read. A pulse of the flow meter is 8/17 ml of water, and 1/9 ml with steam. All water together has a mean of 0.4
ml.

| Number           | Content                                                                                                                                                   |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 19               | Learned content of the tank in ml from the full level on, with the 160 ml below the low level: number of the values in the bits 12 to 15, their sum below |
| 20, 21           | Grounds container: content in percent, portions that still fit                                                                                            |
| 22, 30           | Limescale and water filter in percent                                                                                                                     |
| 60               | Last fault                                                                                                                                                |
| 500–504          | Serial number, 19 ASCII bytes, the highest byte of each value first                                                                                       |
| 1000, 1001       | Counters of the limescale and of the grounds container, which is full at 562                                                                              |
| 1002, 1003       | Descalings, all water in pulses                                                                                                                           |
| 1004, 1005       | New water filters, pulses through the filter, which is used up at 100000                                                                                  |
| 1007             | Drinks since the descaling became due                                                                                                                     |
| 1010, 1013, 1014 | Cleanings of the milk container, rinses, cleanings of the brew unit                                                                                       |
| 2000–2004        | Drinks: coffee without milk, with milk, hot water, milk alone, black coffee                                                                               |
| 2009–2013        | Espresso, coffee, long coffee, doppio, americano                                                                                                          |
| 2014–2020        | Cappuccino, latte macchiato, caffelatte, flat white, espresso macchiato, hot milk, cappuccino doppio                                                      |
| 2023, 2029, 2041 | Hot water, tea, drinks to go                                                                                                                              |
| 3004–3006        | Pulses: coffee without milk and its water, coffee of drinks with milk, steam                                                                              |
| 4000             | Iced drinks                                                                                                                                               |
| 4002, 4003       | Cups of the first profile, cups of the other ones                                                                                                         |
| 7026, 7027       | Hot and cold brewings since the last cleaning of the brew unit                                                                                            |
| 8000             | Energy of the boiler in Wh, calculated from its power                                                                                                     |
| 8001             | Coffee from the grinder in 0.1 g, from the thickness of the coffee                                                                                        |
| 8002, 8003       | Minutes in which the machine was on, how often it was switched on                                                                                         |
| 8004             | Water for rinses and cleaning in pulses                                                                                                                   |
| 8005             | Cups that were brewed with cold water                                                                                                                     |

All other values are internal ones of the power board, and a client ignores them.

## Recipes

A key has two bytes and names a recipe by drink, profile and size. A recipe has four bytes, in the messages and in the EEPROM:

| Byte | Bits | Key                              | Recipe                                                                                                                                                |
| ---- | ---- | -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | 0–5  | Number of the drink, 1 to 50     | The same                                                                                                                                              |
|      | 6–7  | Profile, 0 to 3                  | The same                                                                                                                                              |
| 1    | 0–1  | Size: 0 small, 1 medium, 2 large | The same                                                                                                                                              |
|      | 2–4  | 0                                | Strength: 0 without beans, 1 to 5 for an order of 7.5, 8.5, 9.5, 10.5 and 11.4 g, 6 for 14 g                                                          |
|      | 5–7  | 0                                | Tea: 0 green with 78 °C, 1 white with 86 °C, 2 oolong with 91 °C, and with 96 °C 3 black, 4 fruit, 5 herbs, 6 rooibos, 7 mint. 0 for all other drinks |
| 2    |      |                                  | Coffee of each brewing in ml, 20 to 250, or 0 for a drink without it                                                                                  |
| 3    |      |                                  | Milk in steps of 0.5 s, 6 to 150, or water in steps of 5 ml, 4 to 100, or 0 for a drink without them                                                  |

- A drink has coffee, milk or water only if its recipe of the firmware has them.
- The strength 6 is the only one of the 2x Espresso and the two drinks with doppio. The strength 0 of a drink with coffee is for coffee that
  is already ground. These three, the pots and cold brew do not have it.
- The size of a pot is the number of its brewings: 2, 3 or 4.
- The power board has room for 47 changed recipes of all profiles and sizes. A recipe that is equal to that of the firmware needs none.
- The active beans shift the strengths 1 to 5 by one step when the drink starts. The recipe stays as it is.

## Drinks

The table has the medium size. A small one has three quarters, and a large one four thirds, rounded to 5 ml and 0.5 s. A large one is one
strength stronger, up to 5, but not a pot. `crates/messages/src/drink.rs` has the table, and only the power board uses its amounts: a client
asks with Recipe.

A large drink with one of the strengths 1 to 5 has a limit. The user can choose more up to 250 ml of coffee.

| Large drink               | Most coffee | Reason                                                        |
| ------------------------- | ----------- | ------------------------------------------------------------- |
| With milk or water        | 80 ml       | From 81 ml on the boiler is less hot                          |
| Hot without milk or water | 200 ml      | At most 20 ml for each gram that is ground                    |
| Coffee on ice             | 180 ml      | The ice thins it: hot coffee melts about its own weight of it |
| Cold brew                 | 180 ml      | At most 18 ml for each gram that is ground                    |

The grinding of a single dose ends at about 10.3 g. The strength 5 therefore gives the same coffee as 4, and a large drink has more only if
the medium one has a strength below 4.

The water of a coffee has at most 320 ml, so that an Americano fits into a travel mug of 470 ml.

| Number | Key   | Drink                | Coffee, strength | Milk or water       | Accessory   |
| ------ | ----- | -------------------- | ---------------- | ------------------- | ----------- |
| 1      | Hot   | Espresso             | 40 ml, 4         |                     |             |
| 2      | Hot   | 2x Espresso          | 80 ml, 6         |                     |             |
| 3      | Hot   | Kaffee               | 180 ml, 5        |                     |             |
| 4      | Hot   | Langer Kaffee        | 160 ml, 5        |                     |             |
| 5      | Hot   | Doppio               | 120 ml, 6        |                     |             |
| 6      | Hot   | Americano            | 40 ml, 4         | 110 ml water        |             |
| 7      | Hot   | Kaffeekanne          | 3 × 125 ml, 3    |                     |             |
| 8      | Hot   | Cappuccino           | 65 ml, 3         | 20.5 s milk         | Hot milk    |
| 9      | Hot   | Latte Macchiato      | 60 ml, 3         | 32 s milk           | Hot milk    |
| 10     | Hot   | Milchkaffee          | 60 ml, 4         | 43.5 s milk         | Hot milk    |
| 11     | Hot   | Flat White           | 60 ml, 5, first  | 28 s milk           | Hot milk    |
| 12     | Hot   | Espresso Macchiato   | 30 ml, 3         | 6 s milk            | Hot milk    |
| 13     | Hot   | Cappuccino Doppio    | 100 ml, 6        | 18.5 s milk         | Hot milk    |
| 14     | Hot   | Cappuccino Mix       | 65 ml, 3, first  | 20.5 s milk         | Hot milk    |
| 15     | Hot   | Cortado              | 40 ml, 3, first  | 7 s milk            | Hot milk    |
| 16     | Hot   | Heiße Milch          |                  | 44 s milk           | Hot milk    |
| 17     | Hot   | Heißwasser           |                  | 150 ml water        | Water spout |
| 18     | Hot   | Tee                  |                  | 150 ml water, 96 °C | Water spout |
| 19     | Cold  | Kaffee auf Eis       | 100 ml, 5        |                     |             |
| 20     | Cold  | Espresso auf Eis     | 40 ml, 4         |                     |             |
| 21     | Cold  | Eis-Americano        | 40 ml, 4         | 90 ml water         |             |
| 22     | Cold  | Eis-Cappuccino       | 65 ml, 4         | 9.5 s milk          | Cold milk   |
| 23     | Cold  | Eis-Cappuccino Mix   | 65 ml, 4, first  | 9.5 s milk          | Cold milk   |
| 24     | Cold  | Eis-Latte Macchiato  | 65 ml, 4         | 14.5 s milk         | Cold milk   |
| 25     | Cold  | Eis-Milchkaffee      | 65 ml, 4, first  | 17 s milk           | Cold milk   |
| 26     | Cold  | Eis-Flat White       | 60 ml, 4, first  | 10.5 s milk         | Cold milk   |
| 27     | Cold  | Kalte Milch          |                  | 18.5 s milk         | Cold milk   |
| 28     | Cold  | Cold Brew            | 120 ml, 5        |                     |             |
| 29     | Cold  | Cold Brew Espresso   | 60 ml, 5         |                     |             |
| 30     | Cold  | Cold Brew Kanne      | 3 × 120 ml, 5    |                     |             |
| 31     | Cold  | Cold Brew Latte      | 60 ml, 5         | 16 s milk           | Cold milk   |
| 32     | Cold  | Cold Brew Cappuccino | 60 ml, 5, first  | 9 s milk            | Cold milk   |
| 33     | To go | Americano            | 70 ml, 5         | 285 ml water        |             |
| 34     | To go | Cappuccino           | 70 ml, 5         | 31 s milk           | Hot milk    |
| 35     | To go | Cappuccino Mix       | 70 ml, 5, first  | 27.5 s milk         | Hot milk    |
| 36     | To go | Latte Macchiato      | 70 ml, 4         | 34 s milk           | Hot milk    |
| 37     | To go | Milchkaffee          | 70 ml, 4         | 47 s milk           | Hot milk    |
| 38     | To go | Flat White           | 70 ml, 5, first  | 39 s milk           | Hot milk    |
| 39     | To go | Heiße Milch          |                  | 44.5 s milk         | Hot milk    |
| 40     | To go | Kaffee auf Eis       | 150 ml, 5        |                     |             |
| 41     | To go | Eis-Americano        | 55 ml, 5         | 110 ml water        |             |
| 42     | To go | Eis-Cappuccino       | 65 ml, 4         | 9.5 s milk          | Cold milk   |
| 43     | To go | Eis-Cappuccino Mix   | 65 ml, 4, first  | 9.5 s milk          | Cold milk   |
| 44     | To go | Eis-Latte Macchiato  | 65 ml, 4         | 14.5 s milk         | Cold milk   |
| 45     | To go | Eis-Milchkaffee      | 65 ml, 4, first  | 17 s milk           | Cold milk   |
| 46     | To go | Eis-Flat White       | 60 ml, 4, first  | 10.5 s milk         | Cold milk   |
| 47     | To go | Kalte Milch          |                  | 18.5 s milk         | Cold milk   |
| 48     | To go | Cold Brew            | 150 ml, 5        |                     |             |
| 49     | To go | Cold Brew Latte      | 60 ml, 5         | 16 s milk           | Cold milk   |
| 50     | To go | Cold Brew Cappuccino | 60 ml, 5, first  | 9.5 s milk          | Cold milk   |

"First" tells that the coffee comes before the milk.
