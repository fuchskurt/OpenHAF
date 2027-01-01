# Differences to the original firmware

Everything that is not in this list follows the original: programs, amounts, temperatures, questions, waiting times, codes and stored
values.

## Faults that are gone

| Original | This firmware |
| --- | --- |
| Pump, grinder, motor, relays and valves stay on for good if the signal of the zero crossing fails | All off after 0.13 s, by the clock |
| An interrupt ends the pulse of the boiler. A processor that hangs leaves it on for up to 0.5 s | A timer ends each pulse after 800 µs |
| "Off" takes the boiler up to 100 ms | It works from the next half wave on |
| A sensor that is stuck above 35 °C is not noticed, and the boiler heats for good | The guard compares heat and temperature at any temperature |
| Steam has no limit of the temperature, and a hot boiler heats up to 163 °C | The heat-up aims at 156 °C at most, no heat for steam above 156 °C, and a fault at 160 °C. A sensor that sticks during steam is still a risk, see [safety.md](safety.md) |
| The boiler goes on heating for up to 5 s after the water has stopped | 0.5 s and the pause of the pump pattern, at most 3.5 s |
| Heating up ends by time only | The sensor ends it at the target, too |
| Old readings stay in use if the converter stops | All off after 0.3 s |
| The service mode heats with a broken sensor | There is no service mode |
| For a moment both relays of the motor are on when it turns | One relay at most, with a pause of 50 ms |
| The motor pushes against a block for 9 s | 0.5 s, at the start of a movement 1 s, then the movement is repeated. A job has at most four movements |
| After a block, both switches at once or too many movements the program waits for good | The brew unit is parked, and the user takes it out |
| The pump has no time limit | 180 s without flow or at most 1818 ml, and 180 s for steam |
| The last job with solution in the descaling ends after 949 ml, and the rest of the solution counts as rinse water | It ends when the solution is used up |
| Crashes and errors of the setup leave the loads as they are | All off at once, then a restart |
| The watchdog is fed without a check | Only while all critical tasks run |
| The length of a telegram of the radio module is not checked | A wrong one is rejected |
| The radio module can switch single loads | No request switches a single load |
| The radio module can change the serial number and the counters | No request can |
| A stop is lost while another telegram waits, while a coffee drips or is ejected, and at the filter while the tank is out | Commands come first, and a stop acts as soon as it can |
| A recipe is valid if its last value is valid, and a new one overwrites the running one | Every value is checked, and the running recipe stays |
| A repeated command may start a beverage with another action | Each request has one meaning and is done once |
| Unknown telegrams make the answers longer and longer | All blocks have the same length, and an unknown request has no answer |
| After a false edge of the clock or a rejected byte the SPI of the control board starts anew after 2 ms, also in the middle of a telegram | It starts anew after each block, and after 10 to 15 ms without a byte in one that has begun |
| Any first position counts as the learned stroke of the brew unit | Only one that an empty unit can have |
| An EEPROM that cannot be read is overwritten with defaults | It is left alone, and an alarm is shown |
| A coffee pot with a dose from about 12.5 g on always ends as "too fine" after 5 ml, because its flow is measured over the pause of the pump | It is measured over 5 s, the time of the pattern |
| Old coffee in the brew unit, as after a power cut, leaves the rinse after switching on out | The coffee is ejected, then the rinse follows |
| After a pause with an open machine water flows at once, through coffee with a boiler that is up to 20 K cooler, in the descaling with a cold one | After a pause of 10 s or more the boiler heats up first. This takes about 5 s for a coffee and 12 s for the descaling |
| The drying of the emptying goes on with the rest of its time after a pause, also with a cold boiler | The boiler heats up first |
| After cold coffee, whose water flows past the boiler, the next steam reckons with a full boiler and heats a good machine far beyond its target | Only water through the open boiler valve counts as water of the boiler |
| A coffee after milk or steam gets its first water from a boiler of about 130 °C | 14 ml cool and fill the boiler before, through the brew unit that is still open, so that the ground coffee stays dry. With little water in the tank, or if the user ends the milk early, they flow while the brew unit presses |
| Hot water right after steam starts at about 130 °C at the open spout | Up to 50 ml cool the boiler through the brew unit first, only above 106 °C |
| The rinse after switching on ends with cooling water, and the machine is ready with a boiler of about 73 °C | The boiler heats the whole rinse at 95 °C |
| Steam right after a coffee begins with a boiler that is about 6 K too cool, as its sensor still shows the coffee | The heat-up begins at the calculated temperature |
| The first second of the steam has no heat | It has its target from the first moment |
| A block in the first water of a coffee asks for a repair of the water circuit | Coffee that closes after the first millilitres is too fine |
| Beans that run out during the grinding give a cup of brown water | Less than half of the dose asks for beans, once for each coffee |
| A tank or drawer that is taken out during the grinding ends the coffee | The grinder makes the rest of the dose |
| Hot water and milk end when the tank or the drawer is taken out | The rest follows when both are back. Milk gets new steam for it, and less than 2.5 s of it are left out |
| Ground coffee in a drink that begins with its water is thrown away | The coffee comes first |
| A brew unit that is longer than the last one is never accepted | After a repair or a cleaning with the tank out the empty stroke is learned anew |
| After the repair of a missing brew unit the machine starts without a look at it | The next start measures it before anything is ground |
| A fault in the descaling leads to the ready machine, with solution in the circuit | Standby, and no program but the descaling starts |
| A descaling that goes on with an empty tank pumps fresh water as solution, also after its rinse has begun | It goes on with the question for fresh water. After a power cut only the level of the tank tells this |
| The emptying accepts a full tank and pumps water instead of air | It waits for a low level |
| The water that a cold coffee gets in addition has 96 °C | It is cold and flows past the boiler |
| The slow end of the solution needs 3 pulses in 2 s, which a weak pump cannot give. The question for water then never ends | It has 4 s |
| An emptying that is broken off leaves a dry boiler that the next start heats | The machine counts as empty before the pump blows |
| A milk container that is turned with little water in the tank is forgotten | The question comes after the refill |

## Safety decisions that you notice

- **Open machine:** pump, grinder and brew unit stop. As in the original, coffee, rinse and water through the brew unit keep the boiler
  warm and their valves open, the other programs turn both off, and the ready machine stops heating only without the grounds container.
  Three minutes after the first pause the valves close, because the guard allows 300 s without flow. The original keeps them open.
- **Switching off while the machine is open:** a paused coffee or rinse turns the boiler off at once. The original keeps it warm until the
  machine is closed.
- **Coffee and an empty tank:** a coffee pauses when the reserve of the tank is used up, and the rest of its water follows after the refill.
  The water of a long coffee and the coffee after milk wait, too, but nothing waits for the last 10 ml
  of a part. The next coffee or its water still follows. The original ends them early.
- **Rinse after switching on:** it is left out within 14 minutes after the user has turned the machine off, too, if the boiler has 48 °C
  and the coffee was rinsed off. The original does so only after it has turned itself off.
- **Start of another program:** it is refused while one runs. A descaling, an emptying and the rinse of the filter go on with a confirmation
  after a pause.
- **Restart:** the first time the machine is switched on, the brew unit presses once to find old coffee. The original does so only with a cold
  boiler or without a learned stroke.
- **Hot machine:** once the brew unit has lost its heat, about 5 to 17 minutes after the last coffee, the next one is brewed as hot as in a
  warm machine. The original looks at the boiler only.
- **Grinding time:** the thickness of the last two grindings corrects every dose, by at most 12 % each time. The original corrects only a dose
  that is the same as the last one, and always rounds down. The first grinding below four fifths of its thickness teaches nothing.
- **Water filter:** it counts as new after its whole rinse. In the original one that was stopped is enough.
- **Filter alarm:** only a machine with a water filter shows it. The user can tell at the display that the filter was taken out.
- **Milk cleaning:** without enough water it does not count, and the reminder stays.
  All of its water passes the milk container, also from a hot boiler. The original cools the boiler through the brew unit first.
- **Questions about the cup:** the machine turns itself off if nobody answers them. The original keeps the boiler hot for good.
- **Rinse before switching off:** a boiler below 40 °C heats up to 50 °C first, for at most 60 s. The original rinses with any
  temperature.
- **Display board or its cable fails:** after 0.5 s nothing starts, after 2.5 s the program ends, and after 10 s the machine is in standby.
  The same holds for a display board with other messages and for one whose touch panel does not answer. The original goes on with the
  program.
- **Faults of the boiler:** they stay until the plug is pulled. Only the 5 ml of cold water during milk still flow, as in the original.
- **Descaling with little solution:** it rinses the circuit, but below 456 ml it does not count, and the reminder stays. After a
  power cut it always counts.
- **Milk reminder:** it stays over standby while the container stays at the outlet, but not over a power cut. A container
  that comes and goes while the auxiliary supply is off still counts as dirty.
- **Auxiliary supply:** the power board turns the supply of flow meter, encoder and accessory off after 10 s in standby. In the original
  the display board asks for it.
- **Rinse that was put off:** it follows as soon as tank and grounds container are back in a machine that was turned off without them.
- **Amounts of a drink:** the user sets them in its recipe. The original can also learn them, when the user ends each part.
- **Recipe that needs too much:** a drink starts only if water and grounds container are enough. Only one that needs more than a full tank
  starts and asks for water.
- **Temperature of water:** the boiler follows a model of its own temperature instead of its late sensor. Coffee and hot water have
  the target of their setting as far as the power of the heater reaches, while the original starts an espresso some degrees above it. The setting of the
  temperature makes it hotter.
- **Boiler:** the firmware calculates with 255 J/K, as measured. The original has 365 J/K.
- **Boiler sensor:** it is read with 16 bits instead of 10.
- **Temperature of steam:** the boiler follows a model of its own temperature here, too. The model ends the heat-up, and the power
  is that which the measured steam takes with any mains.
  Cold foam begins with a boiler of 145 °C like hot milk and has its power, but keeps its target of 135 °C.
- **Power of the heater:** a block of ten half waves hands the rest of its power over to the next one. The original only has steps of 20 %, so
  its ready boiler stays some degrees below its target.
- **Mains below 200 V or above 265 V:** the boiler stays off, and a program waits for its heat. The original heats at any voltage.
- **Boiler below 0 °C:** it gets no heat, and a program waits for it. The original heats it.
- **Load that was on for too long:** the machine needs a confirmation.
- **Ready machine whose brew unit cannot go home:** nothing moves or heats until the next command.
- **Used coffee:** the brew unit opens 5 s after the last water, 2 s later than in the original, so that more water leaves the grounds.
- **Hot water:** the pump works 12 of 20 half waves instead of 10, so that 250 ml flow in about 81 s instead of 95 s. With mains below 215 V
  and a strong pump the water can be some degrees cooler.
- **Water of a long coffee and rinses:** hot water passes the empty brew unit with the pump on for 32 of 40 half waves, as in the rinse
  after switching on, instead of 10 of 20.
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

- **Dose:** it is chosen for each drink, see the [table](protocol.md#drinks). The grinding time of a single dose ends at 43.6 encoder edges, about
  10.3 g with the usual 237 mg for each edge, so that the strength 5 gives the same as 4.
- **Tea:** the water has 96 °C, for black tea, if nothing else is chosen.
- **Coffee before or after the milk:** the grinder works during the milk only if the brew unit is home and empty.
- **Service:** there is no menu of the service, no test of single loads, no test in the factory and no diagnosis with
  `75` and `7A`. The values that only the service reads, such as those of the last coffee and of the last four descalings, do not change
  any more.
- **Statistics:** a drink with temperatures of its own or to go counts as the drink itself. The counters for sizes, strengths, learned amounts
  and ground coffee do not change any more. Energy, coffee, time and starts have [counters](protocol.md#counters-and-shares) instead.
- **Beans:** the display reports few beans while the radio module counts less than its limit, until somebody tells there that the hopper is
  full. The original only reports a drink without
  coffee.
- **Power key and switching off:** the command to switch off does the same as the key. In the original it ends no beverage, and a descaling or
  an emptying begins anew.

## Technical structure

- Rust with Embassy: tasks and interrupts instead of one large loop, 64 MHz instead of 32 MHz.
- The display board has a [link of its own](display-update.md) with blocks of 192 bytes and a CRC-32, every 10 ms, and the same messages as the
  radio module. The original firmware of the display board does not work with this firmware.
- Recipes, profiles, beans, favourites and settings are in the EEPROM of the power board, which sends each change to both other boards. In
  the original the display board has the recipes and profiles.
- While the brew unit moves the display shows it cut open, at its measured position, with the coffee that it presses and throws out.
- The display goes from the vessel to the inside of the machine and back in one movement of a [camera](display-firmware.md#camera).
- Films and pages have up to 60 pictures for a second. If a picture takes longer than the display has for it, they have evenly 30.
- The power board does a command once, also if its answer gets lost and the display board repeats it.
- There is no service port. A loader of its own takes [updates](update.md) from the radio module.
- The radio module has a [protocol of its own](protocol.md#radio-module) with 2000000 baud. The original module does not work with this
  firmware. The module can start a drink if remote control is on, and pass updates to the display board. The setting for WLAN only
  sets PC13 and the alarm of a missing module, and there is no reset of it alone. The port stays open, so that updates always work.
- The display board has a [loader and a firmware](display-update.md) of its own. The
  [firmware](display-firmware.md) has pages of its own in German and English, with its own pictures, which the radio module brings. In the standby it turns its light off
  after 30 s. Remote control is one of its settings.
- Two executors: the guard and the loads run even if a program hangs.
- Guard, permits and the age of each demand are separate from the programs. [safety.md](safety.md) has the limits.
- Emptying: the pump blows again only after the brew unit is parked, 3 s later than in the original, and pauses for a moment between its
  jobs.
- Descaling: the brew unit goes home before the rest of the solution flows, not with it.
- The EEPROM has a [format of its own](../crates/settings/README.md), in which a write goes to a free page only. Settings and
  counters of the original are not taken over, see [Flashing](flashing.md#eeprom-of-the-original).
- The state `78`, which no part of the original ever shows, does not exist.
