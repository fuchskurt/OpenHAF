# ecam-pictures

Pictures, fonts and the program of the surface in the external flash of the display board, see
[docs/display/pictures.md](../../docs/display/pictures.md). It knows no chip. The firmware and `tools/pictures` use it.

| Module   | Contents                                                                       |
| -------- | ------------------------------------------------------------------------------ |
| `inbox`  | Packed sector that arrives in parts                                            |
| `index`  | Entries of the parts with their formats, and how the index is read and written |
| `layer`  | What a page is made of: glow, pictures and surfaces of a liquid                |
| `lz4`    | Unpacking of a block                                                           |
| `names`  | Names of all parts, whose order gives their numbers                            |
| `part`   | Numbers of the parts                                                           |
| `sector` | Sectors of the flash                                                           |
