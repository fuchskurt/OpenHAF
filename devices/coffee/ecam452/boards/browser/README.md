# ecam452-browser

Page with the whole display and a simulated machine, one HTML file without a server:

```sh
cargo make browser [folder or file]  # display.html, by default in the folder of the device
```

| Part        | Contents                                                                                  |
| ----------- | ----------------------------------------------------------------------------------------- |
| `page.html` | Template of the page with its style and script, in English and German                     |
| `exports`   | Functions that the page calls                                                             |
| `stage`     | Display board without its chip: pages, touches, exchange with the power board and drawing |
| `file`      | Unpacks the file of [tools/pictures](../../tools/pictures)                                |
| `checksum`  | Check values of the pictures                                                              |

- **Display:** [ecam-screen](../../crates/screen/README.md) with the feature `surface` draws only what has changed, as on the board. The points
  have 8 bits for each colour, without the pattern for RGB565.
- **Machine:** `play` in [ecam-simulator](../../crates/simulator/README.md) has the programs, the control, the guard and the link of the power
  board, and an example of a home with tiles. Its speeds and temperatures are those of a model.
- **Time:** the display always has the time of the browser. With 5× and 20× only the machine is faster, but not in the first 3 s after
  a part of a drink has ended, so that its amounts are seen and its keys can be used. While the page is hidden everything
  stands still.
- **Start:** each start and each restart begins with the same machine in standby, in the language of the page. Settings of the machine last as
  long as the page. The browser keeps the language of the page and its sound.
- **Not there:** updates, the temperature of the chip and the time of a picture.

The page needs a browser that allows WebAssembly. In a frame with a policy for its content, `script-src` has to have `'unsafe-inline'` and
`'wasm-unsafe-eval'`.

`cargo browser` builds only the program, and `cargo display-page <display.html> <pictures.update>` puts it into the page with the pictures.
