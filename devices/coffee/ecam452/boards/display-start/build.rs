//! Build script for the linker arguments and the packed firmware.

use std::{env, fs, io, io::Write as _, path::Path};

/// Variable with the path of the packed firmware, without which the starter has
/// none.
const FIRMWARE: &str = "ECAM_DISPLAY_FIRMWARE";

/// Emit the linker arguments for Cargo, and copy the firmware.
fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "cargo::rerun-if-changed=memory.x")?;
    writeln!(out, "cargo::rerun-if-env-changed={FIRMWARE}")?;
    let directory = env::var("OUT_DIR").map_err(io::Error::other)?;
    let firmware = match env::var(FIRMWARE) {
        Ok(path) => {
            writeln!(out, "cargo::rerun-if-changed={path}")?;
            fs::read(path)?
        },
        Err(_) => Vec::new(),
    };
    fs::write(Path::new(&directory).join("firmware.packed"), firmware)?;
    if env::var_os("CARGO_CFG_TARGET_ARCH").is_some_and(|arch| arch == "arm") {
        let own = env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?;
        writeln!(out, "cargo::rustc-link-search={own}")?;
        writeln!(out, "cargo::rustc-link-arg-bins=--nmagic")?;
        // Functions with the same code share it.
        writeln!(out, "cargo::rustc-link-arg-bins=--icf=all")?;
        writeln!(out, "cargo::rustc-link-arg-bins=-Tlink.x")?;
    }
    Ok(())
}
