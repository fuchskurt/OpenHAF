# deskshift-control

Movement and protections of a standing desk with two motors.

- `profile`: values of a desk
- `sensors`, `hall`: filters of the readings and steps of the legs
- `desk`: what the desk does, from frames and commands to outputs
- `run`, `pace`, `speed`: one movement, the speeds of both legs and their duties
- `stage`: order in which the outputs change
- `obstacle`: detection of obstacles
- `budget`: time that the motors may work
- `guard`: independent supervision, which gives the permit for the motors
- `liveness`: supervision of the critical tasks

A task calls `Desk::step` for each frame of the converter and another one `Guard::check` with the outputs that follow.
