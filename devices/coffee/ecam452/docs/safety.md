# Protections

The machine switches a 1400 W boiler, a pump, a grinder and a motor at 230 V. The firmware assumes that every sensor, every task and
the display board can fail.

## What the firmware cannot do

- It cannot turn off a shorted triac. Only the thermal fuses of the thermoblock can.
- Without the heater there is no second switch: a fault `HeaterStuck` means that the plug has to be pulled.

- It cannot tell a healthy boiler from one whose sensor shows too little while steam flows, because both need the same power. Then only the
  thermal fuses protect the boiler, 192 °C in the ECAM450. The table has the hottest boiler of the simulator without fuses, after one
  defect at any moment of coffee, hot water, milk, steam and rinse, with a mains of 207 to 253 V:

| Defect                                                     | Usual tolerance | Wider tolerances |
| ---------------------------------------------------------- | --------------- | ---------------- |
| None                                                       | 165 °C          | 173 °C           |
| Sensor stuck during steam                                  | 191 °C          | **254 °C**       |
| Sensor that shows 60 % of the warmth, during steam         | 190 °C          | **239 °C**       |
| Sensor that shows 60 % of the warmth, without steam        | **196 °C**      | **215 °C**       |
| Sensor that comes off                                      | 197 °C          | 202 °C           |
| Sensor that shows 80 % of the warmth                       | 179 °C          | 189 °C           |
| Sensor stuck without steam                                 | 172 °C          | 180 °C           |
| Mains that rise to 265 V, above which the heater stays off | 185 °C          | 184 °C           |
| Pump or flow meter dead, sensor open or shorted            | 182 °C          | 187 °C           |
| Flow meter that counts noise, steam after a coffee         | 181 °C          | 178 °C           |

The boiler is the measured one of an ECAM452.67.G. The wider tolerances are 15 % for the flow meter, 20 % for the pump, 13 % for the heater,
19 % for the heat capacity and a delay of the sensor of up to 17 s.

A machine that is opened 14 times in a row while its sensor sticks at the start of the milk lets the boiler get to 214 °C.

The flow meter misses about a third of the water for steam. The guard counts less heat for the steam than it takes, so that a steam of more
than about 95 s can lead to the fault `NoRise` although nothing is broken. A milk ends after 75 s at the latest.

## Layers

1. **Hardware pulse.** The gate of the heater is output 1 of TIM3 in one-pulse mode. The pulse ends after 800 µs, even if the processor
   hangs, and each half wave needs a new one. TIM1 turns pump, grinder and brew unit motor off 30 ms after the last half wave that asked
   for them. Brew unit and grinder share a channel, so that only one of them can be on.
2. **Half waves.** Triacs are switched per half wave. Without a valid zero crossing for 30 ms all triacs are off, after 100 ms also
   valves and relays, both checked every 10 ms. This uses the clock, not the zero crossing. All loads are off 0.13 s
   after the signal of the mains fails.
3. **Permit.** The guard renews its permit every 50 ms. After 300 ms without a renewal all loads are off.
4. **Guard.** A task of its own with its own measurements. It latches its faults.
5. **Demand.** The program renews its demand every 10 ms. After 300 ms without a renewal all loads are off.
6. **Watchdog.** The supervisor feeds it only while all critical tasks run. A task that hangs leads to a reset after at most 0.75 s, a
   processor that hangs after 0.5 s. A reset, a panic and a fault of the processor turn all loads off.

7. **Stack.** `flip-link` puts the stack below all variables, at the start of the RAM. A stack that grows too far leaves the RAM and causes
   a fault of the processor, or the watchdog resets it. It never changes a variable.

## Limits of the guard

| Check                                                                                                | Limit                                                                                                  | Fault                                | Cleared by |
| ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ | ------------------------------------ | ---------- |
| Sensor open or shorted                                                                               | raw below 15 or above 1004, 3 samples in a row                                                         | `BoilerSensor`                       | plug       |
| Conversions missing                                                                                  | none for 200 ms                                                                                        | `BoilerSensor`                       | plug       |
| Boiler colder than 0 °C                                                                              | heater off                                                                                             | none                                 | by itself  |
| Boiler too hot, steam                                                                                | 160 °C, 3 samples in a row                                                                             | `OverTemperature`                    | plug       |
| Boiler too hot, coffee and water                                                                     | heater off from 136 °C, fault if still demanded after 5 s                                              | `OverTemperature`                    | plug       |
| Heating without rise, no flow                                                                        | 16.8 kJ delivered within 60 s, less than 4 K rise                                                      | `NoRise`                             | plug       |
| Heat without an effect                                                                               | 16.8 kJ more than the losses, 0.3 W/K or 0.6 W/K with steam, and the water take, without a rise of 4 K | `NoRise`                             | plug       |
| Sensor that shows no steam                                                                           | below 105 °C for 12 s while the pump makes steam, without a rise of 10 counts                          | `NoRise`                             | plug       |
| Heater on without flow                                                                               | 60 s above half power                                                                                  | `HeaterTime`                         | plug       |
| Hotter with the heater off                                                                           | 15 s off, no flow, then 10.7 K within 5 s                                                              | `HeaterStuck`                        | plug       |
| Grinder                                                                                              | 26 s                                                                                                   | `LoadTime`                           | user       |
| Brew unit motor                                                                                      | 9.5 s                                                                                                  | `LoadTime`                           | user       |
| Pump, water                                                                                          | 180 s without flow. Each pulse of the flow meter outweighs 1 s. A rest of 3 s starts anew              | `LoadTime`                           | user       |
| Pump, steam                                                                                          | 180 s without a rest of 3 s                                                                            | `LoadTime`                           | user       |
| Valves                                                                                               | 300 s without flow. Each pulse of the flow meter outweighs 1 s. A rest of 3 s starts anew              | `LoadTime`                           | user       |
| Water and steam                                                                                      | 1818 ml, until pump and valves are off for 1 s                                                         | `LoadTime`                           | user       |
| Tank or grounds container missing                                                                    | pump, grinder and motor after 0.5 s, steam and heat for flowing water at once                          | none. The program stops them at once | by itself  |
| Mains voltage                                                                                        | unknown, below 200 V or above 265 V: heater off                                                        | none                                 | by itself  |
| Auxiliary supply off, or on for less than 110 ms (`power`)                                           | no load                                                                                                | none                                 | by itself  |
| Display board silent, in its loader, with other messages or without its touch panel (`ecam-session`) | 0.5 s: no start, 2.5 s: the program ends, 10 s: standby                                                | none                                 | by itself  |

`plug` means that only the loss of the supply clears the fault. The backup registers keep it over a reset by the watchdog, by a crash or by
the debug probe.

The guard counts at most 40 pulses of the flow meter per second, and only while the pump works. Flow does not give time in advance. Water
counts as 5 °C cold, so that cold water in the tank is no fault. Steam counts with water of 23 °C. A bad sample of the sensor counts like
the last good one, so that no heat is forgotten.

In an open machine only the boiler may get heat, for still water, and the valves may be open. All other limits stay in force: sensor,
temperatures, heat without a rise, voltage, age of the demand and the time of the valves. Inputs that expire count as an open machine.

A boiler fault during steam lets 5 ml of cold water through the boiler, for at most 4 s and only with tank, grounds container and
accessory. The heater stays off.

The repair of a brew unit that the user has to fit ends only when the tank is taken out and put back, not with the grounds container.
Switching on or off, the rinse, the emptying, the removal of the brew unit and the descaling then begin again without a command. The
descaling begins with its question, the one for fresh water if the solution was used up. Other programs end in standby.

## Rules

The firmware keeps these rules besides the limits:

- No program heats with a broken sensor, and there is no service mode that does.
- The measured temperature ends a heat-up. The time alone never does.
- Once the water stops, the boiler heats on for at most 0.5 s and the pause of the pump pattern, together 3.5 s at most.
- Turning the boiler off works from the next half wave on.
- At most one relay of the brew unit is on, and 50 ms pass before the other one.
- A blocked brew unit stops after 0.5 s, at the start of a movement after 1 s. A job has at most four movements.
- After a pause of 10 s or more the boiler heats up before water flows, also in the descaling and the emptying.
- The solution of the descaling flows until it is used up, and never counts as rinse water. After a fault only the descaling can start.
- The machine counts as empty before the emptying blows air through the boiler, so that no start heats a dry one.
- An error of the setup turns all loads off and restarts the processor.
- A telegram with a wrong length or a wrong value is rejected, and a running recipe never changes. An unknown request has no answer.
- No request switches a single load, or changes the serial number or a counter. A repeated command is done once.
- An EEPROM that cannot be read is left alone. Both copies of a value are compared and repaired.

## Reasons of the limits

| Limit                    | Reason                                                                                                    |
| ------------------------ | --------------------------------------------------------------------------------------------------------- |
| 15 and 1004              | Range of the sensor. An open one reads 0, a shorted one 1023                                              |
| 0 °C                     | Start of the table of the sensor                                                                          |
| 136 °C                   | Above every target for coffee and water                                                                   |
| 160 °C                   | Above the 156 °C of the controller and below the thermal fuses                                            |
| 156 °C in the controller | 4 K less, so that the heat ends before the guard acts                                                     |
| 16.8 kJ, 4 K             | 1399 W at 230 V for 12 s. The sensor follows still water after about 10 s                                 |
| 0.3 and 0.6 W/K          | The boiler of an ECAM452.67.G loses 0.13 to 0.2 W/K, as measured. With steam the flow meter misses water  |
| 5 °C                     | Cold water in the tank                                                                                    |
| 60 s                     | The longest heat-up of the simulator has 26 s above half power, at 200 V from 5 °C                        |
| 12 s, 10 counts          | Time in which full power has to show                                                                      |
| 105 °C                   | Below it no steam leaves the boiler                                                                       |
| 26 s and 9.5 s           | 25.5 s and 9 s for grinder and brew unit, and 0.5 s to stop                                               |
| 180 s and 300 s          | More than the 75 s of the longest milk, and than the three minutes in which a pause keeps the valves open |
| 1818 ml                  | The largest run, the rinse with fresh water in the descaling: 1658 ml, and 160 ml below the low level     |
| 265 V                    | Up to 253 V are normal, 230 V and 10 %                                                                    |
| 200 V                    | From 207 V on are normal. A reading of 200 V at 230 V hides a quarter of the heat                         |
| 4 s                      | Time for 5 ml of cold water after a fault                                                                 |
