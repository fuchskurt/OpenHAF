# Faults of the original firmware

This page lists faults in the behaviour of the original firmware. This firmware does not have them.

## Loads

- Pump, grinder, brew unit motor, relays and valves change only at a zero crossing. If its signal fails, they stay on for good.
- An interrupt ends the pulse of the boiler. If the processor hangs, the boiler stays on until the watchdog resets the chip.
- Turning the boiler off takes up to 100 ms, until the end of its pattern of half waves.
- For a moment both relays of the brew unit are on when it changes its direction.
- The motor of the brew unit pushes against a block for 9 s.
- The pump has no time limit, and only the programs stop it without a tank.
- The job that uses up the solution of the descaling ends after 949 ml. More solution then counts as rinse water.
- A fault of the processor leaves all loads as they are.

## Boiler

- A sensor that is stuck above 35 °C is not noticed. The boiler then heats for good.
- Heating up is a matter of time only. The measured temperature does not end it, and steam overshoots by design.
- Steam has no limit of the temperature.
- Old readings stay in use if the converter stops.
- The boiler heats for up to 5 s after the water has stopped.
- The service mode heats with a broken sensor.
- While the machine is open, a coffee holds only the temperature of its preparation. Afterwards the rest of the water flows without a look
  at the temperature, and a pause before the pre-infusion ends as soon as this lower temperature is reached.
- The descaling turns the boiler off in a pause and at its questions, and then pumps at once. The emptying dries only for the rest of its
  10 s, however cold the boiler is.

## Programs

- The flow through the coffee is checked every 2 s. The pump pattern of the coffee pot works for 2 s and pauses for 3 s, so a cake of at
  least 51 edges always counts as too fine.
- Coffee in the brew unit when the machine is switched on leaves the rinse out.
- The water of a long coffee is heated to 96 °C also for some cold drinks, and flows into the cold cup.

## Communication

- The length of a telegram of the radio module is not checked.
- The radio module may switch single loads without permission.
- Without the control board a program runs on. A stop command is lost while another telegram waits.
- A recipe is valid if its last value is valid.
- A new recipe overwrites the one that is running.
- An acknowledgement of changed settings that comes twice announces them again.
- An unknown telegram is answered with the last answer, one byte longer.

## EEPROM

- Of the second copy only the check value is compared. Damaged data in it stay unnoticed until the first copy is lost, too.
- A block whose check values are both wrong gets its defaults, which the original then writes over what is left.
- A write that fails is repeated without an end.

## Structure

- The watchdog is fed without a check of the interrupts.
- Errors of the setup are ignored.
