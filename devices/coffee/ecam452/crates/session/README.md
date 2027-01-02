# ecam-session

Programs of the machine, from standby to a finished beverage.

A `Session` takes the measurements, the report of the actuators and the commands every 10 ms. It returns the demand for the
actuators and the view for the other boards.

- `session`: standby, ready machine, start of the programs and alarms
- `running`: order of the steps, pauses and early ends
- `steps`: steps of coffee, hot water, milk, rinses, cleaning, descaling, filter, filling, emptying and repairs,
  each with its demand and its end
- `ledger`, `statistics`, `meter`: counters that outlast a restart, and their changes for the EEPROM
- `beverage`: recipe as an ordered list of parts
- `chamber`: temperature of the brew unit, which decides about the rinse before a beverage
- `panel`, `grounds`: power key, idle time and content of the grounds container
- `supply`: auxiliary supply

| Code                   | Program                                                                      |
| ---------------------- | ---------------------------------------------------------------------------- |
| `0x01`                 | Drinks: coffee, water and milk, hot or with cold water                       |
| `0x69`                 | Standby                                                                      |
| `0x6A`, `0x6B`         | Switching on and off, each with a rinse if it is needed                      |
| `0x6C`                 | First filling of a new or emptied machine                                    |
| `0x6D`                 | Rinse                                                                        |
| `0x6E`                 | Cleaning of the milk circuit                                                 |
| `0x6F`                 | Descaling. If it is not finished, the next start asks for its rinse          |
| `0x70`, `0x73`, `0x75` | Ways out of a blocked brew unit, a missing brew unit and a dry water circuit |
| `0x71`                 | Activation of the water filter                                               |
| `0x72`                 | Settings of the factory                                                      |
| `0x74`                 | Emptying of the water circuit                                                |
| `0x79`                 | Removal of the brew unit for cleaning                                        |

`Session::record` returns each change of a counter or a setting once, with the numbers and the units of the
[protocol](../../docs/protocol.md#counters-and-shares). Learned grindings and a learned stroke come from the actuators.

`Session::supply` is the auxiliary supply of flow meter, encoder and accessory. It is on while the machine is not in standby, and in standby
for 10 s after the last movement, flow or change for the EEPROM. Switching on and the rinse that was put off wait 120 ms for it.

## Evaporated water

The report of the actuators tells what has evaporated. The volume of a running pump job never changes.

| Next water      | After a loss                                                 | After steam                                                                                                                                               |
| --------------- | ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rinse           | 6 ml more                                                    | 12 ml more                                                                                                                                                |
| Water for a cup | 6 ml more                                                    | At most 50 ml through the brew unit before it, above 106 °C                                                                                               |
| Coffee          | 11 ml while the brew unit presses, if an accessory is fitted | 14 ml through the open brew unit after the milk of the same beverage. Otherwise while the brew unit presses, or with the first water without an accessory |

The first rinse after the filling always has 100 ml.

## Ends

- **Tank or grounds container missing:** pump, grinder and brew unit stop in the same step. Coffee, rinse and water through the brew unit
  hold the boiler warm, with open valves for three minutes. The ready machine heats as long as the grounds container is in place. All
  other programs turn heater and valves off. When both are back, coffee, the grinder, rinses, movements and the ready machine go on by
  themselves. Hot water and milk end. Descaling, emptying and filter wait for a confirmation, and filling, cleaning and the search
  for water ask again. After a pause of 10 s or more the boiler heats up before heated water flows again.
- **Switching on:** the machine waits for the tank, the grounds container and water. If the container is more than 80 % full while the
  water is low, it has to be emptied, too.
- **Fault:** all loads are off in the same step. A brew unit with pressure too early is pressed three times, one without pressure is
  parked for the user. Faults of the boiler last until a restart.
- **Stop:** heater, pump and grinder are off at once. The pressure falls, then the brew unit goes home. A stop without the tank acts when
  it is back. Descaling, emptying, switching on and switching off ignore it.
- **Accessory missing:** the valves close at once and the program ends. Descaling, filter and emptying wait for the spout and a
  confirmation.
- **Display board silent:** after 0.5 s nothing starts, after 2.5 s the program ends, after 10 s the machine is in standby.
- **Time:** a question ends after the time of the settings until the machine turns itself off, and it then does so. The questions of
  descaling, emptying, filter and removal of the brew unit have no end.

`Session::acknowledged` changes when the user has seen a fault. The guard then clears it, except the permanent ones.
