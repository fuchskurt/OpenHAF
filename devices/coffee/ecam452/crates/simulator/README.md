# ecam-simulator

Runs the tasks of `ecam452-power` with a simulated machine. Its tests break the parts of the machine, and `play` is the machine of
[ecam452-browser](../../boards/browser/README.md), which a person uses at the display.

- `bench`: machine with its board and its user
- `board`: tasks of the firmware with their intervals, order and channels
- `loads`: pins of the loads
- `machine`, `boiler`, `water`, `unit`: mains, boiler with its sensor, tank and pump with its flow meter and brew unit
- `defect`: what breaks
- `monitor`: rules that hold in every millisecond, such as no load without the auxiliary supply
- `play`: machine with the link of the power board and with what a user does at it
- `home`: radio module with the time and the tiles of an example, which switch when they are pressed
- `example`: names, beans, favourites and counters of a machine in use
- `tests`: programs, all drinks in all sizes, defects at many moments and defects in any order

The variable `ECAM_SCALE` multiplies the number of machines:

```sh
ECAM_SCALE=10 cargo test --release -p ecam-simulator
```

With a scale of 18 every drink is made by each machine: with a cold, warm and hot boiler, after milk and after cold brew, and with
usual and dense coffee. Without it each drink and size comes after nothing, after milk and after cold brew, each with another voltage.

With `ECAM_WIDE` pump, flow meter, heater and boiler have wider tolerances and the sensor a longer delay. This looks for the hottest boiler.
The tests of the descaling, of a weak supply and of a mains of 275 V need the usual tolerances: with a weak pump the drops of the
descaling count as no flow, as in the original.

- Simulated: control, guard, half waves, converter, slow inputs, counters, supervisor and watchdog.
- The firmware writer transfers pages to a simulated EEPROM. Each transfer takes 10 ms. A reset discards pending
  writes and reads back the retained bytes. `Defect::Eeprom` makes page writes fail.
- Messages: `play` has the link of the power board, without the bytes at the wires. The tests send the commands directly.
- Not simulated: the electrical behavior of the EEPROM, timing of the hardware and the thermal fuses.
- The flow through the coffee is assumed: 10.5 g let 60 % of the free flow through, dense coffee 50 %. More coffee resists in proportion to its
  thickness, in series with the pump, and a brew unit without coffee resists like 10.5 g. With 207 V and dense coffee of 48 % the 14 g of a doppio+ end with the alarm of the water circuit.
- The boiler is fitted to reports of an ECAM452.67.G. The spread of other machines is assumed.
