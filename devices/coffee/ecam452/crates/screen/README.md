# ecam-screen

Pages of the display and its talk with the power board, see [docs/display/firmware.md](../../docs/display/firmware.md). It knows no chip: a
page is a list of areas and masks, which the DMA2D of the display board draws.

| Module          | Contents                                                                                               |
| --------------- | ------------------------------------------------------------------------------------------------------ |
| `action`        | Keys beside the display, pages and what a touch does                                                   |
| `advice`        | Advice for beans from the time and the taste of a test espresso, feature `surface`                     |
| `client`        | Talk with the power board and the radio module: Hello, requests, state, changed values, tiles and news |
| `light`         | Brightness, and the dark display in the standby                                                        |
| `pages`         | Drawing of each page                                                                                   |
| `screen`        | Page that is shown, and what a touch changes                                                           |
| `store`         | Values that the power board has sent                                                                   |
| `tone`          | Notes of each tone                                                                                     |
| `topic`         | Settings with what can be chosen                                                                       |
| `words`         | Words in German and in English                                                                         |
| `draw/boxes`    | Parts of a picture that differ from the one before, feature `surface`                                  |
| `draw/face`     | Masks of the characters and symbols of the program itself                                              |
| `draw/font`     | Kinds of texts with their fonts                                                                        |
| `draw/line`     | Short texts with numbers                                                                               |
| `draw/paint`    | Place of each shape and its drawing into a strip, feature `surface`                                    |
| `draw/scene`    | Colours, areas, texts, keys, and the list of the shapes of a page with what can be touched             |
| `draw/symbol`   | Names of the symbols, which `build/symbols.rs` draws                                                   |
| `films/brew`    | Brew unit that follows its measured position, feature `surface`                                        |
| `films/camera`  | Movement from one film to the next one through the machine, feature `surface`                          |
| `films/film`    | Streams and levels that follow the measured amounts, feature `surface`                                 |
| `films/hand`    | Loops of the hand movements, drawn with the feature `surface`                                          |
| `films/milk`    | Milk in ml from the time of the machine                                                                |
| `films/pace`    | Pictures for a second: each one of the display or every second one, feature `surface`                  |
| `films/turns`   | What is drawn of a film whose changes take longer than a picture, feature `surface`                    |
| `films/vessel`  | Pictures of the drinks, feature `surface`                                                              |
| `input/gesture` | Edges of the display where a gesture begins                                                            |
| `input/keys`    | Which touch key a finger means                                                                         |
| `input/roll`    | Movement of a page with the finger                                                                     |
| `input/touch`   | Messages of the touch controller                                                                       |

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
