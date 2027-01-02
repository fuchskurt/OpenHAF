# MITTZON

The rules of the [repository](../../../AGENTS.md) hold here, too. See [docs](docs/README.md) for the architecture, the hardware and the
protections.

## Rules

- **Motors:** only `boards/controller/firmware/src/board/motors.rs` writes the pins of the power stage, besides the loader, which holds the
  enable lines low, and only the task `lift` calls it. The enable lines come from a timer that drops them without the firmware. An input
  line is low before its enable line rises, and both enable lines are never high.
- **Guard:** `crates/control/src/guard.rs` judges the measurements itself and only withdraws permission. It uses no code of the
  movements.
- **Movements:** each needs a ticket and renewals. No command, no timeout and no reset starts one by itself, but the retreat from an
  obstacle.
- **Flash:** the motors start only after `keeper` has stored the note with the right number. An erase follows only a note of a resting desk.
- **Loader:** it drives both enable lines low before anything else, never starts the bootloader in the ROM of the chip, never writes its own
  pages, and starts a firmware only with a right checksum. It stays below 4 KiB, without interrupts, and waits for one byte after the other.
  `docs/update.md` has its messages.
- **Values:** pins, limits and values of the desk come from its original controller, its type label, its datasheets or a measurement, never
  from estimates. They are in `boards/controller/firmware/src/profile.rs`, in physical units: mA, mV, µm, percent and °C. A test compares
  them with the readings of the converter. The shared crates have none of their own.
- **Original firmware:** it is a source of facts, not of code. [docs/safety.md](docs/safety.md) has the protections that this firmware must
  keep, and [docs/differences.md](docs/differences.md) what a user notices. Add each new difference there.
- **Protocol:** a change of a message changes `docs/protocol.md`, the component for ESPHome, which is not in this repository, and, unless
  old remote controls still work, `VERSION`.
- **Interrupts:** the high executor has lift, guard and the watch over the currents, the thread executor everything else. A critical section
  is a few instructions long.
- **Quantities:** they are in `crates/model/src/units.rs`.

## Checks

In this folder:

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets
cargo clippy --locked -p mittzon-controller --target thumbv6m-none-eabi
export RUSTDOCFLAGS="-D warnings"
cargo doc --locked --workspace --no-deps
cargo doc --locked --no-deps -p mittzon-controller --target thumbv6m-none-eabi
cargo doc --locked --no-deps -p mittzon-controller-loader --target thumbv6m-none-eabi
cargo test --locked --workspace
cargo run --locked --release --manifest-path ../../../tools/arith-check/Cargo.toml -- boards crates tools
cargo clippy --locked -p mittzon-controller-loader --target thumbv6m-none-eabi
cargo loader --locked
cargo image --locked
cargo binary mittzon.bin firmware.update
```

For a change in `tools`, also run `cargo fmt`, `cargo clippy` and `cargo test` with the manifest of the tool, for `tools/image` with
`--all-features`, and `cargo make check-flash`.

- `mittzon-simulator` runs desk and guard with simulated motors, obstacles and defects. A change of a movement or a protection needs a test
  there.
- `cargo image`, `cargo loader` and `cargo binary` need `flip-link`: `cargo install --locked flip-link`.
- `cargo binary` builds loader and firmware itself. It rejects a program that is not in its part of the flash, whose segments overlap, or
  whose stack pointer or vectors are wrong.
- A test of `tools/image` compares both `memory.x` with the constants of `mittzon-loader`, and runs the content of the flash through the
  loader.
- `arith-check` exits with 1 for findings and with 2 for errors, such as a file it cannot parse.
