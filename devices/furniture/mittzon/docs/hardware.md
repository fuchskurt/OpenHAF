# Hardware

Controller Jiecang `JCB36NE2A4-230` of the IKEA MITTZON, the electric desk for sitting and standing.

STM32G070CB, LQFP48, 128 KB flash, 36 KB RAM. The pins are those of the original controller. "Inferred" marks what only its behaviour shows.

## Pins

| Pin       | Use                                                                                                                  | Configuration                    |
| --------- | -------------------------------------------------------------------------------------------------------------------- | -------------------------------- |
| PC6, PC7  | Motor 1 and 2 up                                                                                                     | TIM3 channel 1 and 2, open drain |
| PA8, PA10 | Motor 1 and 2 down                                                                                                   | TIM1 channel 1 and 3, open drain |
| PB14      | Enable line up, both motors                                                                                          | TIM15 channel 1                  |
| PB15      | Enable line down, both motors                                                                                        | TIM15 channel 2                  |
| PA3, PB1  | Hall sensors of leg 1 and 2                                                                                          | Analog 3 and 9                   |
| PB10, PB2 | Current of motor 1 and 2, outputs B and A of an LM358A                                                               | Analog 11 and 10                 |
| PA6, PA7  | Obstacle sensors of leg 1 and 2 (inferred)                                                                           | Analog 6 and 7                   |
| PB11      | Supply of 36 V, behind 1 MΩ and 75 kΩ to ground                                                                      | Analog 15                        |
| PB12      | Temperature, behind 10 kΩ: thermistor NT1 to 3.3 V, 1.7 kΩ to ground                                                 | Analog 16                        |
| PB6, PB7  | Remote control, to and from it                                                                                       | USART1, PB6 open drain           |
| PC13      | Supply of the sensors, by two transistors, high while they are used                                                  | Output                           |
| PA2       | Low in the sleep, by 1 kΩ to `PS` of the connector with `5V`, `H1` and `H2`. Low lowers the supply from 36 V to 30 V | Output                           |

The pins of the handset (PD0, PD1, PD2, PA15, PB8, PB9), of the test port (PA0, PA1) and PA4, PB13 and PD3 are not used. PB0, PB3, PB4, PA11
and PA12 lead to parts that are not on the board.

## Type label

`JCB36NE2A4-230`: input 220 V to 240 V, output 350 W. Each port of a motor: at most 30 V, 6 A and 150 VA, 2 minutes on and at least 18
minutes off.

## Currents

Each half of the LM358A is a difference amplifier with 6.8 kΩ and 100 kΩ, 14.7 times the voltage of a shunt of 20 mΩ, and 10 kΩ lead its
output to the converter. That makes 0.294 V for an ampere and 2.74 mA for a step. The end of the converter is 11.2 A, the limit for a motor,
215 (8 bits), is 9.4 A, and the one for both, 387, is 17.0 A.

## Temperature

NT1 has 12.8 kΩ at 28 °C, which reads 480. The limits are 0.75 kΩ, 178 (8 bits), and 4.8 kΩ, 67. With a typical B value of 3950, which is
not measured, these are 111 °C and 52 °C.

## Supply

A step of the converter is 11.5 mV: 36 V read 3120. The limits with 8 bits are 185 mV for a step: 151 is 27.9 V, 170 is 31.4 V.

## Power stage

A line of the PWM is open drain: the board pulls it high when the chip releases it, and a high line means that the motor is on. At rest and
during a reset all four lines are released. Only the enable lines keep the motors off then.

1. All four PWM lines low, 2 ms
2. One enable line high, 2 ms
3. Duties of the two motors in this direction
4. Duties 0, 2 ms
5. Enable line low, 2 ms
6. All four PWM lines released

Each motor has an H-bridge of two NCE603583, half bridges for 60 V whose P-channel bears 24.5 A at 100 °C. 
## Hall sensors

Both sensors of a leg share one line with four voltages. In the order of a leg that moves up, in readings with 8 bits: 193 to 220, 245 to
255, 160 to 189, 87 to 145. These are 2.49 V to 2.85 V, 3.16 V to 3.30 V, 2.06 V to 2.45 V and 1.12 V to 1.88 V. 156 steps are 10 mm. The
reference is at 613 mm, the travel is from 620 mm to 1260 mm.

## Clock

64 MHz from the internal oscillator. The serial port has 500000 baud, a division without a remainder.
