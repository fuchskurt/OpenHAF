# Updates

The radio module installs a new firmware over its serial port. A loader in the first two pages of the flash writes it. The loader itself
comes by a [probe](flashing.md), and an update never touches it.

## Flash

| Address                  | Contents                                              |
| ------------------------ | ----------------------------------------------------- |
| 0x08000000 to 0x08000FFF | Loader                                                |
| 0x08001000 to 0x0801FFF7 | Firmware, at most 126968 bytes                        |
| 0x0801FFF8 to 0x0801FFFF | Seal: length and CRC-32 of the firmware, 4 bytes each |

The seal is erased before the first page changes and written after the last one, so a firmware that is not whole has none. Settings,
counters and learned values are in the EEPROM, which an update leaves alone.

The option bytes protect the pages of the loader against an erase and a write. The [installation](flashing.md) sets them.

## Start

1. The loader sets all loads, the auxiliary supply and PC13 to low outputs and starts the watchdog with 2 s. The radio module is on.
2. It checks the length and the CRC-32 of the seal, and the first two words of the firmware: a stack pointer from 0x20000008 to 0x20009000
   that is a multiple of 8, and an odd reset vector from 0x08001008 on, in the bytes that the seal counts.
3. It listens for 500 ms, and for 4 s after the supply came on, because the module starts with it. Without a request it starts the firmware,
   with the loads still off and the watchdog running.

Without a whole firmware it waits for one, with all loads off. After a `Page` or a `Seal` it waits 5 s for the next request before it
starts a whole firmware. Of several `Hold` in a row only the first one begins these 5 s.

## Messages

The port of the loader has 500000 baud, 8 data bits, no parity and one stop bit. The firmware has [2000000 baud](protocol.md#radio-module).
Numbers are little endian, and the CRC-32 (IEEE 802.3) covers all bytes before it.

```
Request: <kind> <number> 5A A5 <content> <CRC-32>
Answer:  <kind + 80> <number> <state> 01 <CRC-32>
```

| Kind | Request | Number        | Content                           | Bit 0 of the state                                       |
| ---- | ------- | ------------- | --------------------------------- | -------------------------------------------------------- |
| 48   | Hold    | 0             |                                   | Always 1                                                 |
| 50   | Page    | Page, 0 to 61 | 2048 bytes, filled up with FF     | The flash has this content, and the seal is erased       |
| 53   | Seal    | 0             | Length and CRC-32 of the firmware | The seal is stored, the firmware is whole and starts now |

Bit 1 of the state tells whether there is a whole firmware after the request. The last byte is the version of these messages, 1.

- **Page:** each one erases the seal first. A page with its content is not erased or written again. The last 8 bytes of page 61 are the
  place of the seal and are not written.
- **Seal:** the length is 64 to 126968 and a multiple of 4, and the flash has this CRC-32, or it is refused.
- **Repeats:** each request can be repeated.
- **Damage:** a request with a wrong CRC-32 has no answer. A request whose bytes pause for more than 30 ms is broken off.

The module asks the machine in standby for a [restart](protocol.md#radio-module), sends `Hold` until the loader answers, then
the pages, and `Seal`. If the firmware does not answer, a `Hold` meets the 4 s after the plug was pulled and put in again. The module
remembers the installation meanwhile.

## What a loader in a machine fixes

Only a probe changes it. Each later module has to keep the 500000 baud of the loader, and each later firmware and module the start of the
firmware at 0x08001000, its room, the place of the seal and version 1 of the messages. `crates/loader/src/lib.rs` has them as constants.

Each later firmware has to send its first block to the display board within 15 s after the supply came on, the 4 s of the loader included,
as the [loader of the display board](display/update.md#start) waits no longer.

## File

```sh
cargo make ota 1.0.1
```

This sets the version, builds loader and firmware and writes `firmware.update` into the component for ESPHome, if its repository is beside
this one as `ecam452-esphome`, and otherwise into this folder. Without a version it keeps the present one. The file has `ECMU`, the version
(3 bytes), a zero, the seal and the firmware.

## What can go wrong

| Event                           | Effect                                                                               |
| ------------------------------- | ------------------------------------------------------------------------------------ |
| Plug is pulled during an update | The loader waits for a firmware, with all loads off. Install it again                |
| Module or cable is lost         | The same                                                                             |
| Firmware does not answer        | Start the installation, then pull the plug and put it in again                       |
| Firmware of another board       | The loader only checks length, CRC-32, stack pointer and reset vector, and starts it |
