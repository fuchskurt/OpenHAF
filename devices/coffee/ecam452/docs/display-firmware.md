# Firmware of the display board

It shows the state of the power board and sends it the wishes of the user. It keeps no recipe, no profile and no setting of its own: after
each start it says Hello and gets everything. [Protocol](protocol.md) has the messages, [Display board](display.md) the pins and
[Link and updates](display-update.md) the blocks.

## Tasks

The firmware runs on Embassy with one executor. Each peripheral belongs to one task, and every wait has a timeout.

| Task         | Waits for                                       | Does                                                                     |
| ------------ | ----------------------------------------------- | ------------------------------------------------------------------------ |
| `link`       | Time of the next block, end of the DMA of SPI2  | Exchanges blocks, says Hello, repeats the request of the user until its answer comes, acknowledges changed values, answers the messages of an update |
| `touch`      | Falling edge of PE1                             | Reads the message of the touch controller over I2C with DMA, and makes a press, a release or a key of it |
| `screen`     | Touch, new state, changed value, answer         | Chooses the page, draws it into the hidden picture and shows it with the next frame |
| `light`      | Touch, function of the machine, end of a time   | Brightness of the display, lights of the keys                            |
| `sound`      | Order of `screen`                               | Tones of the buzzer with TIM2, if the setting allows them                |
| `supervisor` | Time                                            | Feeds the watchdog while `link` and `screen` go on                       |

A press of Stop replaces a request that waits. A request without an answer for 1 s is given up
and shown.

## Memory

| Place                    | Size    | Use                                                                      |
| ------------------------ | ------- | ------------------------------------------------------------------------ |
| 0x08008000 to 0x0801FFEF | 98288   | Firmware with fonts and symbols. About 40 KB are for fonts and symbols   |
| 0x24000000               | 307200  | First picture, 480 x 320 points of RGB565                                |
| 0x2404B000               | 307200  | Second picture                                                           |
| 0x24096000               | 434176  | Buffers of the DMA, else free                                            |
| DTCM                     | 131072  | Stack and variables                                                      |

The external flash stays unused. The DTCM cannot be reached by the DMA, except by the MDMA, so each buffer of a transfer is in the AXI SRAM.

- The LTDC reads one picture while the other one is drawn. Its address changes at the reload in the vertical blanking.
- The DMA2D fills areas, copies the last picture and blends glyphs and symbols with a colour. The processor draws no single points of
  them.
- The picture is scanned column by column from the right, see [Parts](display.md#parts). The build turns glyphs and symbols accordingly.

## Fonts and symbols

The build draws them from files in `boards/display` and puts them into the firmware with 4 bits of coverage for each point, the format A4 of
the DMA2D.

| Use                  | Height | Characters                                         | Room about |
| -------------------- | ------ | -------------------------------------------------- | ---------- |
| Small text           | 18     | ASCII, Ä Ö Ü ä ö ü ß é ° – … · × −                 | 6 KB       |
| Text, names of tiles | 26     | The same                                           | 13 KB      |
| Amounts              | 44     | Digits, comma, minus                               | 5 KB       |
| Symbols              | 48     | Cup, glass with milk, water, tea, ice, pot, mug, star, tank, container, drop, gear | 14 KB |

The font is DejaVu Sans, whose licence allows its use in a program under the GPL-3.0. Its licence is beside its file. The symbols belong to this
repository. Characters without a glyph are shown as `?`.

## Backlight

PB5 is the channel 2 of TIM3 with 1 kHz. A change takes 0.3 s, and the timer makes the light without the processor.

| State                                                     | Light                                                 |
| --------------------------------------------------------- | ----------------------------------------------------- |
| Machine on                                                | Brightness of the settings                            |
| Standby, for 30 s after the last touch or change of the function | Brightness of the settings                     |
| Standby afterwards                                        | Off, also the lights of the keys                      |
| No valid block of the power board for 500 ms, or an update | 100 %                                                |

The first touch of a dark display only turns it on. A new function of the machine turns it on, too.

## Pages

The pages have a dark background and tiles of at least 144 x 120 points, six on a page. A header of 40 points has the name of the page, the
profile and the way back, and a swipe or an arrow shows the next six tiles. Each text is German.

| Page            | Way to it                     | Content                                                                       |
| --------------- | ----------------------------- | ----------------------------------------------------------------------------- |
| Off             | Standby                       | Large tile to switch on                                                       |
| Drinks          | Keys hot, cold and to go      | Tiles with symbol and name, drinks 1–18, 19–32 and 33–50. The light of the key is on |
| Favourites      | Key favourites                | The favourites of the active profile, also those of other pages               |
| Recipe          | Touch of a drink              | Size, strength, amounts and tea temperature with minus and plus, star for the favourites, keep, back to the original recipe, large start |
| Running         | Function other than 67 and 69 | Name, step in words, progress, amounts, large stop. Step 13 shows a tile for more of the same |
| Question        | Question other than 0         | What the user has to do, and a tile to confirm if the [table](protocol.md#questions) has one |
| Menu            | Symbol in the header          | Care, settings, profiles, beans, information, switch off                      |
| Care            | Menu                          | Rinse, milk container, descaling, filter, emptying, brew unit. Each asks before it starts |
| Settings        | Menu                          | Coffee temperature, switching off, water hardness, energy saving, tones, remote control, brightness, settings of the factory |
| Profiles        | Menu                          | Four profiles: choose, and change the name with a keyboard                    |
| Beans           | Menu                          | None and four beans: choose, and change name, dial, temperature and strength  |
| Information     | Menu                          | Versions of both boards, counters, shares for the care, last fault, damaged blocks and packets |
| No connection   | No valid block for 500 ms     | That the power board does not answer                                          |
| Other version   | Answer to Hello               | Both versions, and that the power board or the display needs its update       |

- The pages of the running program and of its question come by themselves and hide all others. Afterwards the last page comes back.
- After 60 s without a touch a menu goes back to the drinks.
- Start sends a Brew with the key if nothing was changed on the page, else with the whole recipe. Only the tile to keep it changes the
  EEPROM.
- An outcome other than 0 is shown in words until the next touch, for 5 s at most.
- A new machine shows its first filling by itself, as the power board starts it.

## Words

| Alarm, missing part or fault     | Text                                                    |
| -------------------------------- | ------------------------------------------------------- |
| Water low                        | Wassertank füllen                                       |
| Tank missing                     | Wassertank einsetzen                                    |
| Grounds container full           | Satzbehälter leeren und 10 s draußen lassen             |
| Grounds container missing        | Satzbehälter einsetzen                                  |
| Program waits for coffee         | Bohnen nachfüllen, dann bestätigen                      |
| Few beans                        | Nur noch wenige Bohnen                                  |
| Coffee ground too fine           | Mühle gröber stellen                                    |
| Too much coffee                  | Weniger Kaffeepulver nehmen                             |
| Milk container has to be cleaned | Milchbehälter reinigen: Regler auf Clean drehen         |
| Descaling due                    | Entkalken                                               |
| Water filter used up             | Wasserfilter wechseln                                   |
| Brew unit missing                | Brühgruppe einsetzen                                    |
| Brew unit does not move          | Brühgruppe herausnehmen, reinigen und einsetzen         |
| No water flows                   | Tank prüfen, dann bestätigen                            |
| Boiler or its sensor             | Heizung gestört: Netzstecker ziehen                     |
| Service                          | Störung, darunter der Fehler in Worten                  |
| EEPROM                           | Änderungen werden nicht gespeichert                     |
| Radio module                     | Funkmodul antwortet nicht                               |

| Question                       | Text                                                     |
| ------------------------------ | -------------------------------------------------------- |
| 1, descaling                   | Entkalken fortsetzen. Without water that flows: Tank prüfen und wieder einsetzen |
| 1, milk container              | Milchbehälter jetzt reinigen                             |
| 1, brew unit                   | Brühgruppe herausnehmen, spülen und einsetzen            |
| 1, no water                    | Tank prüfen und wieder einsetzen                         |
| 1, others                      | Name of the program and Weiter                           |
| 2                              | Tank ausspülen und mit frischem Wasser füllen            |
| 3                              | Tank leeren und wieder einsetzen                         |
| 4                              | Leere Tasse unterstellen                                 |
| 5                              | Tasse wegnehmen                                          |
| 6                              | Tank füllen und Satzbehälter leeren                      |
| 7                              | Bohnen nachfüllen                                        |
| 8                              | Tank herausnehmen, Brühgruppe dahinter prüfen, Tank einsetzen |
| 9                              | Fehlendes Teil einsetzen                                 |
| 10                             | Name of the program and Fertig                           |

| Before the start of | Text                                                                              |
| ------------------- | --------------------------------------------------------------------------------- |
| Rinse               | Gefäß unterstellen                                                                |
| Milk container      | Regler auf Clean drehen, Gefäß unterstellen                                       |
| Descaling           | Entkalker und Wasser in den Tank, Wasserauslauf einsetzen, Gefäß mit 2 l unterstellen |
| Filter              | Filter in den Tank, Wasserauslauf einsetzen, Gefäß unterstellen                   |
| Emptying            | Wasserauslauf einsetzen, Gefäß unterstellen                                       |
| Brew unit           | Die Maschine fährt die Brühgruppe zum Herausnehmen                                |
| Factory settings    | Einstellungen, Rezepte, Profile und Bohnen werden gelöscht                        |

Alarms that do not stop the machine are a line at the bottom of the drinks, one after the other.
