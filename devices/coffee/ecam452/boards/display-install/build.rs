//! Build script for the linker arguments and the image of the loader.

use std::{env, fs, io, io::Write as _, path::Path};

/// Variable with the path of the image, without which the program has none.
const IMAGE: &str = "ECAM_DISPLAY_LOADER";

/// Emit the linker arguments for Cargo, and copy the image.
fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "cargo::rerun-if-changed=memory.x")?;
    writeln!(out, "cargo::rerun-if-env-changed={IMAGE}")?;
    let directory = env::var("OUT_DIR").map_err(io::Error::other)?;
    let image = match env::var(IMAGE) {
        Ok(path) => {
            writeln!(out, "cargo::rerun-if-changed={path}")?;
            fs::read(path)?
        },
        Err(_) => Vec::new(),
    };
    fs::write(Path::new(&directory).join("loader.bin"), image)?;
    if env::var_os("CARGO_CFG_TARGET_ARCH").is_some_and(|arch| arch == "arm") {
        let own = env::var("CARGO_MANIFEST_DIR").map_err(io::Error::other)?;
        writeln!(out, "cargo::rustc-link-search={own}")?;
        writeln!(out, "cargo::rustc-link-arg-bins=--nmagic")?;
        writeln!(out, "cargo::rustc-link-arg-bins=-Tlink.x")?;
    }
    Ok(())
}
