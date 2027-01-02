# Hardware

Power board of the ECAM452.67.G, De'Longhi spare part `AS00010614`, power and WLAN board.

STM32G070CBT6 with 128 KB flash and 36 KB RAM. The circuit is connected to the mains: with the plug in, every pin of the board, the SWD
header included, can carry 230 V to earth.

## Loads

All are on at a high level. During a reset the pins float.

| Pin  | Load                                                                                                                |
| ---- | ------------------------------------------------------------------------------------------------------------------- |
| PA11 | Relay of the brew unit, up                                                                                          |
| PA12 | Relay of the brew unit, home                                                                                        |
| PA15 | Valve EV1: on to the thermoblock, off past it                                                                       |
| PB3  | Triac of the brew unit motor, TIM1 channel 2                                                                        |
| PB4  | Triac of the thermoblock, 1400 W, TIM3 channel 1                                                                    |
| PB15 | [Auxiliary supply](architecture.md#auxiliary-supply), on for 0.1 s before the first load. Off in standby after 10 s |
| PC13 | Radio module, high tells it to be off, low at the start                                                             |
| PD0  | Valve EV2: on to the outlet, off to the expansion chamber                                                           |
| PD1  | Valve 3, which the ECAM452.67.G does not have                                                                       |
| PD2  | Triac of the pump, TIM1 channel 1N                                                                                  |
| PD3  | Triac of the grinder, TIM1 channel 2N                                                                               |

PB5, PC14, PC15 and PD1 are always low.

The names EV1, EV2, M3 and M4 come from the service manual of the ECAM450, a similar machine with a second heater.

## Heater

The ECAM452 has one heater, the thermoblock, which also makes the steam at 135 or 145 °C. The terminal F12 for the steam heater of
the ECAM450 and other models is on the board, but nothing is connected to it. PB5 and PA1, which belong to that heater, have no use:
PB5 is always low, and there is no setting for its maker, IRCA or Eichenauer. With EV1 off, the water for cold brew flows past the
thermoblock.

## Sensors

| Pin                   | Signal                                                                        |
| --------------------- | ----------------------------------------------------------------------------- |
| PA0                   | Mains voltage, (raw · 285 + 2500) / 1024 V with 10 bits                       |
| PA1                   | Not connected                                                                 |
| PB0                   | Wire to the display board over 100 Ω, not read. 0.33 V with a supply of 3.3 V |
| PA2                   | Flow meter, 0.47 ml per pulse at full power                                   |
| PA3                   | Encoder of the brew unit, counts both edges                                   |
| PA4                   | Boiler, NTC to the supply: 0 °C is 30, 90 °C is 538, 200 °C is 963            |
| PB1                   | Upper switch of the brew unit, high with pressure                             |
| PB2                   | Home switch of the brew unit, low at home                                     |
| PB10, PB11, PB14, PA8 | Code of the accessory at the outlet                                           |
| PB12                  | Water high, low if the tank is full                                           |
| PB13                  | Water low, high if the tank is almost empty                                   |
| PC6                   | Tank (M4), high or pulsing at 50 Hz if it is missing                          |
| PC7                   | Drawer with the grounds container (M3), the same                              |
| PF0                   | Mains, one edge per half wave                                                 |
| PF1                   | Power key, low while pressed                                                  |

The accessory has these levels at PB14, PB10, PB11 and PA8:

| Levels              | Accessory |
| ------------------- | --------- |
| 1, then any         | None      |
| 0011                | Spout     |
| 0100, cleaning 0000 | Hot milk  |
| 0101, cleaning 0001 | Cold milk |

The boiler has the same sensor as the ECAM450, whose service manual gives 124.6 kΩ at 20 °C and 6.69 kΩ at 100 °C. It is connected to
the supply, with 10 kΩ to ground. An open sensor of the boiler reads 0 and looks cold. A shorted one reads 1023. Its resistance R in kΩ
follows from the temperature T in 1000 K, and `crates/model/build.rs` computes the readings with it:

```text
ln R = -10.2452 + 5.0607 / T - 0.2291 / T² + 0.0119 / T³
```

## Buses

| Pins       | Bus                                                                                            |
| ---------- | ---------------------------------------------------------------------------------------------- |
| PA5–PA7    | SPI1, slave of the control board, mode 3, without a chip select                                |
| PA9, PA10  | Service port, not used                                                                         |
| PB6, PB7   | I2C1, EEPROM 24C32 with 4 KB at address 0x50, 16-bit places, usually at most 10 ms for a write |
| PB8, PB9   | USART3, radio module, 2000000 baud, for the loader 500000                                      |
| PA13, PA14 | SWD                                                                                            |

## To measure

The pins and polarities are those of the original controller. The following is only known for the ECAM450 or not at all. The
firmware does not rely on it:

- two thermal fuses for 192 °C in series with the thermoblock, about 35 Ω together
- drawer (M3) and tank (M4) also interrupt the supply of the brew unit motor
- both valves have three ways: EV1 off leads the water past the thermoblock, EV2 off leads the pressure to the expansion chamber
- what else the auxiliary supply at PB15 feeds. The board (spare part AS00008656) has only two relays, those of the brew unit, so a
  transistor switches it. On an ECAM452.67.G the flow meter and
  the encoder change their level when it turns off. Mains voltage, zero crossings, boiler sensor and display board go on
- the offset between the edges at PF0 and the zero crossing of the mains
