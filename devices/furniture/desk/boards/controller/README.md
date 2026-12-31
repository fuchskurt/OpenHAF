# deskshift-stm32g070

Firmware for the desk with the STM32G070CB.

- `profile`: values of the desk, the library `controller`
- `start`: hardware setup and start of the tasks
- `board`: drivers, and the traits of `deskshift-app`
- `tasks`: tasks of `deskshift-app` with the parts of the board

| Part                       | Peripheral                                               |
| -------------------------- | -------------------------------------------------------- |
| Motors                     | TIM1 and TIM3, 16 kHz                                    |
| Enable lines               | TIM15 in one-pulse mode                                  |
| Time                       | TIM17, 1 µs                                              |
| Sensors, currents, supply  | ADC1 with DMA channel 1, analog watchdog 2               |
| Remote control             | USART1 with DMA channels 2 and 3                         |
| Checksums                  | CRC unit                                                 |
| Firmware                   | 0x08001000, at most 120824 bytes, behind the loader      |
| Position, settings, starts | Last three pages of the flash                            |
| Lift, guard, current limit | Interrupt executor at the interrupt of USART2            |
| Watchdog                   | IWDG, 0.25 s                                             |
