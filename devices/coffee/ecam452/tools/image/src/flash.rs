//! Builds loader and firmware, and writes them by a probe.

mod stm32;

use crate::programs::{self, Loads};
use core::{error::Error, result};
use std::{
    ffi::OsString,
    io::{self, Write as _},
};

/// Supported installation commands.
const HELP: &str = "cargo make flash (heater), flash-mechanics or flash-standby
cargo make check-flash (no probe), flash-status (halt)
Disconnect mains and back up first. Installation erases main flash, sets RDP 1 and protects the loader against a write.";

/// Host tool errors.
type Result<T> = result::Result<T, Box<dyn Error>>;

/// One operation per invocation.
#[derive(PartialEq, Eq, Debug)]
enum Action {
    /// Check the image without a probe.
    Check(Loads),
    /// Install a checked image.
    Install(Loads),
    /// Inspect protection after a power cycle.
    Status,
}

/// Reject unsupported combinations before touching the board.
fn parse(args: impl Iterator<Item = OsString>) -> Result<Action> {
    let mut loads = None;
    let mut check = false;
    let mut status = false;
    for arg in args {
        match arg.to_str() {
            Some("standby") if loads.is_none() => loads = Some(Loads::Off),
            Some("mechanics") if loads.is_none() => loads = Some(Loads::Mechanics),
            Some("--dry-run") if !check => check = true,
            Some("--status") if !status => status = true,
            _ => return Err(HELP.into()),
        }
    }
    match (status, check, loads) {
        (true, false, None) => Ok(Action::Status),
        (true, _, _) => Err(HELP.into()),
        (false, true, selection) => Ok(Action::Check(selection.unwrap_or(Loads::Heater))),
        (false, false, selection) => Ok(Action::Install(selection.unwrap_or(Loads::Heater))),
    }
}

/// Build, install or inspect the firmware.
pub fn run<I>(mut args: I) -> Result<String>
where
    I: Iterator<Item = OsString>,
{
    let first = args.next();
    if first.as_ref().is_some_and(|arg| arg == "--help" || arg == "-h") {
        return Ok(HELP.into());
    }
    let action = parse(first.into_iter().chain(args))?;
    let loads = match action {
        Action::Status => return stm32::status(),
        Action::Check(value) | Action::Install(value) => value,
    };
    writeln!(io::stderr().lock(), "STM32G070CB | loads: {}", loads.name())?;
    let (boot, update) = programs::build(loads)?;
    let image = update.flash(&boot)?;
    if matches!(action, Action::Check(_)) {
        stm32::check(&image)?;
        return Ok(format!("{} bytes (dry run, no probe access)", image.len()));
    }
    writeln!(
        io::stderr().lock(),
        "Erasing main flash, programming {} bytes, verifying, setting RDP 1 and protecting the loader",
        image.len()
    )?;
    stm32::install(&image)?;
    Ok("Verified loader and firmware and programmed RDP 1. Disconnect the probe and fully cycle the isolated board supply.".into())
}

#[cfg(test)]
mod tests {
    use super::{Action, parse};
    use crate::programs::Loads;
    use std::ffi::OsString;

    #[test]
    fn heater_is_the_default_and_cold_modes_are_explicit() {
        for (args, action) in [
            (vec![], Action::Install(Loads::Heater)),
            (vec!["mechanics"], Action::Install(Loads::Mechanics)),
            (vec!["standby"], Action::Install(Loads::Off)),
            (vec!["--dry-run"], Action::Check(Loads::Heater)),
            (vec!["--status"], Action::Status),
        ] {
            assert_eq!(parse(args.into_iter().map(OsString::from)).ok(), Some(action));
        }
        for args in
            [["--status", "standby"], ["--status", "--dry-run"], ["mechanics", "heater"], ["--features", "heater"]]
        {
            assert!(parse(args.into_iter().map(OsString::from)).is_err(), "invalid arguments");
        }
    }
}
