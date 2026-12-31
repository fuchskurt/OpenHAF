# ecam-model

Types that the crates of the firmware exchange.

- `units`: temperature, volume, mass and voltage as types of their own
- `time`: milliseconds since the start
- `observation`: filtered measurements of the board
- `demand`: what the running program asks of the actuators
- `report`: what the actuators report back
- `fault`: faults that turn loads off
- `command`: commands of the control board and the radio module
- `view`: state of the machine for both of them
- `record`: changes of the values that outlast a restart
- `settings`: settings and learned values from the EEPROM
