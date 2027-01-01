# Firmware of the display board

It shows the state of the power board and sends it the wishes of the user. It keeps no recipe, no profile and no setting of its own: after
each start it says Hello and gets everything. [Protocol](protocol.md) has the messages, [Display board](display.md) the pins and
[Link and updates](display-update.md) the blocks.

## Tasks

The firmware runs on Embassy with one executor. Each peripheral belongs to one task, and every wait for hardware has a timeout. Pages,
words, touches and the talk with the power board are in [`crates/screen`](../crates/screen/README.md), which knows no chip, and
`boards/display` has the tasks and drivers.

| Task         | Waits for                                       | Does                                                                     |
| ------------ | ----------------------------------------------- | ------------------------------------------------------------------------ |
| `link`       | Time of the next block, end of the DMA of SPI2  | Exchanges blocks, says Hello, repeats the request of the user until its answer comes, acknowledges changed values, answers the messages of an update |
| `touch`      | Low level of PE1, 10 s without a message        | Reads the message of the touch controller at I2C3, and makes a touch or a key of it. Asks a controller without a message whether it still answers |
| `screen`     | Touch, news of the power board, 0.5 s           | Makes the list of the shapes of the page. If it differs from the last one, the DMA2D draws it into the hidden picture, and the next frame shows it |
| `light`      | Order of `screen`                               | Brightness of the display, lights of the keys                            |
| `sound`      | Order of `screen`                               | Tones of the buzzer with TIM2, if the setting allows them                |
| `supervisor` | Time                                            | Feeds the watchdog while `link` and `screen` go on                       |

- A press of Stop acts at once and replaces all requests that wait. A change is repeated while it is touched, and all others act at the
  end of the touch.
- A request without an answer for 1 s is given up and shown.
- A finger without a message for 10 s is lost. It does nothing any more, also if it moves again, until it has left the display.
- A second touch at the same place within 0.7 s does nothing if that place does something else by now. In the first 0.7 s of a page that
  came by itself only Stop acts, if the touch before was not at the same place.
- A touch controller that fails five times in a row is sought again, after nine clock pulses that free the bus. After 3 s without one the
  chip is reset. Until the controller is found the display says no Hello, so the power board ends the program and starts none, and a page
  tells it after 3 s.
- A fault of the processor resets the chip, and the loader starts the firmware again.

## Clocks and supply

The processor has the HSI with 64 MHz as after a reset, and the buses of the peripherals have 32 MHz. PLL3 makes 11 MHz for the points of the
display. The crystal is not used. The supply of the core (`PWR_CR3`) keeps the value of a reset: the register takes one write until the supply
is lost, and a wrong one stops the chip. The voltage of the core has the scale 1, as Embassy stops with the scales 2 and 3 of this chip.

## Memory

| Place                    | Size    | Use                                                                      |
| ------------------------ | ------- | ------------------------------------------------------------------------ |
| 0x08008000 to 0x0801FFEF | 98288   | Firmware with the packed fonts and symbols                               |
| 0x24000000               | 307200  | First picture, 480 x 320 points of RGB565                                |
| 0x2404B000               | 307200  | Second picture                                                           |
| 0x24096000               | 434176  | Blocks of the link, unpacked fonts and symbols, else free                |
| DTCM                     | 131072  | Stack and variables                                                      |

The external flash stays unused. The DTCM cannot be reached by the DMA, except by the MDMA, so each buffer of a transfer is in the AXI SRAM.

- The LTDC reads one picture while the other one is drawn. Its address changes at the reload in the vertical blanking.
- The DMA2D fills areas and blends characters and symbols with a colour. The processor draws no points.
- The picture is scanned column by column from the right, see [Parts](display.md#parts). The build turns characters and symbols accordingly.

## Fonts and symbols

The build of `crates/screen` draws them with 4 bits of coverage for each point, the format A4 of the DMA2D, and packs runs of empty and full
points: 38530 bytes take 20881 bytes of the flash. They are unpacked at the start.

| Use                  | Height of a line | Characters                                            |
| -------------------- | ---------------- | ----------------------------------------------------- |
| Small text           | 20               | ASCII, Ä Ö Ü ä ö ü ß é ° – … · × −                    |
| Text                 | 27               | The same                                              |
| Amounts              | 52               | Digits, comma, minus                                  |
| Symbols of tiles     | 48               | 22 symbols, such as cups, glasses, tank and gear      |
| Symbols of lines     | 24               | 12 symbols, such as arrows, star, plus and pencil     |

The font is DejaVu Sans, whose licence allows its use in a program under the GPL-3.0. Its licence is beside its file. The symbols belong to this
repository. Characters without a mask are shown as `?`.

## Backlight

PB5 is the channel 2 of TIM3 with 1 kHz. A change takes 0.3 s, and the timer makes the light without the processor.

| State                                                     | Light                                                 |
| --------------------------------------------------------- | ----------------------------------------------------- |
| Machine on                                                | Brightness of the settings                            |
| Standby, for 30 s after the last touch or change of the function | Brightness of the settings                     |
| Standby afterwards                                        | Off, also the lights of the keys                      |
| No valid block of the power board for 500 ms, also during its update | 100 %                                     |

The first touch of a dark display only turns it on. A new function of the machine turns it on, too. The loader of the display board keeps
the light off, so the display is dark during its own update.

## Pages

The pages have a dark background and tiles of 149 x 120 points, six on a page. A head of 40 points has the name of the page, the
profile and the way to the menu or back, and a swipe or an arrow shows the next six tiles. Each text is German. A drink whose accessory is
not in place has a grey symbol.

| Page            | Way to it                     | Content                                                                       |
| --------------- | ----------------------------- | ----------------------------------------------------------------------------- |
| Off             | Standby                       | Large tile to switch on                                                       |
| Drinks          | Keys hot, cold and to go      | Tiles with symbol and name, drinks 1–18, 19–32 and 33–50. The light of the key is on. After the start and after each standby the favourites come first, or the hot drinks if there are none |
| Favourites      | Key favourites                | The favourites of the active profile, also those of other pages               |
| Recipe          | Touch of a drink              | Size, strength, amounts and tea temperature with minus and plus, star for the favourites, large start. A key keeps a changed recipe, or goes back to that of the firmware. A pot shows the number of its cups with the amount of one |
| Running         | Function other than 67 and 69 | Name, step in words, progress, amounts, large stop if the program has one. Descaling and emptying have a key to switch off instead. Step 13 shows a tile for more of the same |
| Question        | Question other than 0         | What the user has to do, and a tile to confirm if the [table](protocol.md#questions) has one |
| Menu            | Symbol in the header          | Care, settings, profiles, beans, information, switch off                      |
| Care            | Menu                          | Rinse, milk container, descaling, filter, emptying, brew unit. Each asks before it starts. In the standby each only offers to switch on. The page of the filter has a key for one that was taken out |
| Settings        | Menu                          | Coffee temperature, switching off, water hardness, energy saving, tones, remote control, brightness, settings of the factory |
| Profiles        | Menu                          | Four profiles: choose, and change the name with a keyboard                    |
| Beans           | Menu                          | None and four beans: choose, change name, dial, temperature and strength, delete. New beans get their name first and are then active |
| Information     | Menu                          | Versions of both boards, counters, shares for the care, last fault, damaged blocks and packets |
| Notes           | Line with an alarm            | All alarms with what the user has to do. In the ready machine a fault has a key to acknowledge it, and few beans one for a full hopper |
| No connection   | No valid block for 500 ms     | That the power board does not answer                                          |
| No touch panel  | Touch controller silent for 3 s | That the display does not react, and that the plug has to be pulled    |
| Other version   | Answer to Hello               | Both versions, and that the power board or the display needs its update       |

- The pages of the running program and of its question come by themselves and hide all others. After a drink its page of drinks comes back.
  The drinks stay at the part where they were left. A key beside the display shows the first one.
- After 60 s without a touch a menu goes back to the drinks.
- Start sends a Brew with the key if nothing was changed on the page, else with the whole recipe. Only the tile to keep it changes the
  EEPROM. The changes stay on the page until the power board has them.
- An outcome other than 0 is shown in words for 5 s at most. The next touch only closes it, except for Stop.
- A new machine shows its first filling by itself, as the power board starts it.
- In the standby the menu and its pages stay open, and instead of the drinks there is the tile to switch on.

## Words

The line at the bottom of the drinks and of the standby shows each alarm for 3 s. A touch of it shows all of them with the second text. They
are in `crates/screen/src/words.rs` in this order, the most important one first:

| Alarm                            | Line                      | What the user has to do                                  |
| -------------------------------- | ------------------------- | -------------------------------------------------------- |
| Boiler or its sensor             | Heizung gestört           | Netzstecker ziehen und die Maschine prüfen lassen        |
| Service, not with the one before | Störung, with the fault   | Maschine aus- und wieder einschalten, and for the fault 41 Wassertank herausnehmen und wieder einsetzen |
| Tank missing                     | Wassertank fehlt          | Wassertank einsetzen                                     |
| Water low                        | Wassertank füllen         | Frisches Wasser in den Tank füllen                       |
| Grounds container full           | Satzbehälter leeren       | Satzbehälter leeren und 10 s draußen lassen              |
| Brew unit missing                | Brühgruppe fehlt          | Brühgruppe einsetzen                                     |
| Brew unit does not move          | Brühgruppe klemmt         | Brühgruppe herausnehmen, reinigen und einsetzen          |
| No water flows                   | Kein Wasser fließt        | Wassertank prüfen und fest einsetzen                     |
| Program waits for coffee         | Bohnen nachfüllen         | Bohnen nachfüllen und bestätigen                         |
| Few beans                        | Nur noch wenige Bohnen    | Bohnen nachfüllen                                        |
| Coffee ground too fine           | Mahlgrad zu fein          | Mühle eine Stufe gröber stellen, während sie mahlt       |
| Too much coffee                  | Zu viel Kaffeepulver      | Weniger Kaffeepulver nehmen                              |
| Milk container has to be cleaned | Milchbehälter reinigen    | Regler auf Clean drehen und die Reinigung starten        |
| Descaling due                    | Entkalken fällig          | Im Menü unter Pflege das Entkalken starten               |
| Water filter used up             | Wasserfilter wechseln     | Unter Pflege den neuen Filter starten oder den alten abmelden |
| EEPROM                           | Speicher gestört          | Änderungen werden nicht gespeichert                      |
| Radio module                     | Funkmodul antwortet nicht | Netzstecker kurz ziehen oder Fernsteuerung auf kein Modul stellen |

| Question                       | Text                                                     |
| ------------------------------ | -------------------------------------------------------- |
| 1, no water                    | Wassertank prüfen und fest einsetzen                     |
| 1, descaling                   | Entkalken fortsetzen                                     |
| 1, milk container              | Milchbehälter jetzt reinigen                             |
| 1, brew unit                   | Brühgruppe herausnehmen, mit Wasser spülen und wieder einsetzen |
| 1, others                      | Bereit für den nächsten Schritt                          |
| 2, descaling and first filling | Wassertank ausspülen und mit frischem Wasser füllen      |
| 2, filter                      | Wassertank füllen                                        |
| 2, others                      | Wassertank füllen, dann geht es weiter, without a key    |
| 3                              | Wassertank leeren und wieder einsetzen                   |
| 4                              | Leere Tasse unterstellen                                 |
| 5                              | Tasse wegnehmen                                          |
| 6 and 9, tank missing          | Wassertank einsetzen                                     |
| 6 and 9, grounds container missing | Satzbehälter einsetzen                               |
| 6, others                      | Wassertank füllen, Satzbehälter leeren und 10 s draußen lassen, or both. A key switches off |
| 7, alarm 20                    | Bohnen nachfüllen                                        |
| 7, others                      | Kaffeepulver einfüllen                                   |
| 8                              | Wassertank herausnehmen, die Brühgruppe dahinter prüfen und den Tank einsetzen |
| 9, milk container              | Milchbehälter einsetzen und Regler auf Clean drehen      |
| 9, hot water, tea and care     | Wasserauslauf einsetzen                                  |
| 9, drink with milk             | Milchbehälter wieder einsetzen                           |
| 10                             | Fertig                                                   |

| Before the start of | Text                                                                              |
| ------------------- | --------------------------------------------------------------------------------- |
| Rinse               | Ein Gefäß unterstellen                                                            |
| Milk container      | Regler des Milchbehälters auf Clean drehen und ein Gefäß unterstellen             |
| Descaling           | Entkalker und Wasser in den Tank füllen, Wasserauslauf einsetzen und ein Gefäß mit 2 l unterstellen |
| Filter              | Filter in den Tank setzen, Wasserauslauf einsetzen und ein Gefäß unterstellen     |
| Emptying            | Wasserauslauf einsetzen und ein Gefäß unterstellen                                |
| Brew unit           | Die Maschine fährt die Brühgruppe so, dass sie herausgenommen werden kann         |
| Factory settings    | Einstellungen, Rezepte, Profile und Bohnen werden gelöscht                        |
