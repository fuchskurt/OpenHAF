# ecam-screen

Pages of the display and its talk with the power board, see [docs/display/firmware.md](../../docs/display/firmware.md). It knows no chip: a
page is a list of areas and masks, which the DMA2D of the display board draws.

| Module   | Contents                                                                                               |
| -------- | ------------------------------------------------------------------------------------------------------ |
| `action` | Keys beside the display, pages and what a touch does                                                   |
| `advice` | Advice for beans from the time and the taste of a test espresso, feature `surface`                     |
| `boxes`  | Parts of a picture that differ from the one before, feature `surface`                                  |
| `brew`   | Brew unit that follows its measured position, feature `surface`                                        |
| `camera` | Movement from one film to the next one through the machine, feature `surface`                          |
| `client` | Talk with the power board and the radio module: Hello, requests, state, changed values, tiles and news |
| `face`   | Masks of the characters and symbols of the program itself                                              |
| `film`   | Streams and levels that follow the measured amounts, feature `surface`                                 |
| `font`   | Kinds of texts with their fonts                                                                        |
| `hand`   | Loops of the hand movements, drawn with the feature `surface`                                          |
| `keys`   | Which touch key a finger means                                                                         |
| `light`  | Brightness, and the dark display in the standby                                                        |
| `line`   | Short texts with numbers                                                                               |
| `pace`   | Pictures for a second: each one of the display or every second one, feature `surface`                  |
| `pages`  | Drawing of each page                                                                                   |
| `paint`  | Place of each shape and its drawing into a strip, feature `surface`                                    |
| `roll`   | Movement of a page with the finger                                                                     |
| `scene`  | Colours, areas, texts, keys, and the list of the shapes of a page with what can be touched             |
| `screen` | Page that is shown, and what a touch changes                                                           |
| `store`  | Values that the power board has sent                                                                   |
| `symbol` | Names of the symbols, which `build/symbols.rs` draws                                                   |
| `tone`   | Notes of each tone                                                                                     |
| `topic`  | Settings with what can be chosen                                                                       |
| `touch`  | Messages of the touch controller                                                                       |
| `turns`  | What is drawn of a film whose changes take longer than a picture, feature `surface`                    |
| `vessel` | Pictures of the drinks, feature `surface`                                                              |
| `words`  | Words in German and in English                                                                         |

Without features it has all pages with plain areas. The feature `surface` adds the parts of the external flash, films, tiles and the test of
the beans. A part that is not in the flash is drawn plainly.

The build draws the masks from the font in `font`, which has its [licence](font/LICENSE) beside it, and from the lines of
`build/symbols.rs`.

This draws each page in both languages as a PNG into a folder, with the code of the display. The flash comes from
`tools/pictures` with `--flash`, and without it the pages are plain:

```sh
cargo run --release -p ecam-screen --features surface --example pages -- <folder> [flash.bin]
```

With a third argument `film` it draws the pictures of the demo film instead, 20 for a second.
