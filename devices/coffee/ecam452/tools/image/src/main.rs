//! Makes the content of the flash and the files for updates, and checks a
//! dump of the original.

#![forbid(unsafe_code)]

mod browser;
mod display;
mod dump;
mod firmware;
#[cfg(feature = "probe-rs")] mod flash;
mod programs;
#[cfg(test)] mod tests;
mod update;
mod vectors;

use core::error::Error;
use programs::Loads;
use std::{env, fs, io, io::Write as _, path::Path, process::ExitCode};

/// Usage of the tool.
const USAGE: &str = "image <flash.bin> <firmware.update> | image --original <original-flash.bin>
image --display <display.update> | image --display-install <loader.bin> <installer.elf>
image --browser <display.html> <pictures.update>";

/// Check the dump of the original firmware at `path`.
fn check(path: &Path) -> Result<String, Box<dyn Error>> {
    let sum = dump::check(&fs::read(path)?)?;
    Ok(format!("{}: complete, checksum {sum:#010X}", path.display()))
}

/// Run the command of the arguments.
fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    #[cfg(feature = "probe-rs")]
    if env::args_os().nth(1).is_some_and(|arg| arg == "--flash") {
        return report(flash::run(arguments.skip(1)), 1);
    }
    if env::args_os().nth(1).is_some_and(|arg| arg == "--display-install") {
        return match (arguments.nth(1), arguments.next(), arguments.next()) {
            (Some(loader), Some(program), None) => report(display::install(Path::new(&loader), Path::new(&program)), 1),
            _ => report(Err(USAGE.into()), 2),
        };
    }
    if env::args_os().nth(1).is_some_and(|arg| arg == "--browser") {
        return match (arguments.nth(1), arguments.next(), arguments.next()) {
            (Some(page), Some(pictures), None) => report(browser::write(Path::new(&page), Path::new(&pictures)), 1),
            _ => report(Err(USAGE.into()), 2),
        };
    }
    let (result, code) = match (arguments.next(), arguments.next(), arguments.next()) {
        (Some(option), Some(path), None) if option == "--original" => (check(Path::new(&path)), 1),
        (Some(option), Some(path), None) if option == "--display" => (display::update(Path::new(&path)), 1),
        (Some(binary), Some(file), None) => (make(Path::new(&binary), Path::new(&file)), 1),
        _ => (Err(USAGE.into()), 2),
    };
    report(result, code)
}

/// Get the text of `error` with its causes.
fn chain(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(inner) = cause {
        text.push_str(": ");
        text.push_str(&inner.to_string());
        cause = inner.source();
    }
    text
}

/// Print the outcome and return the exit code.
fn report(result: Result<String, Box<dyn Error>>, code: u8) -> ExitCode {
    let (text, exit) = match result {
        Ok(text) => (text, ExitCode::SUCCESS),
        Err(error) => (format!("error: {}", chain(&*error)), ExitCode::from(code)),
    };
    if writeln!(io::stderr().lock(), "{text}").is_err() { ExitCode::FAILURE } else { exit }
}

/// Build the loader and the firmware, and write the content of the flash and
/// the file for the radio module.
fn make(binary: &Path, file: &Path) -> Result<String, Box<dyn Error>> {
    let (boot, update) = programs::build(Loads::Heater)?;
    let sizes = format!("loader {} bytes, firmware {} bytes", boot.len(), update.len());
    fs::write(binary, update.flash(&boot)?)?;
    fs::write(file, update.file()?)?;
    Ok(format!("{sizes}\n{}: for {:#010X}\n{}: for the radio module", binary.display(), vectors::FLASH, file.display()))
}
