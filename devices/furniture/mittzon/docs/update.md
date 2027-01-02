# Firmware updates

The remote control installs a new firmware over the same serial port. A loader in the first two pages of the flash writes it. The loader
itself comes by a [probe](flashing.md), and an update never touches it.

> **Danger**
> The loader never starts the bootloader in the ROM of the chip. That one raises PB14, the enable line up, also if the pins were locked
> before by `GPIOB_LCKR`.

## Flash

| Address                  | Contents                                                                     |
| ------------------------ | ---------------------------------------------------------------------------- |
| 0x08000000 to 0x08000FFF | Loader                                                                       |
| 0x08001000 to 0x0801E7F7 | Firmware, at most 120824 bytes                                               |
| 0x0801E7F8 to 0x0801E7FF | Seal: length and CRC-32 of the firmware, 4 bytes each                        |
| 0x0801E800 to 0x0801FFFF | [Records](storage.md): position, presets and settings, which an update keeps |

The seal is erased before the first page changes and written after the last one, so a firmware that is not whole has none.

The chip protects the pages of the loader against an erase and a write, by its option bytes, which the [installation](flashing.md) sets. An
update needs no change of them. The bounds of the loader and of the firmware's records keep a write away from these pages, too. The loader
unlocks the control of the flash only for one erase or one double word, and locks it again before it goes on.

## Start

1. The loader sets PB14 and PB15 to low outputs and starts the watchdog with 2 s.
2. It checks the length and the CRC-32 of the seal, and the first two words of the firmware: a stack pointer from 0x20000008 to 0x20009000
   that is a multiple of 8, and an odd reset vector from 0x08001008 on, in the bytes that the seal counts. A firmware without them is not
   whole and never starts.
3. It listens for 500 ms. Without a request it starts the firmware, with PB14 and PB15 still low and the watchdog running.

Without a whole firmware it waits for one. After a `Page` or a `Seal` it waits 5 s for the next request before it starts a whole firmware.
Of several `Hold` in a row only the first one begins these 5 s, so `Hold` alone, at any interval, delays a whole firmware by 5 s at most. A
remote control that looks for a loader with a single `Hold` causes this delay when it meets the 500 ms. A loader without this rule begins
the 5 s with each `Hold`: a remote control that looks for a loader keeps an interval of more than 5 s, or a whole firmware never starts.

The loader drives no other pin of the power stage. The four lines of the PWM, PA2 and PC13 stay released as during a reset for as long as it
runs, which has no limit without a whole firmware. Only the enable lines keep the motors off then.

## Messages

The pins and the format of a byte are those of the [protocol](protocol.md), the baud rate is 500000, and the frames are others. Numbers are
little endian, and the CRC-32 covers all bytes before it.

```
Request: <kind> <number> 5A A5 <content> <CRC-32>
Answer:  <kind + 80> <number> <state> 01 <CRC-32>
```

| Kind | Request | Number        | Content                           | Bit 0 of the state                                       |
| ---- | ------- | ------------- | --------------------------------- | -------------------------------------------------------- |
| 48   | Hold    | 0             |                                   | Always 1                                                 |
| 50   | Page    | Page, 0 to 58 | 2048 bytes, filled up with FF     | The flash has this content, and the seal is erased       |
| 53   | Seal    | 0             | Length and CRC-32 of the firmware | The seal is stored, the firmware is whole and starts now |

Bit 1 of the state tells whether there is a whole firmware after the request. The last byte is the version of these messages, 1.

- **Page:** each one erases the seal first, also a page that has its content already, so the firmware is not whole until the next `Seal`. A
  page with its content is not erased or written again. If the place of the seal is not erased afterwards, the page is refused and not
  written. The last 8 bytes of page 58 are the place of the seal and are not written.
- **Seal:** the length is 64 to 120824 and a multiple of 4, the flash has this CRC-32, and its first two words are a stack pointer and a
  reset vector as above, or it is refused. The loader trusts the length: bytes behind it have no checksum, and the remote control seals all
  bytes that it has sent. It is written only into an erased place. With the same seal stored it counts as written, and with another one it
  is refused and nothing changes: a `Page` comes before another `Seal`. If the flash does not take the seal, the loader erases page 58,
  which has to be sent again.
- **Repeats:** each request can be repeated.
- **Damage:** a request with a wrong CRC-32 has no answer, and the next one can follow at once. After four bytes that are not the head of a
  request, the loader takes the next one only after a pause of more than 30 ms. A request whose bytes pause for more than 30 ms is broken
  off.

The remote control asks the resting desk for `Restart` and then sends `Hold` until the loader answers, the pages that the firmware fills in
any order, and `Seal`. A `Hold` has to arrive in the 500 ms after the reset. If the desk does not answer `Restart`, the remote control sends
`Hold` for 30 s, which meets the next reset. A `Seal` without an answer is no success: the remote control sends `Hold` for 1 s and reads bit
1, sends the `Seal` once more if the firmware is not whole, and without any answer asks the firmware for its `Identity` for 3 s. An answer
with another version of the messages ends the installation.

## What a loader in a desk fixes

An update never replaces the loader, and its answers do not tell its build. Only a probe changes what it has:

| Fixed                 | Value                                                                                  |
| --------------------- | -------------------------------------------------------------------------------------- |
| Serial port           | PB6 and PB7, 500000 baud. A remote control with another rate does not reach the loader |
| Start of the firmware | 0x08001000, where its vector table is                                                  |
| Room of the firmware  | 120824 bytes                                                                           |
| Seal                  | 0x0801E7F8                                                                             |
| Records               | From 0x0801E800 on, which the loader never writes                                      |
| Messages              | The frames above, version 1                                                            |
| Start                 | PB14 and PB15 are low outputs, and the firmware has to feed the watchdog within 2 s    |

Each later firmware and remote control keeps them. `crates/loader/src/lib.rs` has them as constants.

## File

One task makes a release:

```sh
cargo make ota 1.0.1
```

It sets the version, brings both lock files up to date, builds in the release profile and writes `firmware.update` into the component for
ESPHome, if its repository is beside this one as `standing-desk-esphome` or `deskshift-esphome`, and otherwise into this folder. Without a
version it keeps the present one. A folder or a file as the last argument is another place for it. The file has `DSKU`, the version of the
workspace (3 bytes), a zero, the seal and the firmware, whose length is a multiple of 8. The component for ESPHome has it as
`components/standing_desk/firmware.update`. Raise the version for each release: Home Assistant offers only a newer one.

## What can go wrong

| Event                                      | Effect                                                                                                                                                                                                                                                                                                       |
| ------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Supply of the desk is lost                 | After the first `Page` the seal is erased, so the loader waits for a firmware when the supply is back. The component for ESPHome begins again, three times at most by itself and then by **Install**                                                                                                         |
| Remote control or cable is lost            | The loader waits, with the motors off                                                                                                                                                                                                                                                                        |
| Firmware resets in its start               | Each reset opens the window of 500 ms, in which another firmware can be sent. Start the installation: the remote control sends `Hold` for 30 s, unless the firmware answers `Restart` with `Invalid`, which ends the installation                                                                            |
| Firmware runs without an answer            | It takes no `Restart`, so only a loss of the supply resets it. Start the installation, and switch the supply off and on while the remote control sends `Hold`. The remote control needs a supply of its own for that, for example USB. The README of the component for ESPHome has the steps and their times |
| Firmware of another desk or board          | The loader checks only length, CRC-32, stack pointer and reset vector. It installs and starts it                                                                                                                                                                                                             |
| Supply is lost during an update by a probe | Do not connect the motors: the flash can be empty. Repeat the [installation](flashing.md)                                                                                                                                                                                                                    |
