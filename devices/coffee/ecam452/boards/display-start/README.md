# ecam452-display-start

Starter in the flash of the display board. The [loader](../display-loader/README.md) starts it, and it starts one of the
[programs](../display/README.md) in the RAM: the surface from the external flash, or else the firmware, which it has packed in itself.
[docs/display-firmware.md](../../docs/display-firmware.md#start) has its steps.

- It writes nothing to any flash and leaves the option bytes alone.
- Each fault resets the chip, and the loader runs again.
- `cargo display-binary <display.update>` packs the firmware and builds the starter with it. `cargo display-image` alone builds one without a
  firmware.

Starter and packed firmware have room for 98288 bytes together.
