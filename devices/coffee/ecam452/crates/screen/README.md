# ecam-screen

Pages of the display and its talk with the power board, see [docs/display-firmware.md](../../docs/display-firmware.md). It knows no chip: a
page is a list of areas and masks, which the DMA2D of the display board draws.

| Module   | Contents                                                                                         |
| -------- | ------------------------------------------------------------------------------------------------ |
| `action` | Keys beside the display, pages and what a touch does                                             |
| `client` | Talk with the power board: Hello, requests with their answers, state and changed values          |
| `face`   | Masks of the characters and symbols with their tables                                            |
| `keys`   | Which touch key a finger means                                                                    |
| `light`  | Brightness, and the dark display in the standby                                                  |
| `line`   | Short texts with numbers                                                                         |
| `pages`  | Drawing of each page                                                                             |
| `scene`  | Colours, areas, texts, and the list of the shapes of a page with what can be touched             |
| `screen` | Page that is shown, and what a touch changes                                                     |
| `store`  | Values that the power board has sent                                                             |
| `symbol` | Names of the symbols, which `build/symbols.rs` draws                                             |
| `touch`  | Messages of the touch controller                                                                 |
| `words`  | German words for alarms, questions, steps and settings                                           |

The build draws the masks from the font in `font`, which has its [licence](font/LICENSE) beside it, and from the lines of `build/symbols.rs`.

This draws each page as a PNG into a folder, with the same shapes as on the display:

```sh
cargo run -p ecam-screen --example pages -- <folder>
```
