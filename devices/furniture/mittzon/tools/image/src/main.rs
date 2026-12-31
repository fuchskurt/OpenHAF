//! Makes the content of the flash, and writes it by a probe.

#![forbid(unsafe_code)]

mod firmware;
#[cfg(feature = "probe-rs")] mod flash;
mod programs;
#[cfg(test)] mod tests;
mod update;
mod vectors;

use core::error::Error;
use std::{
    env,
    fs,
    io,
    io::Write as _,
    path::{Path, PathBuf},
    process::ExitCode,
};

/// Usage of the tool.
const USAGE: &str = "image <flash.bin> <firmware.update>";

/// Run the command of the arguments.
fn main() -> ExitCode {
    #[cfg(feature = "probe-rs")]
    if env::args_os().nth(1).is_some_and(|option| option == "--flash") {
        return report(flash::run(env::args_os().skip(2)), 1);
    }
    let mut paths = env::args_os().skip(1).map(PathBuf::from);
    let (result, code) = match (paths.next(), paths.next(), paths.next()) {
        (Some(binary), Some(file), None) => (make(&binary, &file), 1),
        _ => (Err(USAGE.into()), 2),
    };
    report(result, code)
}

/// Print the outcome and return the exit code.
fn report(result: Result<String, Box<dyn Error>>, code: u8) -> ExitCode {
    let (text, exit) = match result {
        Ok(text) => (text, ExitCode::SUCCESS),
        Err(error) => (format!("error: {error}"), ExitCode::from(code)),
    };
    if writeln!(io::stderr().lock(), "{text}").is_err() { ExitCode::FAILURE } else { exit }
}

/// Build the loader and the firmware, and write the content of the flash and
/// the file for the remote control.
fn make(binary: &Path, file: &Path) -> Result<String, Box<dyn Error>> {
    let (boot, update) = programs::build()?;
    let sizes = format!("loader {} bytes, firmware {} bytes", boot.len(), update.len());
    fs::write(binary, update.flash(&boot)?)?;
    fs::write(file, update.file()?)?;
    Ok(format!(
        "{sizes}\n{}: for {:#010X}\n{}: for the remote control",
        binary.display(),
        vectors::FLASH,
        file.display()
    ))
}
