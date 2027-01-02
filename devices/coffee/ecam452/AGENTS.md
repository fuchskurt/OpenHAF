# ECAM452

The rules of the [repository](../../../AGENTS.md) hold here, too. See [docs](docs/README.md) for the architecture, the hardware and the
protections.

## Rules

- **Loads:** only `boards/power/firmware/src/board/loads.rs` writes the pins of the loads. The loader only holds them low. A load is on only
  while the program demands it, the guard permits it and the build has its feature.
- **Guard:** `crates/control/src/guard.rs` takes its own measurements and only withdraws permission. It uses no code of the controllers.
- **EEPROM:** only `boards/power/firmware/src/tasks/storage.rs` uses it, with the steps of `ecam_settings::writer`. The format is in
  [crates/settings](crates/settings/README.md). A write never touches the newest values of a group before new ones were read back. Without
  all groups nothing is written. Keep a dump before the first start. Nothing reads the format of the original.
- **Original firmware:** it is a source of facts, not of code. [docs/safety.md](docs/safety.md) has the rules that this firmware must keep,
  and [docs/differences.md](docs/differences.md) what a user notices. Add each new difference there.
- **Interrupts:** the high executor has half waves and guard, the thread executor everything else. A critical section is a few
  instructions long.
- **Loader:** a loader in a machine cannot be updated. Never change its port, layout or messages, see [docs/update.md](docs/update.md) and
  [docs/display/update.md](docs/display/update.md).
- **Loader of the display board:** it must start and take an update after any loss of the supply and after any firmware. Each change needs a
  test in `crates/display` that cuts the supply at every change of the flash.
- **Quantities:** they are in `crates/model/src/units.rs`.

## Checks

In this folder:

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets
cargo clippy --locked -p ecam-screen --features surface --all-targets
for features in "" mechanics heater; do
    cargo clippy --locked -p ecam452-power --target thumbv6m-none-eabi --no-default-features --features "$features"
done
cargo clippy --locked -p ecam452-loader --target thumbv6m-none-eabi
cargo clippy --locked -p ecam452-display -p ecam452-display-chip -p ecam452-display-install -p ecam452-display-loader -p ecam452-display-start --target thumbv7em-none-eabi
cargo clippy --locked -p ecam452-display --features surface --target thumbv7em-none-eabi
cargo clippy --locked -p ecam452-browser --target wasm32-unknown-unknown
export RUSTDOCFLAGS="-D warnings"
cargo doc --locked --workspace --no-deps
cargo doc --locked --no-deps -p ecam452-power -p ecam452-loader --target thumbv6m-none-eabi
cargo doc --locked --no-deps -p ecam452-display -p ecam452-display-chip -p ecam452-display-install -p ecam452-display-loader -p ecam452-display-start --target thumbv7em-none-eabi
cargo doc --locked --no-deps -p ecam452-browser --target wasm32-unknown-unknown
cargo test --locked --workspace
cargo test --locked -p ecam-screen --features surface
cargo run --locked --release --manifest-path ../../../tools/arith-check/Cargo.toml -- boards crates simulation tools
cargo loader --locked
cargo image --locked
cargo image --locked --no-default-features
cargo display-loader --locked
cargo display-binary target/display.update
cargo display-surface --locked
cargo display-install --locked
cargo browser --locked
```

For a change in `tools`, also run `cargo fmt`, `cargo clippy` and `cargo test` with the manifest of the tool.
