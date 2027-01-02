//! Build script for the linker arguments.

use std::{env, io, io::Write as _};

/// Emit the linker arguments for Cargo.
fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "cargo::rerun-if-changed=memory.x")?;
    if env::var_os("CARGO_CFG_TARGET_ARCH").is_some_and(|arch| arch == "arm") {
        let directory = env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?;
        writeln!(out, "cargo::rustc-link-search={directory}")?;
        writeln!(out, "cargo::rustc-link-arg-bins=--nmagic")?;
        // Functions with the same code share it.
        writeln!(out, "cargo::rustc-link-arg-bins=--icf=all")?;
        writeln!(out, "cargo::rustc-link-arg-bins=-Tlink.x")?;
    }
    Ok(())
}
