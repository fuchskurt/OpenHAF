# What is better and what is different

This firmware compared with the original of the De'Longhi Eletta Explore ECAM452. [Differences](docs/differences.md) has all details.

## Original controller

| What       | Designation                                                                                     |
| ---------- | ----------------------------------------------------------------------------------------------- |
| Appliance  | De'Longhi Eletta Explore ECAM452.67.G                                                           |
| Controller | De'Longhi spare part `AS00010614`, power and WLAN board. The print on the board is not recorded |
| Processor  | STM32G070CBT6                                                                                   |
| Display    | Control board with an STM32H7B0VBT6. The print on the board is not recorded                     |
| Not for    | Boards of another spare part, the ECAM450 and other models with a second heater for the steam   |

## Better

| Topic                   | Original                                     | OpenHAF                                                                                 |
| ----------------------- | -------------------------------------------- | --------------------------------------------------------------------------------------- |
| **Safety**              |                                              |                                                                                         |
| Protection              | —                                            | Independent guard with its own measurements                                             |
| Processor hangs         | —                                            | A timer ends each pulse after 0.8 ms                                                    |
| Mains signal fails      | —                                            | All off after 0.13 s                                                                    |
| Stuck boiler sensor     | —                                            | Noticed at any temperature, but not always during steam                                 |
| Steam                   | —                                            | No heat above 156 °C, fault at 160 °C                                                   |
| Water stops             | —                                            | The boiler heats on for at most 3.5 s                                                   |
| Blocked brew unit       | The motor pushes for 9 s                     | 0.5 s, at the start of a movement 1 s                                                   |
| **Coffee and milk**     |                                              |                                                                                         |
| Boiler                  | —                                            | Follows a model of the boiler, power in steps of 1 %                                    |
| Grinding                | —                                            | Corrects every dose                                                                     |
| Coffee on ice to go     | 200 ml of water for one dose                 | 150 ml                                                                                  |
| Beans run out           | A cup of brown water                         | Asks for beans                                                                          |
| Coffee after milk       | Begins with hotter water                     | The boiler is cooled first                                                              |
| Tank or drawer out      | Ends a coffee while it grinds                | Coffee, hot water and milk go on when both are back                                     |
| Used coffee             | The brew unit opens 3 s after the last water | After 5 s, so that the grounds are drier                                                |
| Hot water               | 250 ml in about 95 s                         | About 81 s                                                                              |
| Long coffee, rinse      | —                                            | The pump works 80 % of the time, 120 ml flow 14 to 24 s sooner                          |
| Steam after coffee      | —                                            | As hot as without a coffee before                                                       |
| **Operation**           |                                              |                                                                                         |
| Display                 | Pictures of the maker                        | Films of 21 drinks with the measured level, the others fill a picture                   |
| Movement on the display | —                                            | Up to 60 pictures for a second, evenly 30 if a page takes too long                      |
| Drink keys              | Each key has its drinks                      | The same, and a second press shows all 50                                               |
| Gestures                | —                                            | Back, home, view and quick settings from the edges, a long touch for a favourite        |
| Beans                   | —                                            | Four beans with roast, test espresso and advice for the dial                            |
| Help with the care      | —                                            | A film of each hand movement                                                            |
| Brew unit that moves    | —                                            | An open view of it that follows its measured position                                   |
| Next step of a drink    | —                                            | One movement of a camera from the vessel into the machine and back                      |
| Display in standby      | —                                            | Time and up to 18 tiles of Home Assistant, dark after 15 s to 5 min                     |
| Stop                    | Can get lost while a coffee drips            | Always acts, as soon as it can                                                          |
| Care                    | —                                            | Rings show what is left of filter, grounds container and water, and until the descaling |
| Link to the display     | —                                            | Check value of 32 bits, a command never acts twice                                      |
| Blocked for good        | After some faults the program does not go on | The brew unit is parked, and the user takes it out                                      |
| Settings                | —                                            | Each value is stored twice and repaired at the next start                               |
| Recipes, profiles       | Only on the display                          | In the power board, the same for display and smart home                                 |
| Standby                 | —                                            | Sensors off after 10 s by itself                                                        |
| **Smart home**          |                                              |                                                                                         |
| Connection              | Cloud and app of the maker                   | Local, with ESPHome and Home Assistant                                                  |
| Measurements            | —                                            | Temperature, power, flow, mains, loads and the last fault                               |
| Questions               | Only on the display                          | Also in Home Assistant, such as fresh water while descaling                             |
| Counters                | Cups and maintenance                         | Also energy, ground coffee, hours, starts and water for rinses                          |
| Updates                 | —                                            | By WLAN, and a broken update can be repeated                                            |

## Different

- The boiler starts an espresso at its target, not some degrees above it. The setting of the temperature makes it hotter.
- When the machine is switched on for the first time after a power cut, the brew unit presses once to find old coffee.
- After the plug is put in, the loader waits up to 4 s for an update before the machine starts.
- Coffee on ice, cold brew and most drinks to go have less water for their coffee. A coffee has at most 200 ml if nobody chooses more.
- An iced espresso has 40 ml instead of 60 ml.
- Iced latte macchiato, iced milk coffee, cold brew latte and cold milk to go are larger, as large as in a glass.
- Tea is black with 96 °C if nobody chooses another one.
- A drink to go or with a temperature of its own counts as the drink itself.
- A fault of the boiler stays until the plug is pulled.
- The machine turns itself off if nobody answers a question about the cup.
- Switching off ends a descaling, like the power key. The next start goes on with it.
- WLAN that is off in the settings is only told to the ESP32. Updates work all the same.
- Remote control is a setting of the display.
- An alarm sounds also if the tones are turned off.
- The display tells the amount of descaler, and to empty the vessel before each rinse.
- The display has German and English texts.
- The pictures come over the network. Until they are there the display has plain pages with all functions.
- The mains need 200 V to 265 V for the boiler.

## Missing

- **The original firmware of the display does not work any more.** The display board needs a new firmware, too.
  Without it the screen shows nothing of the machine, and no drink starts, not even by the radio module.
- The recipes, profiles and pictures of the original display are gone with its firmware. The new one has its own.
- Settings and counters of the original are not taken over. Without an EEPROM in its own format the machine works with defaults and
  [stores nothing](docs/flashing.md#eeprom-of-the-original).
- The radio module of the maker, its app and its cloud do not work.
- The machine does not learn the amount of a drink while it flows. The recipe has the amounts.
- There is no menu of the service and no test of single loads.
- The original firmware cannot read the EEPROM any more. Its [way back](docs/flashing.md) needs the backup.
