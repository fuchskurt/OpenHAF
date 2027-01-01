# ecam-messages

What the power board and the display board share of their messages, see [docs/protocol.md](../../docs/protocol.md). It knows no chip and has
no state.

| Module    | Contents                                                                                    |
| --------- | ------------------------------------------------------------------------------------------- |
| `book`    | Changed recipes in the 47 places of the EEPROM: which one counts, and which place changes   |
| `drink`   | The 50 drinks with their names, pages, accessories and the recipes of the firmware          |
| `name`    | Names of 16 bytes for profiles and beans                                                    |
| `recipe`  | Sizes, strengths, keys and recipes with their bytes, and the recipe of the program          |
| `request` | Requests with their contents, outcomes and the answer to Hello                              |
| `setting` | Settings, profiles, favourites and beans with their numbers and values                      |
| `state`   | State of the machine, its functions and steps                                               |
| `values`  | Messages with changed values                                                                |

The component for ESPHome has its own coding of the same messages.
