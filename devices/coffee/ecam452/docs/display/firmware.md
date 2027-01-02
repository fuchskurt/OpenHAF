# Firmware of the display board

It shows the state of the power board and sends it the wishes of the user. It keeps no recipe, no profile and no setting of its own: after
each start it says Hello and gets everything. [Protocol](../protocol.md) has the messages, [Display board](hardware.md) the pins,
[Link and updates](update.md) the blocks, [Pictures](pictures.md) the external flash and
[Radio module and display](module.md) the tiles, updates and pictures.

## Programs

There are three programs. The loader only knows the first one:

| Program  | Place                                                                | Shows                                                                                                  |
| -------- | -------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| Starter  | Flash of the processor, with the packed firmware at most 98288 bytes | Nothing. It brings one of the others into the AXI SRAM                                                 |
| Firmware | Packed in the starter                                                | All pages in both languages with plain areas and small fonts                                           |
| Surface  | [Part](pictures.md) of the external flash                            | The same pages with pictures, films and large fonts, tiles of Home Assistant and the test of the beans |

The surface also runs [in a browser](../../simulation/README.md), with a simulated machine.

Firmware and surface are two builds of `boards/display/firmware`. Both run at `240C0000` and have at most 256 KB. Both have the link, the
answers to an update, the touch panel, the watchdog and the installation of the pictures. So an update of either is possible while either
runs. Both tell the version that is in the seal of the starter.

The firmware is packed with LZMA (lc 0, lp 1, pb 1, no head and no end mark) behind its length and its CRC-32/MPEG-2. The tool
[image](../../tools/image/src/display.rs) packs it, and `crates/display/src/unpack.rs` unpacks it.

### Start

1. The loader starts the starter with 64 MHz and a running watchdog, as [always](update.md#start).
2. The starter chooses the supply, as the RAM is written only with a right one. Then it reads the mark of the last start, and takes the
   program from `Trial::begin`.
3. It writes the new mark, so that a start that hangs leads to a simpler one. For the surface it turns the external flash on, checks the
   index, copies the program to `240C0000` and checks its CRC-32. Without a whole surface, for one whose index has another version than the
   seal of the starter, or for the firmware, it unpacks the firmware to this place and checks it. So each update of the display brings a
   program of its own, which then gets the pictures of its version.
4. It resets the external interface with its pins and the CRC unit, and jumps. Without a surface it erases the mark.
5. The program sets the areas of the memory, the caches and its clocks. The surface raises the clock only if the mark says so.

The mark has 8 bytes at `240BFFE0`, which no program, buffer or loader uses. It outlasts each reset. After a loss of the supply, which
`RCC_RSR` tells, the RAM can have kept it. Then it counts only for a surface without a proof, as the fast clock can have broken the supply.

| Last start                                                       | This start                                                   |
| ---------------------------------------------------------------- | ------------------------------------------------------------ |
| None, a wanted restart, or one without a surface of this version | Surface with 272 MHz                                         |
| The power board did not answer for 10 s without a break          | The next simpler: surface with 64 MHz, then firmware         |
| The touch panel was lost                                         | The same start once more, as it is no fault of the program   |
| It did, and then a fault or the watchdog came                    | The same program, and the next simpler one at the third time |
| Firmware                                                         | Firmware, until a wanted restart or the plug                 |

An update, new pictures and the key for it on the page of the information are wanted restarts.

### What keeps the loader reachable

- No program writes to the option bytes, the keys of their register or the flash of the processor.
- A program never jumps to the loader. Each way back is a reset of the system. It resets the clocks (HSI, 64 MHz), `FLASH_ACR` (3 wait
  states), `PWR_SRDCR` (scale 3) and all peripherals. `PWR_CR3` stays and has the supply that the loader runs with.
- Nothing stops the watchdog that the loader has started. Each wait of the start that has no limit, such as those of Embassy for the
  supply and the PLL, ends by it after 4 s.
- The `supervisor` feeds it only while `link` and `screen` go on. Erasing and writing the external flash takes none of their time.
- Without a valid block of the power board for 60 s the `supervisor` resets the chip, in each program. This is longer than an update of the
  power board. The loader then listens again, and a surface whose link does not work gives way to the next simpler program.
- Each reset goes through the loader, which listens for 500 ms after the first valid block.

## Clocks and supply

Values from RM0455 revision 13, DS13196 revision 7 and ES0478 revision 12:

| What                   | Firmware, and surface with 64 MHz | Surface with 272 MHz                                                                      |
| ---------------------- | --------------------------------- | ----------------------------------------------------------------------------------------- |
| Source                 | HSI 64 MHz                        | PLL1: HSI / 8 = 8 MHz, × 68 = 544 MHz, / 2. Limits: input 2 to 16 MHz, VCO 128 to 560 MHz |
| Processor, AXI, AHB    | 64 MHz                            | 272 MHz. The limit is 280 MHz, and the HSI can be 1.5 % too fast                          |
| APB1 to APB3           | 32 MHz                            | 136 MHz                                                                                   |
| APB4                   | 16 MHz                            | 68 MHz, as the sensor of the temperature takes at most 127 MHz                            |
| Voltage                | Scale 1, up to 225 MHz            | Scale 0, up to 280 MHz and 105 °C in the chip                                             |
| Flash of the processor | 1 wait state, `WRHIGHFREQ` 0      | 6 wait states, `WRHIGHFREQ` 3                                                             |
| External flash         | 64 MHz                            | 272 / 4 = 68 MHz. Limit of the W25Q128FV: 104 MHz                                         |
| SPI2                   | HSI / 32 = 2 MHz                  | The same                                                                                  |

- **`PWR_CR3`:** the chip in the LQFP100 has no step-down converter. Its only supply without an external one is the LDO: `LDOEN` 1, `SMPSEN`
  0 and `BYPASS` 0, the value 2. The starter writes it. The register takes one write until the supply is lost, and locks itself also if the
  combination is not valid.
- **After version 0.3.0:** it writes the value 6, which is not valid and locks the register. So 272 MHz need `PWR_CR3` to read as 2 in its
  lowest byte. Otherwise the surface stays at 64 MHz, tells it to the radio module and shows that the plug has to be pulled once.
- **Order:** supply, `ACTVOSRDY`, scale, `VOSRDY`, wait states, PLL, then the clock. A wait that does not end leads to the watchdog, and the
  next start has 64 MHz.
- **Heat:** the LDO turns 3.3 V × 196 mA, the most at 105 °C with all peripherals, into 0.65 W. With 47.4 °C/W that is 31 °C above the air
  around the chip. The sensor in the chip is read each 10 s, in steps of 0.4 °C. It can show up to 7 °C too little, so from 90 °C on the
  surface restarts with 64 MHz as soon as no program runs.
- **Standby:** the core sleeps between two interrupts. The clock stays, as all timers depend on it.

### Display

PLL3 makes the clock of the points from HSI / 32 = 2 MHz:

| Display      | Points with pauses | 11 MHz: × 88, / 16 | 60 Hz                             |
| ------------ | ------------------ | ------------------ | --------------------------------- |
| Short pauses | 433 × 496          | 51.2 Hz            | × 129, / 20 = 12.90 MHz, 60.07 Hz |
| Long pauses  | 458 × 496          | 48.4 Hz            | × 150, / 22 = 13.64 MHz, 60.03 Hz |

- The ST7796S wants at least 66 ns for a clock, which are 15.1 MHz, and 30 ns for each level.
- Each start and the firmware have 11 MHz. The surface goes to 60 Hz after its first picture.
- For a change the LTDC is off, then PLL3. Both waits have a limit of 1 ms, and a failed one leads to 11 MHz.

## Memory

| Place                      | Size   | Firmware                                           | Surface                                                          | Cache                 |
| -------------------------- | ------ | -------------------------------------------------- | ---------------------------------------------------------------- | --------------------- |
| `08008000` to `0801FFEF`   | 98288  | Starter with the packed firmware                   | Not used                                                         | Instructions          |
| `24000000`                 | 307200 | First picture, 480 x 320 of RGB565                 | The same                                                         | None                  |
| `2404B000`                 | 307200 | Second picture                                     | The same                                                         | None                  |
| `24096000`                 | 16384  | Blocks, a sector for the external flash            | Blocks, a sector, tables of a tone                               | None                  |
| `2409A000`                 | 24576  | Free                                               | Masks of the small fonts                                         | None                  |
| `240A0000`                 | 65536  | Free                                               | First strip: 15360 points of ARGB8888, 48 columns of the display | Written back          |
| `240B0000`                 | 65504  | Masks of the small fonts. In the starter the index | Second strip up to `240BEFFF`, or that of a film behind the lens | Written back          |
| `240BFFE0`                 | 32     | Mark of the start                                  | The same                                                         | None                  |
| `240C0000` to `240FFFFF`   | 262144 | Program with its constants, never written          | The same                                                         | Both                  |
| `90000000`                 | 16 MB  | No access                                          | Pictures, only read                                              | Data, without writing |
| ITCM from `00008000`       | 32768  | Not used                                           | Tables of the 64 places of the pattern                           | Not needed            |
| `30000000` (AHB SRAM 1, 2) | 131072 | Off                                                | Map of the glow: 480 x 272 bytes                                 | Written back          |
| DTCM                       | 131072 | Stack, variables, sector that is written           | The same, and the depth of the strip                             | Not needed            |

- The DTCM cannot be reached by the DMA, except by the MDMA, so each buffer of a transfer is in the AXI SRAM.
- The MPU makes these areas. While the external flash is written, and before it is set up, its area forbids each access. The
  processor reads ahead there otherwise, and would wait for a bus that is not there.
- No area is written through: the Cortex-M7 and its DMA see one content either without a cache or after a clean or an invalidation.

## Tasks

The programs run on Embassy with two executors: that of `touch` runs in an interrupt and breaks into all other tasks, so that a picture that
takes long never delays Stop or loses a touch. Each peripheral belongs to one task, and every wait for hardware has a timeout. Pages,
words, touches and the talk with the power board are in [`crates/screen`](../../crates/screen/README.md), which knows no chip, and
`boards/display/firmware` has the tasks and drivers.

| Task         | Waits for                                                     | Does                                                                                                                                                                                                                          |
| ------------ | ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `link`       | Time of the next block, end of the DMA of SPI2                | Exchanges blocks, says Hello, repeats the request of the user until its answer comes, acknowledges changed values, answers the 07 of the radio module. While sectors come, the next block follows after 4 ms instead of 10 ms |
| `touch`      | Low level of PE1, 10 s without a message                      | Reads the message of the touch controller at I2C3, and makes a touch or a key of it. Asks a controller without a message whether it still answers. A failed transfer resets the I2C                                           |
| `screen`     | Touch, news of the power board, 0.5 s, in a film each picture | Makes the layers of the page, draws what differs, and shows it from the next picture on                                                                                                                                       |
| `store`      | Packed sector, end of the external flash                      | Checks, erases and writes one sector after the other                                                                                                                                                                          |
| `light`      | Order of `screen`                                             | Brightness of the display, lights of the keys                                                                                                                                                                                 |
| `sound`      | Order of `screen`                                             | [Tones](#tones)                                                                                                                                                                                                               |
| `supervisor` | Time                                                          | Feeds the watchdog while `link` and `screen` go on, resets the chip after 60 s without the power board, writes the proof into the mark, reads the temperature of the chip                                                     |

- A new touch gives up the picture that is being drawn, after the strip that it has reached. A press of Stop acts at once and replaces all
  requests that wait. A change is repeated while it is touched, and all others act at the
  end of the touch.
- A request without an answer for 1 s is given up and shown.
- A finger without a message for 10 s is lost. It does nothing any more, also if it moves again, until it has left the display.
- A second touch at the same place within 0.7 s does nothing if that place does something else by now. In the first 0.7 s of a page that
  came by itself only Stop acts, if the touch before was not at the same place.
- A touch controller that fails five times in a row is sought again, after nine clock pulses that free the bus. After 3 s without one the
  chip is reset. Until the controller is found the display says no Hello, so the power board ends the program and starts none, and a page
  tells it after 3 s.
- A fault of the processor resets the chip, and the loader starts the firmware again.

## Drawing

The LTDC reads one picture while the other one is drawn. Its address changes at the reload in the vertical blanking. The picture is scanned
column by column from the right, see [Parts](hardware.md#parts), and all pictures are [turned](pictures.md#formats) accordingly.

The firmware fills areas and blends small fonts and symbols by the DMA2D, as a page without pictures needs no more.

The surface makes a page as a list of layers, from the lowest one up: [glow](../../crates/pictures/src/layer.rs), pictures, surfaces of a
liquid, masks with a colour, areas.

1. **What changed:** the layers that differ from those of the picture before give up to 12 boxes without an overlap. What is calm, as steam,
   the surface and the content of a vessel, rings and bubbles, has boxes of its own. If only the level of a content rises, its box has the
   lines around both levels.
2. **Turns:** a picture has all that is not calm. If there is no time for everything calm, each picture takes some columns of it, from the
   left to the right. Their number follows the time of the last pictures, so that one needs three quarters of its time at most.
3. **Copy:** the DMA2D copies what this half does not have yet, as it was drawn into the other one, and is not drawn again now.
4. **Two strips:** while the processor is at one strip, the DMA2D draws the next one, up to the first layer that it cannot draw. It writes
   the glow from a map with the number of the colour of each point, and blends each picture with more than 1000 points in the strip, if its
   colours are not multiplied with alpha. It reads the picture from the external flash. The content of a glass below its edge is such a
   picture, too.
5. **Everything else:** the processor draws what the DMA2D cannot: light that is added, surfaces, rings and steam, which are scaled, and the
   parts with a depth, which are compared point by point. It also draws characters and small pictures, for which a transfer takes longer.
6. **Lens:** while the [camera](#camera) moves, the steps 4 and 5 draw each film into the second strip, and the processor scales it as one
   picture into the first one, with one opacity for all of it, in parts that fit into the second strip. The DMA2D draws no strip ahead then.
   The lowest film begins with the glow, and one before the front of the machine with clear points. On these the DMA2D does not multiply the
   colour with its alpha. If such a film has one lowest picture, the DMA2D copies it with a table of multiplied colours. If it has several,
   the DMA2D draws only these, and the processor multiplies them. While the camera is fast, a film has steps of half a point, and a surface
   takes the nearest line of its pictures.
7. **To RGB565:** the processor adds the 8 x 8 Bayer pattern and writes the points into the hidden picture. Tables have the result for each
   byte of a colour and each place of the pattern. Points that are exact colours of RGB565 stay as they are.

The cache of a strip is cleaned before the DMA2D writes, and is invalid afterwards. From 16 KB on this is done for the whole cache, which
has fewer lines. If a transfer does not end within 50 ms, the processor draws the whole picture. At the start the DMA2D draws a part of the
map, and the processor compares it. If it is not right, the processor draws the glow. `crates/pictures/src/canvas.rs` has the drawing of the
processor, and `boards/display/firmware/src/board/transfer.rs` the transfers.

- **Time:** a film follows the clock and not the number of its pictures. Each picture has 16.7 ms with 60 Hz. The time from 3 to 7 is
  measured by a timer with 1 µs. If more than one of 100 pictures needs longer than the display has for one, less 2.6 ms, only every second
  picture of the display gets a new one, so that the film runs evenly. A picture does not count while the turns can make the next ones
  smaller. It gets each one again after 50 pictures one after the other that needed less than seven eighths of this time, and after 10 in
  the first 50 pictures of a movement, which are all of a swipe. The page of the information shows the longest time and the pictures for a
  second, without these 50. The film at the end of a way of the camera begins with a new count.
- **Without pictures:** a layer whose part is not there, or whose CRC-32 is wrong, is drawn as a plain shape of the same size, and a font
  that is not there as the next smaller one of the firmware. A part is checked when a page uses it for the first time.

## Films

The level of a drink follows the bytes 33 to 38 of the [state](../protocol.md#state), not the time: the share of coffee, milk and water that
has flowed of the recipe gives the height from the table of the vessel. Between two states it goes on with the last speed, and never beyond
the recipe. The recipe is that of the [state](../protocol.md#state), also for a drink that was started elsewhere. Stream and level begin and
end together: the level starts when the front of the stream lands, and ends with its tail.

| Step or question                                 | Film                                                                                                                                                                                                                                                                  |
| ------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Steps 3 and 11 while the brew unit moves         | [Brew unit](#brew-unit) at work                                                                                                                                                                                                                                       |
| Step 1                                           | Heating coil that glows with the measured temperature, which stands beside it with its target. The vessel stays once something has flowed, and when at most 16 °C are missing for the drink, which takes up to 5 s. With as little missing for a rinse the empty bowl |
| Step 2                                           | Grinder                                                                                                                                                                                                                                                               |
| Step 4                                           | Vessel without a stream, then single drops                                                                                                                                                                                                                            |
| Steps 5 to 7                                     | Stream of coffee, milk or water into the vessel of the drink                                                                                                                                                                                                          |
| Step 8                                           | Water into a bowl, which 100 ml of the pump job fill after switching on, before switching off and in a rinse, else the progress; and while the milk container is cleaned out of its spout into a vessel                                                               |
| Step 9                                           | Limescale that vanishes up to half of the progress, the end of the solution                                                                                                                                                                                           |
| Step 13 after the last part, and the end         | Full vessel, last drops, then the keys `Fertig` and plus                                                                                                                                                                                                              |
| Step 13 before water or milk                     | Vessel, last drops, then the keys `Stopp`, which also ends what follows, and plus                                                                                                                                                                                     |
| Question 2, 6 with the alarm water low           | Water tank out, filled and in                                                                                                                                                                                                                                         |
| Question 3                                       | Full water tank out, and in without water                                                                                                                                                                                                                             |
| 6 and 9 without a tank, alarm water circuit      | Water tank in                                                                                                                                                                                                                                                         |
| Question 6 with the alarm grounds container full | Tray and grounds container out, emptied and in                                                                                                                                                                                                                        |
| 6 and 9 without a grounds container              | Tray and grounds container in                                                                                                                                                                                                                                         |
| Question 7, alarm 20 and others                  | Beans, and ground coffee                                                                                                                                                                                                                                              |
| Question 8, and the question of the function 79  | Brew unit out, rinsed and in                                                                                                                                                                                                                                          |
| Question 9 with another accessory                | Milk container, or water spout                                                                                                                                                                                                                                        |
| Question 4, and 5 backwards                      | Cup                                                                                                                                                                                                                                                                   |
| Before the functions 6E, 6F, 71 and 74           | Clean the milk container, descaler, water filter, empty the circuit                                                                                                                                                                                                   |

Coffee or milk comes first as in the [table of the drinks](../protocol.md#drinks). The film of a pot fills the vessel in as many parts as
there are brewings. Films have the drinks 1, 3 to 6, 8, 9, 11, 13, 14, 17, 18, 28, 29 and 33 to 39. The others show their finished picture,
which lights up from below with the same share.

### Camera

A new step does not cut to its film: the camera goes there. It draws back from the vessel until it stands on the drip tray, goes through the
front of the machine and stops before what works inside. The way out is the same backwards. `crates/screen/src/films/camera.rs` has the places.

| Film                     | Place in the machine                                             |
| ------------------------ | ---------------------------------------------------------------- |
| Vessel, bowl for a rinse | On the drip tray below the outlet                                |
| Brew unit                | Behind the front                                                 |
| Grinder                  | Above the brew unit, so the camera goes up and down between them |
| Heating coil             | Behind the brew unit, so the camera goes through it              |

- **Time:** 0.8 s from the vessel to the inside or back, 0.64 s from one film inside to another one, and at least 0.42 s for a part of a
  way. It begins and ends softly.
- **Another step on the way:** the camera goes on from its present place with its present speed.
- **Short steps:** the camera follows a step that lasts for 0.1 s. Name, step, amount and keys change at once.
- **No movement:** the first film of a program, which another one replaces within 0.1 s, questions, and the films of the descaling and of
  the milk container. The film after a question or after one of these films is also a first one.
- **Far away:** streams, rings and steam are only drawn near the vessel, as a film has them only up to the upper edge of the display.
- **Shadow of the vessel:** it ends softly on the drip tray, as a film has it only down to the lower edge of the display.
- **Front:** the parts of the machine from the hand movements at the outlet.

### Brew unit

An open view of the brew unit follows its position in the [state](../protocol.md#state), with 0.11 mm for an encoder edge. The time of a
movement is that of the motor, 3 to 5.5 s from one end to the other with 90 to 160 edges in a second. `crates/screen/src/films/brew.rs` places its
parts.

| Function           | Step  | What the state tells                                  | Film                                                                                                                                                                                                                                                                                     |
| ------------------ | ----- | ----------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `6B` Switches off  | 3     | From where it is home, then up to the end             | Brew unit, empty                                                                                                                                                                                                                                                                         |
|                    | 1     | Only with a cold boiler, at most 60 s                 | Heating coil, or the empty bowl                                                                                                                                                                                                                                                          |
|                    | 8     | 25 ml, only after a coffee                            | Water into a bowl                                                                                                                                                                                                                                                                        |
|                    | 11    | Down to 143 edges, where it can be taken out          | Brew unit, empty                                                                                                                                                                                                                                                                         |
| `6A` Switches on   | 3     | Home, then up to the end                              | Brew unit, empty                                                                                                                                                                                                                                                                         |
|                    | 1, 8  | Boiler, then 71 ml, or 100 ml after the first filling | Heating coil, water into a bowl                                                                                                                                                                                                                                                          |
|                    | 11    | Home                                                  | Brew unit, empty                                                                                                                                                                                                                                                                         |
| `01` Makes a drink | 3     | Up after the grinder                                  | Loose coffee that is pressed                                                                                                                                                                                                                                                             |
|                    | 11    | Down after the last water                             | Pressed coffee that is thrown out, from the time on at which the unit has left its highest position by 20 edges. Before it, and after milk or water: the vessel. After step 13 of the last part, and after milk as the last part, the page tells that the drink is ready, and has no key |
| `6D` Rinse         | 3, 11 | Home and up, then home                                | Brew unit, empty                                                                                                                                                                                                                                                                         |
|                    | 1, 8  | Boiler, then the water                                | Heating coil or empty bowl, water into it                                                                                                                                                                                                                                                |
| `79` Removal       | 3     | Home, up, and down to 143 edges                       | Brew unit, empty                                                                                                                                                                                                                                                                         |

- **Coffee:** the state does not tell whether coffee is in the chamber. The display concludes it: step 2 puts it in, and it is pressed above
  345 edges. Its height is the distance of both sieves, at most 9.5 mm once it was pressed.
- **Way home:** between 160 and 50 edges the floor of the chamber lifts the coffee to the rim. Below 50 edges the arm pushes it out in 0.29
  s, and it falls for 0.32 s. All is at rest after 0.82 s. It lies in the container until the machine is ready or the next coffee is ground.

## Fonts and symbols

The program itself has the font DejaVu Sans with 20 and 27 points and the symbols of the lines, with 4 bits of coverage for each point, the
format A4 of the DMA2D. The build packs runs of empty and full points, and they are unpacked at the start. The surface has the font Inter in
the sizes of `crates/pictures/src/names.rs`, digits only above 30 points. Both have ASCII, Ä Ö Ü ä ö ü ß é ° – … · × and −. Other characters
of Home Assistant are shown as `?`.

The licence of each font is beside its file. The symbols and pictures belong to this repository.

## Backlight

PB5 is the channel 2 of TIM3 with 1 kHz. A change takes 0.3 s, and the timer makes the light without the processor.

| State                                                                                                     | Light                            |
| --------------------------------------------------------------------------------------------------------- | -------------------------------- |
| Machine on                                                                                                | Brightness of the settings       |
| Standby, until the [time](../protocol.md#settings) after the last touch or change of the function is over | Brightness of the standby        |
| Standby afterwards                                                                                        | Off, also the lights of the keys |
| No valid block of the power board for 500 ms, also during its update                                      | 100 %                            |
| Update of a board or of the pictures                                                                      | Brightness of the settings       |

The first touch of a dark display only turns it on. A new function of the machine turns it on, too. The loader of the display board keeps
the light off, so the display is dark during its own update.

## Tones

The buzzer is at the channel 1 of TIM2. Two tables in the RAM, moved by the DMA with the clock of a second timer, give the period and the
width of the pulse each ms, so that a tone begins and ends softly without the processor. The volume is the largest width of the pulse:
50 % of the period for normal, 8 % for soft. An alarm has the normal one also with soft tones. Without tones only an alarm sounds, and a
tone that the user tries.

`crates/screen/src/tone.rs` has the notes.

| Event                                                        | Tones in Hz, each with its time in ms              |
| ------------------------------------------------------------ | -------------------------------------------------- |
| Key                                                          | 2600 for 12                                        |
| Switched on, switched off                                    | 1760 for 90 and 2640 for 140, and the other way    |
| Ready                                                        | 2093 for 160                                       |
| Tank, grounds container, accessory or door taken out, put in | 2349 for 60 and 1760 for 90, and the other way     |
| Drink finished                                               | 2093, 2637 and 3136 for 110 each, the last one 260 |
| Question                                                     | 2637 for 120, twice, with 80 between               |
| Alarm                                                        | 3520 for 180, three times, with 120 between        |
| Update finished                                              | 1760 and 2637 for 120 each                         |

The page of the tones plays each of them, also if they are turned off.

## Beans

Each of the four places has a name, a roast and what it changes of the recipes. The roast only sets the start, when the user chooses it:
light beans the temperature high, medium ones medium, dark ones low. It never changes the strength. The advice for the dial is `finer` or
`coarser`, without a number.

**Test espresso:** a Brew with the recipe of 40 ml for these beans. The display measures the time of step 5, without the first water of step
4, and reads the thickness of the coffee from the state. Then the user tells the taste. The advice changes one thing at a time, the first
one that is possible:

| Taste  | Coffee flowed for less than 20 s | 20 to 30 s           | More than 30 s           |
| ------ | -------------------------------- | -------------------- | ------------------------ |
| Sour   | Finer                            | Hotter, then finer   | Hotter, then more coffee |
| Bitter | Cooler, then coarser             | Cooler, then coarser | Coarser                  |
| Thin   | Finer                            | Stronger, then finer | Stronger                 |
| Strong | Weaker                           | Weaker               | Coarser, then weaker     |
| Fits   | Kept as the good cup             | Kept as the good cup | Kept as the good cup     |

The limits are the usual ones for an espresso, not measured at this machine. While the alarm 4 tells that the coffee is ground too fine the
advice is `coarser` in each case. The good cup is time and thickness. If the last three espressos with 40 ml of these beans flowed
faster or slower than it by more than a quarter, the page of the beans tells it. A single one never counts.

The test belongs to its page: leaving it forgets the test. Only while its espresso flows the keys beside the display do nothing. A test that
the power board does not begin within 5 s is given up.

## Pages

Each page is in German and in English. The keys beside the display choose which drinks are shown. The light of the chosen key is on, and the
page has its name and its tint, light blue for cold drinks also while one is made. A second press of this key shows all drinks. Then no
light is on. A drink whose accessory is not in place has a small sign at its corner: a milk container, blue for cold foam, or the water
spout. Below a large one is what to insert.

| Page           | Way to it                                               | Content                                                                                                                                                                                                                                                                                                                                                                                                    |
| -------------- | ------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Standby        | Standby, first touch                                    | Date, time, what is due, and up to 18 [tiles](module.md#tiles) of Home Assistant: three square ones below the large time, and six on each page beside it. Dots show the page, and one without tiles is left out. A line of light at the upper edge shows from where the quick settings come. The machine is turned on with its own key                                                                     |
| Drinks         | Keys hot, cold and to go                                | One drink large with its neighbours, or six small ones: a gesture from below changes between both. Drinks 1–18, 19–32 and 33–50. After the start and after each standby all drinks are shown                                                                                                                                                                                                               |
| All drinks     | Second press of a lit key                               | The same with all 50                                                                                                                                                                                                                                                                                                                                                                                       |
| Favourites     | Key favourites                                          | The favourites of the active profile, also those of other pages                                                                                                                                                                                                                                                                                                                                            |
| Recipe         | Touch of a drink                                        | Size, strength, a key with the tea that opens the page of its eight kinds, each with the temperature of its water, star for the favourites, large start. A pencil leads to the page with a slider for each amount. The dose goes along with the coffee in the same ratio, within the strengths 1 to 5. A key keeps a changed recipe. A pot shows the number of its cups with the amount of one             |
| Running        | Function other than 67 and 69                           | Name, step in words, [film](#films), amount of the liquid that flows with a bar for its share, or the progress of a program for the care, `Stopp` if the program has one. Descaling and emptying have a key to switch off instead. Step 13 shows `Fertig` and a plus for more of the same. In the step 11 after it the drink stays ready without a key, and the page tells that the grounds are thrown out |
| Question       | Question other than 0                                   | What the user has to do as a film, and a key to confirm if the [table](../protocol.md#questions) has one                                                                                                                                                                                                                                                                                                   |
| Menu           | Quick settings                                          | Care, settings, profiles, beans, information, switch off                                                                                                                                                                                                                                                                                                                                                   |
| Care           | Menu                                                    | Rinse, milk container, descaling, filter, emptying, brew unit. Each asks before it starts. In the standby each tells that the machine has to be turned on with its key. The page of the filter has a key for one that was taken out                                                                                                                                                                        |
| Settings       | Menu                                                    | One line for each with its symbol and value, and a page to change it: coffee temperature, switching off, water hardness, energy saving, language, brightness by day and in the standby, time until dark, tones with their page, remote control, the changed recipes of the profile, each with a question to go back to that of the firmware, and last the settings of the factory with a question          |
| Profiles       | Menu                                                    | Four profiles: choose, and change the name with a keyboard                                                                                                                                                                                                                                                                                                                                                 |
| Beans          | Menu                                                    | None and four beans: choose, change name, roast, dial, temperature and strength, [test](#beans), delete after a question. New beans get their name first and are then active                                                                                                                                                                                                                               |
| Information    | Menu                                                    | Six [views](#information) beside each other                                                                                                                                                                                                                                                                                                                                                                |
| Update         | [News](module.md#news) of a running or announced update | Which board gets a new firmware, its progress as a ring, and that the plug has to stay in. Afterwards whether it has worked                                                                                                                                                                                                                                                                                |
| Notes          | Line with an alarm                                      | All alarms with their symbol and what the user has to do. In the ready machine a fault has a key to acknowledge it, and few beans one for a full hopper                                                                                                                                                                                                                                                    |
| No connection  | No valid block for 500 ms                               | That the power board does not answer, or that it gets its new firmware if this was announced                                                                                                                                                                                                                                                                                                               |
| No touch panel | Touch controller silent for 3 s                         | That the display does not react, and that the plug has to be pulled                                                                                                                                                                                                                                                                                                                                        |
| Other version  | Answer to Hello                                         | Both versions, and that the power board or the display needs its update                                                                                                                                                                                                                                                                                                                                    |

- Tiles, films, the standby with its time and the test of the beans need the surface. The firmware shows all others plainly.
- The page of the update is never above a running program, a question or a fault. Before the update of the display itself it tells that
  the display stays dark for about a minute.
- The pages of the running program and of its question come by themselves and hide all others. After a drink its page of drinks comes back.
  The drinks stay at the part where they were left.
- **Moving a page:** the page follows the finger from 12 points on, goes on with its speed, and comes to rest at a drink, at a part, or
  anywhere in a list. Behind its end it follows a third of the way and springs back. A touch of a page that moves only stops it. Drinks,
  tiles and the views of the information move to the side, settings and notes up and down. A page that the user opens comes from the right
  in 0.2 s, and the one before from the left. The firmware without pictures goes on by whole parts.
- **Gestures:** they begin within 24 points of an edge and move the page with half of the way of the finger. They count from 70 points on,
  or from 30 within 0.25 s, otherwise the page springs back. From the left or right edge the page before comes, from below the drinks, and
  from above the quick settings with brightness, tones, profile, menu and the key to switch off. On the page of the drinks the one from
  below changes between one large drink and six small ones. The one from the left or right shows the time and the tiles of the standby
  there, once Home Assistant has told the time. They stay until the next such gesture or key. A line of light in the middle of the edge
  shows each of them. A touch of the upper or lower line does the same, and one of the title goes back. While a program runs or asks there
  are none, and a slider at the edge comes before them.
- **Gestures in the standby:** they are the same, and from below the standby comes. A touch of the upper 52 points opens the quick settings,
  too. They have the brightness of the standby, and the settings in the place of the key to switch off. The menu has no key for that either.
- **Drink at rest:** the large drink in the middle moves for 60 s after the last touch. A hot one steams, and a cold glass has beads of
  water, of which some run down. A light goes over a closed cup every 6 s.
- A touch of a drink for 0.7 s makes it a favourite, or takes it away. A finger that has gone 60 points touches no key any more.
- **Hot milk in ml:** the machine measures only the time of the milk. The display shows 4.18 ml for each second, with the water of the steam
  and the knob for the foam in the middle. Cold foam is shown in seconds.
- **Sliders:** a setting takes the place at which the finger leaves it. In a recipe a touch of the left or right half is one step, and a
  finger that moves takes the slider along. The beans of the strength have the same two halves.
- After 60 s without a touch a menu goes back to the drinks. The question before a program for the care, the films of the information and a
  test espresso stay for 10 minutes, as the user works at the machine.
- Drinks to go have `to go` in their name wherever they are beside others.
- Start sends a Brew with the key if nothing was changed on the page, else with the whole recipe. Only the key to keep it changes the
  EEPROM. The changes stay on the page until the power board has them.
- An outcome other than 0 is shown in words for 5 s at most. The next touch only closes it, except for Stop.
- A new machine shows its first filling by itself, as the power board starts it.
- In the standby the menu and its pages stay open. After the display was dark the tiles begin with the first page.

### Information

| View         | Content                                                                                                                                                                                                            |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Care         | What is left until the descaling, of the water filter, in the grounds container and in the water tank, each as a ring with its value. What is due or missing is amber                                              |
| Drinks       | Drinks without and with milk, hot water and milk alone with a picture. Below them iced and cold brewed ones, and the cups of the first profile with its name and of the others                                     |
| Consumption  | Water with the share for cleaning, energy of the heater with its present power, ground coffee, operating time, times switched on                                                                                   |
| Cleanings    | Rinses, descalings, cleanings of the milk container, new filters, cleanings of the brew unit, brews since the last one of them                                                                                     |
| Boards       | Versions of both boards, the radio module and the pictures, each with one that waits. Damaged blocks and packets, program that runs, longest time of a picture and pictures for a second. The key for new pictures |
| Measurements | Temperature of the heater, mains, flow, thickness of the last coffee, time until switching off, temperature of the chip, last fault                                                                                |

- Limescale and water filter lead to the question before their program, and back from there. Grounds container and tank lead to a page with
  the film of what the user does. Without the container or the tank the film inserts it.
- A full ring is good, and an empty one is due or missing.
- The ring of the tank is the water above the low level, of the learned content from the full level to the low one. After a start between
  both levels this water is not known. Then all of the ring shines faintly, and the tank has enough.
- The rings fill in 0.9 s when the page comes. Without pictures each is a bar.

## Words

The tables have the German words, and the code has the English ones beside them. The line at the bottom of the drinks and of the standby
shows each alarm for 3 s. A touch of it shows all of them with the second text. They are in `crates/screen/src/words.rs` in this order, the
most important one first:

| Alarm                            | Line                      | What the user has to do                                                                                 |
| -------------------------------- | ------------------------- | ------------------------------------------------------------------------------------------------------- |
| Boiler or its sensor             | Heizung gestört           | Netzstecker ziehen und die Maschine prüfen lassen                                                       |
| Service, not with the one before | Störung, with the fault   | Maschine aus- und wieder einschalten, and for the fault 41 Wassertank herausnehmen und wieder einsetzen |
| Tank missing                     | Wassertank fehlt          | Wassertank einsetzen                                                                                    |
| Water low                        | Wassertank füllen         | Frisches Wasser in den Tank füllen                                                                      |
| Grounds container full           | Satzbehälter leeren       | Satzbehälter leeren und 10 s draußen lassen                                                             |
| Brew unit missing                | Brühgruppe fehlt          | Brühgruppe einsetzen                                                                                    |
| Brew unit does not move          | Brühgruppe klemmt         | Brühgruppe herausnehmen, reinigen und einsetzen                                                         |
| No water flows                   | Kein Wasser fließt        | Wassertank prüfen und fest einsetzen                                                                    |
| Program waits for coffee         | Bohnen nachfüllen         | Bohnen nachfüllen und bestätigen                                                                        |
| Few beans                        | Nur noch wenige Bohnen    | Bohnen nachfüllen                                                                                       |
| Coffee ground too fine           | Mahlgrad zu fein          | Mühle eine Stufe gröber stellen, während sie mahlt                                                      |
| Too much coffee                  | Zu viel Kaffeepulver      | Weniger Kaffeepulver nehmen                                                                             |
| Milk container has to be cleaned | Milchbehälter reinigen    | Regler auf Clean drehen und die Reinigung starten                                                       |
| Descaling due                    | Entkalken fällig          | Im Menü unter Pflege das Entkalken starten                                                              |
| Water filter used up             | Wasserfilter wechseln     | Unter Pflege den neuen Filter starten oder den alten abmelden                                           |
| EEPROM                           | Speicher gestört          | Änderungen werden nicht gespeichert                                                                     |
| Radio module                     | Funkmodul antwortet nicht | Netzstecker kurz ziehen oder Fernsteuerung auf kein Modul stellen                                       |

| Question                           | Text                                                                                                                                                                           |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1, no water                        | Wassertank prüfen und fest einsetzen                                                                                                                                           |
| 1, descaling                       | Entkalken fortsetzen                                                                                                                                                           |
| 1, milk container                  | Milchbehälter jetzt reinigen                                                                                                                                                   |
| 1, brew unit                       | Brühgruppe herausnehmen, mit Wasser spülen und wieder einsetzen                                                                                                                |
| 1, others                          | Bereit für den nächsten Schritt                                                                                                                                                |
| 2, descaling                       | Gefäß leeren und wieder unterstellen. Wassertank ausspülen und mit frischem Wasser füllen. After the first rinse of a machine with a filter it also tells to insert the filter |
| 2, first filling                   | Wassertank ausspülen und mit frischem Wasser füllen                                                                                                                            |
| 2, filter                          | Wassertank füllen                                                                                                                                                              |
| 2, others                          | Wassertank füllen, dann geht es weiter, without a key                                                                                                                          |
| 3                                  | Wassertank leeren und wieder einsetzen                                                                                                                                         |
| 4                                  | Leere Tasse unterstellen                                                                                                                                                       |
| 5                                  | Tasse wegnehmen                                                                                                                                                                |
| 6 and 9, tank missing              | Wassertank einsetzen                                                                                                                                                           |
| 6 and 9, grounds container missing | Satzbehälter einsetzen                                                                                                                                                         |
| 6, others                          | Wassertank füllen, Satzbehälter leeren und 10 s draußen lassen, or both. A key switches off                                                                                    |
| 7, alarm 20                        | Bohnen nachfüllen                                                                                                                                                              |
| 7, others                          | Kaffeepulver einfüllen                                                                                                                                                         |
| 8                                  | Wassertank herausnehmen, die Brühgruppe dahinter prüfen und den Tank einsetzen                                                                                                 |
| 9, milk container                  | Milchbehälter einsetzen und Regler auf Clean drehen                                                                                                                            |
| 9, hot water, tea and care         | Wasserauslauf einsetzen                                                                                                                                                        |
| 9, drink with milk                 | Milchbehälter wieder einsetzen                                                                                                                                                 |
| 10                                 | Fertig                                                                                                                                                                         |

| Before the start of | Text                                                                                                                                                          |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rinse               | Ein Gefäß unterstellen                                                                                                                                        |
| Milk container      | Regler des Milchbehälters auf Clean drehen und ein Gefäß unterstellen                                                                                         |
| Descaling           | 100 ml Entkalker und 1 l Wasser in den Tank füllen, Wasserauslauf einsetzen und ein Gefäß mit 2 l unterstellen. With a filter first Wasserfilter herausnehmen |
| Filter              | Filter in den Tank setzen, Wasserauslauf einsetzen und ein Gefäß unterstellen                                                                                 |
| Emptying            | Wasserauslauf einsetzen und ein Gefäß unterstellen                                                                                                            |
| Brew unit           | Die Maschine fährt die Brühgruppe so, dass sie herausgenommen werden kann                                                                                     |
| Factory settings    | Einstellungen, Rezepte, Profile und Bohnen werden gelöscht                                                                                                    |
