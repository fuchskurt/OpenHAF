# ecam-control

Actuators, boiler control and protections of the power board.

- `inputs`: filters of the slow inputs
- `pulses`: debounced counters for flow meter and encoder
- `mains`: judge of the half waves, voltage and power of the boiler
- `machinery`: all actuators and the rules between them, from a measurement and a demand to the next outputs
- `brew`, `grinder`: drive of the brew unit and learned values of the grinder
- `pump`, `rhythm`, `flow`, `tank`: jobs of the pump, their patterns, their flow and the water that is left
- `heater`, `evaporation`: control of the boiler and the water that it loses as steam
- `waves`: triacs that conduct during the next half wave
- `guard`: independent supervision, which gives the permit for the loads
- `fresh`: values that expire if their source does not renew them

The board calls `Filters::sample` every 2 ms, `Machinery::step` every 10 ms and `Guard::check` every 50 ms. For each half wave of
`HalfWaves::judge` it calls `Waves::next` with the outputs that the last permit allows.

A job that stopped goes on only as a new job, a pump job with `Amount::Resume`. Brew unit and grinder never work at the same time. Brew unit
and pump only do for `Pattern::Cool` while the unit presses, grinder and pump only for steam. A valve closes only after the pump has
stopped.
