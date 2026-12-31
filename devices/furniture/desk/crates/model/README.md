# deskshift-model

Types that the crates of the firmware exchange.

- `units`: heights, steps, speeds, duties and readings as types of their own
- `time`: moments and spans in microseconds
- `legs`: values that both legs have
- `command`: movements and their tickets
- `observation`: state, measurements and counts of the desk
- `settings`: settings of the user
- `fault`: faults that stop the desk
- `checksum`: CRC-32, by a peripheral or without one
