# Pictures of the display

Sources and finished parts of all pictures, films, keys and fonts of the [surface](../docs/display/firmware.md). All of it is own work under
GPL-3.0-only, except the font in `parts/fonts`: its `.bin` files are made from Inter and stay under the
[OFL-1.1](parts/fonts/LICENSE).
[Pictures of the display](../docs/display/pictures.md) has the formats and the flash.

![Demo film](preview/demo-en.webp)

![Pages](preview/en.png)

| Path         | Contents                                                                                                                  |
| ------------ | ------------------------------------------------------------------------------------------------------------------------- |
| `parts`      | Finished parts for the [tool](../tools/pictures), which makes the file for the radio module                               |
| `preview`    | Pages as the [firmware draws them](../crates/screen/README.md), and the demo film of the same code, in German and English |
| `render`     | Scripts that make the parts                                                                                               |
| `make.sh`    | Runs them in their order                                                                                                  |
| `preview.py` | Sheets and demo film from what the firmware draws                                                                         |

| Folder of `render` | Contents                                                                               |
| ------------------ | -------------------------------------------------------------------------------------- |
| `common`           | All words in both languages, the background, and how a part is written                 |
| `scene`            | Light, glass, porcelain and liquids, and the cameras of the vessels and of the machine |
| `surfaces`         | Surfaces of the liquids                                                                |
| `drinks`           | The 41 drinks and their four sizes                                                     |
| `vessels`          | Cups, glasses, drops, steam, beans, heating coil, and the water drops at a cold glass  |
| `machine`          | Machine with its parts, and the brew unit at work, whose parts the firmware moves      |
| `controls`         | Keys, controls and discs of one metal under one light, signs, fonts and tables         |
| `films`            | Films of the drinks, of the care and of the hand movements, with their streams         |
| `pages`            | Drafts of the pages                                                                    |

## Making them again

Python 3.13 with the packages `bpy` 5.3, `numpy` and `pillow`, `ffmpeg`, and the font Inter in
`/usr/share/fonts/opentype/inter`, as the package `fonts-inter` of Debian has it:

```sh
PYTHON=venv/bin/python ./make.sh            # everything, some hours
PYTHON=venv/bin/python ./make.sh metal parts pages
venv/bin/python -m render.films.films espresso  # a single script, in this folder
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
