# Differences to the original firmware

What is not in this list works as a user of the machine knows it. The page tells what is noticed at the machine and what other parts need to
work with it.

## Better

| Original                                                                                        | This firmware                                                                                                                                                                                                                  |
| ----------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The motor pushes against a block for 9 s                                                        | 0.5 s, at the start of a movement 1 s, then the movement is repeated. A job has at most four movements                                                                                                                         |
| After some faults of the brew unit the program does not go on                                   | The brew unit is parked, and the user takes it out                                                                                                                                                                             |
| A stop can get lost while a coffee drips or is ejected, and at the filter while the tank is out | Commands come first, and a stop acts as soon as it can                                                                                                                                                                         |
| A coffee pot with a dose from about 12.5 g on ends as "too fine" after 5 ml                     | Its flow is measured over 5 s, the time of the pattern                                                                                                                                                                         |
| With old coffee in the brew unit, as after a power cut, there is no rinse after switching on    | The coffee is ejected, then the rinse follows                                                                                                                                                                                  |
| After a pause with an open machine water flows at once, also from a cooler boiler               | After a pause of 10 s or more the boiler heats up first. This takes about 5 s for a coffee and 12 s for the descaling                                                                                                          |
| A coffee after milk or steam begins with hotter water                                           | 14 ml cool and fill the boiler before, through the brew unit that is still open, so that the ground coffee stays dry. With little water in the tank, or if the user ends the milk early, they flow while the brew unit presses |
| Hot water right after steam begins hotter at the open spout                                     | Up to 50 ml cool the boiler through the brew unit first, only above 106 °C                                                                                                                                                     |
| The rinse after switching on ends with cooler water                                             | The boiler heats the whole rinse at 95 °C                                                                                                                                                                                      |
| A block in the first water of a coffee asks for a repair of the water circuit                   | Coffee that closes after the first millilitres is too fine                                                                                                                                                                     |
| Beans that run out during the grinding give a cup of brown water                                | Less than half of the dose asks for beans, once for each coffee                                                                                                                                                                |
| A tank or drawer that is taken out during the grinding ends the coffee                          | The grinder makes the rest of the dose                                                                                                                                                                                         |
| Hot water and milk end when the tank or the drawer is taken out                                 | The rest follows when both are back. Milk gets new steam for it, and less than 2.5 s of it are left out                                                                                                                        |
| Ground coffee in a drink that begins with its water is thrown away                              | The coffee comes first                                                                                                                                                                                                         |
| A brew unit that is longer than the last one is not accepted                                    | After a repair or a cleaning with the tank out the empty stroke is learned anew                                                                                                                                                |
| After the repair of a missing brew unit the machine starts at once                              | The next start measures it before anything is ground                                                                                                                                                                           |
| After a fault in the descaling the machine is ready                                             | Standby, and no program but the descaling starts                                                                                                                                                                               |
| A descaling that goes on with an empty tank takes fresh water for solution                      | It goes on with the question for fresh water. After a power cut only the level of the tank tells this                                                                                                                          |
| The emptying accepts a full tank                                                                | It waits for a low level                                                                                                                                                                                                       |
| The water that a cold coffee gets in addition is hot                                            | It is cold and flows past the boiler                                                                                                                                                                                           |
| With a weak pump the question for water at the end of the solution may not come                 | The slow end of the solution needs 3 pulses in 4 s                                                                                                                                                                             |
| A milk container that is turned with little water in the tank is forgotten                      | The question comes after the refill                                                                                                                                                                                            |

Also in this firmware:

- Steam right after a coffee is as hot as without one, because the heat-up begins at the calculated temperature, and steam has its target
  from the first moment.
- After cold coffee, whose water flows past the boiler, only water through the open boiler valve counts as water of the boiler.
- Steam aims at 156 °C at most and gets no heat above it.
- [safety.md](safety.md) has the protections and the rules that the firmware keeps.

## Safety decisions that you notice

- **Open machine:** pump, grinder and brew unit stop. As in the original, coffee, rinse and water through the brew unit keep the boiler
  warm and their valves open, the other programs turn both off, and the ready machine stops heating only without the grounds container.
  Three minutes after the first pause the valves close, because the guard allows 300 s without flow.
- **Switching off while the machine is open:** a paused coffee or rinse turns the boiler off at once, not when the machine is closed.
- **Coffee and an empty tank:** a coffee pauses when the reserve of the tank is used up, and the rest of its water follows after the refill.
  The water of a long coffee and the coffee after milk wait, too, but nothing waits for the last 10 ml
  of a part. The next coffee or its water still follows. The original ends them early.
- **Rinse after switching on:** it is left out within 14 minutes after the user has turned the machine off, too, if the boiler has 48 °C
  and the coffee was rinsed off. The original does so only after it has turned itself off.
- **Start of another program:** it is refused while one runs. A descaling, an emptying and the rinse of the filter go on with a confirmation
  after a pause.
- **Restart:** the first time the machine is switched on, the brew unit presses once to find old coffee. The original does so only with a
  cold boiler or without a learned stroke.
- **Hot machine:** once the brew unit has lost its heat, about 5 to 17 minutes after the last coffee, the next one is brewed as hot as in a
  warm machine.
- **Grinding time:** the thickness of the last two grindings corrects every dose, by at most 12 % each time. The first grinding below four
  fifths of its thickness teaches nothing.
- **Water filter:** it counts as new after its whole rinse. In the original a stopped one is enough.
- **Filter alarm:** only a machine with a water filter shows it. The user can tell at the display that the filter was taken out.
- **Milk cleaning:** without enough water it does not count, and the reminder stays.
  All of its water passes the milk container, also from a hot boiler. The original cools the boiler through the brew unit first.
- **Questions about the cup:** the machine turns itself off if nobody answers them. In the original the question stays.
- **Rinse before switching off:** a boiler below 40 °C heats up to 50 °C first, for at most 60 s.
- **Display board or its cable fails:** after 0.5 s nothing starts, after 2.5 s the program ends, and after 10 s the machine is in standby.
  The same holds for a display board with other messages and for one whose touch panel does not answer.
- **Faults of the boiler:** they stay until the plug is pulled. Only the 5 ml of cold water during milk still flow, as in the original.
- **Descaling with little solution:** it rinses the circuit, but below 456 ml it does not count, and the reminder stays. After a
  power cut it always counts.
- **Milk reminder:** it stays over standby while the container stays at the outlet, but not over a power cut. A container
  that comes and goes while the auxiliary supply is off still counts as dirty.
- **Auxiliary supply:** the power board turns the supply of flow meter, encoder and accessory off after 10 s in standby.
- **Rinse that was put off:** it follows as soon as tank and grounds container are back in a machine that was turned off without them.
- **Amounts of a drink:** the user sets them in its recipe. The original can also learn them, when the user ends each part.
- **Recipe that needs too much:** a drink starts only if water and grounds container are enough. Only one that needs more than a full tank
  starts and asks for water.
- **Temperature of water:** the boiler follows a model of its own temperature. Coffee and hot water have the target of their setting as far
  as the power of the heater reaches, while the original starts an espresso some degrees above it. The setting of the temperature makes it
  hotter.
- **Boiler:** the firmware calculates with 255 J/K, as measured.
- **Boiler sensor:** it is read with 16 bits.
- **Temperature of steam:** the boiler follows a model of its own temperature here, too. The model ends the heat-up, and the power
  is that which the measured steam takes with any mains.
  Cold foam begins with a boiler of 145 °C like hot milk and has its power, but keeps its target of 135 °C.
- **Power of the heater:** a block of ten half waves hands the rest of its power over to the next one, so
  that the ready boiler keeps its target.
- **Mains below 200 V or above 265 V:** the boiler stays off, and a program waits for its heat.
- **Boiler below 0 °C:** it gets no heat, and a program waits for it.
- **Load that was on for too long:** the machine needs a confirmation.
- **Ready machine whose brew unit cannot go home:** nothing moves or heats until the next command.
- **Used coffee:** the brew unit opens 5 s after the last water, 2 s later than in the original, so that more water leaves the grounds.
- **Hot water:** the pump works 12 of 20 half waves, so that 250 ml flow in about 81 s instead of 95 s. With mains below 215 V
  and a strong pump the water can be some degrees cooler.
- **Water of a long coffee and rinses:** hot water passes the empty brew unit with the pump on for 32 of 40 half waves, as in the rinse
  after switching on.
- **Pressed coffee:** the first water comes 1.5 s after the press if the boiler is ready, 2 s sooner than in the original.
- **Longest milk:** 75 s. The original allows 180 s.
- **Recipes:** most drinks get more coffee or less water. Espresso, coffee, the long coffee and the drinks with hot milk in a glass or cup
  keep their amounts. The amounts of the original are those of its smallest cup.

  | Drink                                           | Original               | Here                             |
  | ----------------------------------------------- | ---------------------- | -------------------------------- |
  | Iced espresso                                   | 60 ml                  | 40 ml                            |
  | Coffee on ice to go                             | 200 ml                 | 150 ml                           |
  | Cold brew to go                                 | 180 ml                 | 150 ml                           |
  | Americano to go                                 | 95 ml and 260 ml water | 70 ml and 285 ml water           |
  | Iced Americano to go                            | 55 ml and 150 ml water | 55 ml and 110 ml water           |
  | Cappuccino, cappuccino mix and flat white to go | 90 ml of coffee        | 70 ml of coffee                  |
  | Latte macchiato and milk coffee to go           | 68 ml of coffee        | 70 ml of coffee                  |
  | Iced latte macchiato and iced milk coffee to go | 49 ml of coffee        | 65 ml, and the milk of the glass |
  | Cold brew latte to go                           | 40 ml of coffee        | 60 ml, and the milk of the glass |
  | Cold milk to go                                 | 15 s of milk           | 18.5 s                           |
  | Iced flat white to go                           | 10 s of milk           | 10.5 s                           |

- **Dose:** it is chosen for each drink, see the [table](protocol.md#drinks). The grinding time of a single dose ends at 43.6 encoder edges,
  about 10.3 g with the usual 237 mg for each edge, so that the strength 5 gives the same as 4.
- **Tea:** the water has 96 °C, for black tea, if nothing else is chosen.
- **Coffee before or after the milk:** the grinder works during the milk only if the brew unit is home and empty.
- **Service:** there is no menu of the service, no test of single loads, no test in the factory and no diagnosis with
  `75` and `7A`. The values that only the service reads, such as those of the last coffee and of the last four descalings, do not change
  any more.
- **Statistics:** a drink with temperatures of its own or to go counts as the drink itself. The counters for sizes, strengths, learned
  amounts and ground coffee do not change any more. Energy, coffee, time and starts have [counters](protocol.md#counters-and-shares)
  instead.
- **Beans:** the display reports few beans while the radio module counts less than its limit, until somebody tells there that the hopper is
  full. The original only reports a drink without
  coffee.
- **Power key and switching off:** the command to switch off does the same as the key. In the original it ends no beverage, and a descaling
  or an emptying begins anew.

## Technical structure

- Rust with Embassy: tasks and interrupts at 64 MHz.
- The display board has a [link of its own](display/update.md) with blocks of 192 bytes and a CRC-32, every 10 ms, and the same messages as
  the radio module. The original firmware of the display board does not work with this firmware.
- Recipes, profiles, beans, favourites and settings are in the EEPROM of the power board, which sends each change to both other boards. In
  the original the display board has the recipes and profiles.
- While the brew unit moves the display shows it cut open, at its measured position, with the coffee that it presses and throws out.
- The display goes from the vessel to the inside of the machine and back in one movement of a [camera](display/firmware.md#camera).
- Films and pages have up to 60 pictures for a second. If a picture takes longer than the display has for it, they have evenly 30.
- The power board does a command once, also if its answer gets lost and the display board repeats it.
- There is no service port. A loader of its own takes [updates](update.md) from the radio module.
- The radio module has a [protocol of its own](protocol.md#radio-module) with 2000000 baud. The original module does not work with this
  firmware. The module can start a drink if remote control is on, and pass updates to the display board. The setting for WLAN only
  sets PC13 and the alarm of a missing module, and there is no reset of it alone. The port stays open, so that updates always work.
- The display board has a [loader and a firmware](display/update.md) of its own. The [firmware](display/firmware.md) has pages of its own in
  German and English, with its own pictures, which the radio module brings. In the standby it turns its light off after 30 s. Remote control
  is one of its settings.
- Two executors: the guard and the loads run even if a program hangs.
- Guard, permits and the age of each demand are separate from the programs. [safety.md](safety.md) has the limits.
- Emptying: the pump blows again only after the brew unit is parked, 3 s later than in the original, and pauses for a moment between its
  jobs.
- Descaling: the brew unit goes home before the rest of the solution flows, not with it.
- The EEPROM has a [format of its own](../crates/settings/README.md), in which a write goes to a free page only. Settings and
  counters of the original are not taken over, see [Flashing](flashing.md#eeprom-of-the-original).
- The state `78` does not exist.
