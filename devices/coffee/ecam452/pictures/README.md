# Pictures of the display

Sources and finished parts of all pictures, films, keys and fonts of the [surface](../docs/display-firmware.md). All of it is own work under
GPL-3.0-only, except the font in `parts/fonts`: its `.bin` files are made from Inter and stay under the
[OFL-1.1](parts/fonts/LICENSE).
[Pictures of the display](../docs/display-pictures.md) has the formats and the flash.

![Demo film](preview/demo-en.webp)

![Pages](preview/en.png)

| Path                       | Contents                                                                                       |
| -------------------------- | ---------------------------------------------------------------------------------------------- |
| `parts`                    | Finished parts for the [tool](../tools/pictures), which makes the file for the radio module      |
| `preview`                  | Pages as the [firmware draws them](../crates/screen/README.md), and the demo film of the same code, in German and English |
| `texts.py`                 | All words in both languages                                                                    |
| `metal.py`, `controls.py`  | Keys, controls and discs of one metal under one light, and how a page puts them together       |
| `scene.py`, `tex*.py`      | Light, glass, porcelain and liquids, and the surfaces of the liquids                           |
| `drinks.py`, `export.py`   | The 41 drinks and their four sizes                                                             |
| `cups.py`, `glasses.py`, `geo.py`, `drops.py`, `steam.py`, `grind.py`, `coil.py`, `flow.py` | Vessels, streams and steam of the films |
| `film.py`, `films.py`      | Films of the drinks                                                                            |
| `care.py`, `view.py`, `guides.py` | Machine with its parts, and the films of the care and of the hand movements             |
| `brew.py`                  | Brew unit at work, whose parts the firmware moves                                              |
| `pg.py`, `pages.py`        | Drafts of the pages                                                                             |
| `preview.py`               | Sheets and demo film from what the firmware draws                                              |
| `dew.py`                   | Water drops at a cold glass                                                                     |
| `finish.py`, `store.py`    | Keys, signs, fonts and tables, and how a part is written                                        |

## Making them again

Python 3.13 with the packages `bpy` 5.3, `numpy` and `pillow`, `ffmpeg`, and the font Inter in
`/usr/share/fonts/opentype/inter`, as the package `fonts-inter` of Debian has it:

```sh
PYTHON=venv/bin/python ./make.sh            # everything, some hours
PYTHON=venv/bin/python ./make.sh metal parts pages
```

What is rendered goes to `work`, which Git ignores. A new part gets its name at the end of its list in `crates/pictures/src/names.rs` first.

The firmware itself draws the preview. `<work>/pages` and `<work>/film` come from the example of
[`crates/screen`](../crates/screen/README.md), and need `pillow` only:

```sh
cargo run --release -p ecam-screen --features surface --example pages -- <work>/pages <flash.bin>
cargo run --release -p ecam-screen --features surface --example pages -- <work>/film <flash.bin> film
python3 pictures/preview.py <work>
```

## Look

- **Background:** nearly black with a faint glow in the tint of the filter, never stored.
- **Metal:** keys and discs are of satin black metal with a fine bright edge. Start and Done are of copper. Nothing else has boxes, except
  the tiles of Home Assistant and the caps of the keyboard.
- **Light:** symbols, the progress and the rings of the care are a thin line of light set into the metal.
- **Streams** begin above the picture. No outlet is shown while a drink is made.
- **Text:** never below 20 points for what the user needs, 15 to 18 for names of tiles and details.
