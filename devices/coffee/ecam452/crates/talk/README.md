# ecam-talk

Messages between the radio module and the firmware of the display board, see [docs/display/module.md](../../docs/display/module.md). It
knows no chip. The component for ESPHome has its own coding of the same messages.

| Module    | Contents                                                              |
| --------- | --------------------------------------------------------------------- |
| `answer`  | Answers, and what the display shows                                   |
| `desk`    | Requests for the sectors of the pictures, and the work that they make |
| `news`    | Versions and updates of boards and pictures                           |
| `request` | Requests                                                              |
| `text`    | Short texts                                                           |
| `tile`    | Tiles with states of Home Assistant                                   |
