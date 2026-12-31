//! Builds loader and firmware, and writes them or a backup by a probe.

mod stm32;

use crate::programs;
use core::{error::Error, result};
use std::{
    ffi::OsString,
    fs,
    io::{self, Write as _},
    path::PathBuf,
};
use stm32::Job;

/// Usage of the tasks.
const HELP: &str = "cargo make flash (erases the whole flash, protects the loader against a write), flash-keep (keeps the \
                    records, protects the loader), restore <backup.bin> (erases the whole flash, protects no page), \
                    check-flash (no probe) or flash-status (halts the chip)";

/// Word at the start of an empty flash.
const EMPTY: [u8; 4] = [0xFF; 4];

/// Errors of the tool.
type Result<T> = result::Result<T, Box<dyn Error>>;

/// What to do.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Action {
    /// Check the image without a probe.
    Check,
    /// Erase the flash and write the image.
    Install,
    /// Erase and write the firmware, and the loader if it is another one, and
    /// keep the records.
    Keep,
    /// Erase the flash and write this backup of it.
    Restore(PathBuf),
    /// Tell what is on the chip.
    Status,
}

/// Get the backup in a file, an error if it is not a whole flash with a
/// program.
fn backup(content: Vec<u8>) -> Result<Vec<u8>> {
    if content.len() != stm32::SIZE {
        return Err(format!("the backup has {} bytes instead of {}", content.len(), stm32::SIZE).into());
    }
    if content.starts_with(&EMPTY) {
        return Err("the backup starts like an empty flash, which starts the bootloader in the ROM".into());
    }
    Ok(content)
}

/// Build loader and firmware, and get the content of the flash.
fn build() -> Result<Vec<u8>> {
    let (boot, update) = programs::build()?;
    update.flash(&boot)
}

/// Get the action of the arguments.
fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Action> {
    let first = args.next();
    let action = match first.as_ref().map(|arg| arg.to_str()) {
        None => Action::Install,
        Some(Some("--dry-run")) => Action::Check,
        Some(Some("--keep")) => Action::Keep,
        Some(Some("--restore")) => Action::Restore(args.next().ok_or(HELP)?.into()),
        Some(Some("--status")) => Action::Status,
        Some(_) => return Err(HELP.into()),
    };
    if args.next().is_some() { Err(HELP.into()) } else { Ok(action) }
}

/// Run the command of the arguments.
pub fn run<I>(args: I) -> Result<String>
where
    I: Iterator<Item = OsString>,
{
    let (image, job, summary) = match parse(args)? {
        Action::Status => return stm32::status(),
        Action::Restore(path) => {
            let content = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
            (backup(content)?, Job::Restore, "Backup".to_owned())
        },
        action @ (Action::Check | Action::Install | Action::Keep) => {
            let image = build()?;
            stm32::check(&image)?;
            let summary = format!("Loader and firmware: {} bytes", image.len());
            match action {
                Action::Keep => (image, Job::Keep, summary),
                Action::Install => (image, Job::Install, summary),
                Action::Check | Action::Restore(_) | Action::Status => {
                    return Ok(format!("{summary}\nIt fits. No probe was used."));
                },
            }
        },
    };
    let (erased, done) = texts(job);
    writeln!(io::stderr().lock(), "{summary}\nErasing {erased}, writing and verifying")?;
    stm32::install(&image, job)?;
    Ok(format!("Written, verified and started. {done}"))
}

/// Tell what a `job` erases and what it leaves.
const fn texts(job: Job) -> (&'static str, &'static str) {
    match job {
        Job::Install => (
            "the whole flash",
            "The pages of the loader are protected against a write. The desk needs its reference and new presets.",
        ),
        Job::Keep => (
            "the pages of the firmware, and those of the loader if it is another one",
            "The pages of the loader are protected against a write. The desk keeps its records.",
        ),
        Job::Restore => {
            ("the whole flash", "No page is protected against a write. The desk has its original firmware.")
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Job, backup, parse, texts};
    use crate::programs::root;
    use std::ffi::OsString;

    #[test]
    fn each_task_has_its_argument() {
        for (args, action) in [
            (vec![], Some(Action::Install)),
            (vec!["--dry-run"], Some(Action::Check)),
            (vec!["--status"], Some(Action::Status)),
            (vec!["--keep"], Some(Action::Keep)),
            (vec!["--restore", "original-flash.bin"], Some(Action::Restore("original-flash.bin".into()))),
            (vec!["--restore"], None),
            (vec!["--restore", "one.bin", "two.bin"], None),
            (vec!["--keep", "--dry-run"], None),
            (vec!["--dryrun"], None),
            (vec!["--dry-run", "--status"], None),
            (vec!["--dry-run", "--dry-run"], None),
        ] {
            assert_eq!(parse(args.iter().map(OsString::from)).ok(), action, "{args:?}");
        }
    }

    #[test]
    fn a_backup_is_a_whole_flash_with_a_program() {
        let mut content = vec![0xFF; 0x2_0000];
        assert!(backup(content.clone()).is_err(), "an empty flash");
        content.fill(0);
        assert_eq!(backup(content.clone()).ok(), Some(content.clone()), "a whole flash");
        content.pop();
        assert!(backup(content).is_err(), "too short");
    }

    #[test]
    fn each_job_tells_what_it_erases_and_protects() {
        for (job, erased, protected) in [
            (Job::Install, "the whole flash", "The pages of the loader are protected"),
            (Job::Keep, "the pages of the firmware", "The pages of the loader are protected"),
            (Job::Restore, "the whole flash", "No page is protected"),
        ] {
            let (first, second) = texts(job);
            assert!(first.starts_with(erased), "{job:?} erases");
            assert!(second.starts_with(protected), "{job:?} protects");
        }
    }

    #[test]
    fn the_repository_is_found() {
        assert!(root().is_ok_and(|path| path.join("Makefile.toml").is_file()), "from any folder");
    }
}
