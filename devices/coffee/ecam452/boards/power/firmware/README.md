# ecam452-power

Firmware for the power board of the ECAM452 with the STM32G070CB.

- `start`: setup of the hardware and start of the tasks
- `board`: drivers for loads, converter, switches, EEPROM, display board and radio module
- `tasks`: tasks, which only move data between the drivers and the shared crates
- `wires`: channels between the tasks

| Part                | Peripheral                                                                          |
| ------------------- | ----------------------------------------------------------------------------------- |
| Time                | TIM15, 1 µs                                                                         |
| Triac of the boiler | TIM3 in one-pulse mode                                                              |
| Zero crossings      | EXTI0                                                                               |
| Flow meter, encoder | EXTI2, EXTI3                                                                        |
| Boiler, mains       | ADC1 with DMA                                                                       |
| Display board       | SPI1 as slave with DMA, an interrupt at the end of a block starts the next exchange |
| Radio               | USART3 with DMA                                                                     |
| EEPROM              | I2C1 with interrupts, used only by the task `storage`                               |
| Loads and guard     | Interrupt executor at the interrupt of USART2                                       |
| Watchdog            | IWDG, 0.5 s                                                                         |

| Feature     | Effect                                        |
| ----------- | --------------------------------------------- |
| `mechanics` | Brew unit, grinder, pump and valves may be on |
| `heater`    | The boiler may be on, too                     |
