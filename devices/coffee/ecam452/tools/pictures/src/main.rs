//! Makes the file with the pictures of the display from their parts, see
//! `docs/display-pictures.md`.

#![forbid(unsafe_code)]

extern crate alloc;

mod file;
mod flash;
mod part;
mod surface;
#[cfg(test)] mod tests;

use core::error::Error;
use file::File;
use flash::Flash;
use std::{env, ffi::OsString, fs, io, io::Write as _, path::Path, process::ExitCode};

/// Usage of the tool.
const USAGE: &str =
    "pictures <pictures.update> <version> [--surface <surface.elf>] [--last <last.update>] [--flash <flash.bin>]";

/// What the arguments say.
#[derive(Debug, Default)]
struct Order {
    /// File to write.
    file:    OsString,
    /// Content of the flash to write.
    flash:   Option<OsString>,
    /// Last file, whose parts keep their places.
    last:    Option<OsString>,
    /// Program of the surface.
    surface: Option<OsString>,
    /// Version of the pictures.
    version: [u8; 3],
}

impl Order {
    /// Read the arguments, `None` if they are wrong.
    fn new(mut arguments: impl Iterator<Item = OsString>) -> Option<Self> {
        let (file, text) = (arguments.next()?, arguments.next()?.into_string().ok()?);
        let numbers = text.split('.').map(|number| number.parse().ok()).collect::<Option<Vec<u8>>>()?;
        let mut own = Self { file, version: numbers.try_into().ok()?, ..Self::default() };
        while let Some(option) = arguments.next() {
            let place = match option.to_str()? {
                "--flash" => &mut own.flash,
                "--last" => &mut own.last,
                "--surface" => &mut own.surface,
                _ => return None,
            };
            *place = Some(arguments.next()?);
        }
        Some(own)
    }
}

/// Run the command of the arguments.
fn main() -> ExitCode {
    let (text, code) = match Order::new(env::args_os().skip(1)).map(|order| make(&order)) {
        None => (format!("error: {USAGE}"), ExitCode::from(2)),
        Some(Err(error)) => (format!("error: {error}"), ExitCode::FAILURE),
        Some(Ok(text)) => (text, ExitCode::SUCCESS),
    };
    if writeln!(io::stderr().lock(), "{text}").is_err() { ExitCode::FAILURE } else { code }
}

/// Make the file, and get what it has.
fn make(order: &Order) -> Result<String, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).ok_or("the tool is not in its device")?;
    let (mut parts, missing) = part::all(&folder.join("pictures/parts"))?;
    if let Some(path) = order.surface.as_ref() {
        parts.push(surface::read(&fs::read(path)?)?);
    }
    let last = order.last.as_ref().map(|path| File::read(&fs::read(path)?)).transpose()?;
    // Without room between the kept parts all get new places.
    let flash = Flash::new(parts.clone(), order.version, last.as_ref().map(File::flash))
        .or_else(|_full| Flash::new(parts, order.version, None))?;
    let file = File::new(&flash)?;
    let bytes = file.to_bytes(order.version)?;
    if File::read(&bytes)?.flash() != flash.bytes() {
        return Err("the file does not give the same flash".into());
    }
    fs::write(&order.file, &bytes)?;
    if let Some(path) = order.flash.as_ref() {
        fs::write(path, flash.bytes())?;
    }
    let changed = file.changes(last.as_ref());
    let mut text = format!(
        "{} parts in {} sectors, {} bytes in the file, {changed} sectors differ from the last one",
        flash.count(),
        file.sectors(),
        bytes.len()
    );
    if !missing.is_empty() {
        text.push_str("\nmissing: ");
        text.push_str(&missing.join(", "));
    }
    Ok(text)
}
