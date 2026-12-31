//! STM32G070CB installation over SWD, RM0454 sections 3.4 and 3.5.

use super::Result;
use crate::vectors::{FLASH, FLASH_SIZE, LOADER};
use core::{result, time::Duration};
use ecam_loader::PAGE_U32;
use probe_rs::{
    Core,
    MemoryInterface as _,
    Permissions,
    Session,
    config::Registry,
    flashing::{DownloadOptions, FlashProgress, erase_all},
    probe::{DebugProbeInfo, WireProtocol, list::Lister},
};
use std::{thread, time::Instant};

/// Probe-rs target with a single 128 KiB flash bank.
const CHIP: &str = "STM32G070CBTx";

/// FLASH status register.
const SR: u64 = 0x4002_2010;
/// FLASH control register.
const CR: u64 = 0x4002_2014;
/// Loaded option register.
const OPTR: u64 = 0x4002_2020;
/// First range of pages that are protected against a write.
const WRP1AR: u64 = 0x4002_202C;
/// Second range of these pages.
const WRP1BR: u64 = 0x4002_2030;
/// First range without pages: it starts behind its end.
const FREE: u32 = 0x3F;
/// First range with the pages of the loader.
const GUARDED: u32 = LOADER.end.strict_sub(LOADER.start).strict_div(PAGE_U32).strict_sub(1).strict_shl(16);
/// First and last page of a range.
const FIELDS: u32 = 0x003F_003F;
/// First word of an empty flash, with which the chip starts the bootloader in
/// its ROM.
const BLANK: u32 = 0xFFFF_FFFF;
/// Options that have to be set, with their names. Without them the last 4 KiB
/// of the RAM are missing, or a pin or an option starts the bootloader in the
/// ROM.
const START_UP: [(u32, &str); 3] =
    [(0x0040_0000, "RAM_PARITY_CHECK"), (0x0100_0000, "nBOOT_SEL"), (0x0400_0000, "nBOOT0")];
/// Clock register of the debug unit, and its bit.
const APBENR1: (u64, u32) = (0x4002_103C, 0x0800_0000);
/// Register that stops the watchdog with the core, and its bit.
const APB_FZ1: (u64, u32) = (0x4001_5808, 0x0000_1000);
/// Attempts to stop the core between two resets by its watchdog.
const ATTEMPTS: u8 = 5;
/// Attempts to connect after the chip has restarted.
const CONNECTS: u8 = 10;
/// Time for the mass erase and the restart before each of these attempts.
const RESTART: Duration = Duration::from_millis(500);
/// Timeout for a single controller operation.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The only two RDP bytes the installer can program.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Level {
    /// Regression erases the main flash.
    Open,
    /// Reversible protection.
    Protected,
}

/// Pages that are protected against a write.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shield {
    /// None.
    Absent,
    /// Those of the loader.
    Loader,
}

impl Shield {
    /// Get the first range.
    const fn range(self) -> u32 {
        match self {
            Self::Absent => FREE,
            Self::Loader => GUARDED,
        }
    }
}

/// Check the image against the built-in target definition without a probe.
pub(super) fn check(image: &[u8]) -> Result<()> {
    let target = Registry::from_builtin_families().get_target_by_name(CHIP)?;
    target.flash_loader().add_data(FLASH.into(), image)?;
    Ok(())
}

/// Check the family, flash density and loaded options before any erase.
const fn identify(id: u32, size: u32, options: u32) -> result::Result<Level, &'static str> {
    if id & 0xFFF != 0x460 || size & 0xFFFF != 128 {
        return Err("expected STM32G07/G08 with 128 KiB flash");
    }
    match options & 0xFF {
        0xAA => Ok(Level::Open),
        0xCC => Err("permanent RDP level 2"),
        _ => Ok(Level::Protected),
    }
}

/// The bank has 64 pages. An empty WRP range starts after its end.
const fn protected(range: u32) -> bool { range & 0x3F <= (range & 0x003F_0000).wrapping_shr(16) }

/// Get the protected pages of both ranges, `None` for others than those of the
/// loader.
const fn shield(first: u32, second: u32) -> Option<Shield> {
    match (protected(first), protected(second)) {
        (false, false) => Some(Shield::Absent),
        (true, false) if first & FIELDS == GUARDED => Some(Shield::Loader),
        _ => None,
    }
}

/// Read the protected pages of the chip.
fn guarded(session: &mut Session) -> Result<Shield> {
    let mut core = session.core(0)?;
    let (first, second) = (core.read_word_32(WRP1AR)?, core.read_word_32(WRP1BR)?);
    shield(first, second).ok_or_else(|| format!("other pages are write protected: {first:#010X} {second:#010X}").into())
}

/// Get the names of the options for the start that are not set.
fn missing(options: u32) -> Vec<&'static str> {
    START_UP.iter().filter(|&&(bit, _)| options & bit == 0).map(|&(_, name)| name).collect()
}

/// Check busy, configuration busy, option validity and operation errors.
fn ready(core: &mut Core<'_>) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        let flags = core.read_word_32(SR)?;
        if flags & 0x83FA != 0 {
            return Err(format!("FLASH_SR error {flags:#010X}").into());
        }
        if flags & 0x0005_0000 == 0 {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(5));
    }
    Err("flash controller timeout".into())
}

/// Set the bit of a register.
fn enable(core: &mut Core<'_>, (register, bit): (u64, u32)) -> Result<()> {
    let value = core.read_word_32(register)?;
    core.write_word_32(register, value | bit)?;
    Ok(())
}

/// Stop the core and its watchdog. A reset of the running firmware between
/// both steps needs another attempt.
fn stop(core: &mut Core<'_>) -> Result<()> {
    for _ in 0..ATTEMPTS {
        core.halt(TIMEOUT)?;
        enable(core, APBENR1)?;
        enable(core, APB_FZ1)?;
        let (register, bit) = APB_FZ1;
        if core.read_word_32(register)? & bit != 0 && core.core_halted()? {
            return Ok(());
        }
    }
    Err("the core does not stop".into())
}

/// Connect over SWD alone, also after option reload. The board has no
/// connection for NRST.
fn connect(probe: &DebugProbeInfo) -> Result<Session> {
    let mut adapter = probe.open()?;
    adapter.select_protocol(WireProtocol::Swd)?;
    let mut session = adapter.attach(CHIP, Permissions::default())?;
    stop(&mut session.core(0)?)?;
    Ok(session)
}

/// Refuse ambiguous probe selection.
fn probe() -> Result<DebugProbeInfo> {
    let probes = Lister::new().list_all();
    let Ok([single]) = <[DebugProbeInfo; 1]>::try_from(probes) else {
        return Err("connect exactly one SWD probe".into());
    };
    Ok(single)
}

/// Check the loaded level without reading program memory.
fn inspect(session: &mut Session) -> Result<(Level, u32)> {
    let mut core = session.core(0)?;
    let id = core.read_word_32(0x4001_5800)?;
    let size = core.read_word_32(0x1FFF_75E0)?;
    let options = core.read_word_32(OPTR)?;
    let level = identify(id, size, options)?;
    ready(&mut core)?;
    Ok((level, options))
}

/// Report the level loaded at power-up.
pub(super) fn status() -> Result<String> {
    let mut session = connect(&probe()?)?;
    let (level, _) = inspect(&mut session)?;
    let protection = match level {
        Level::Open => "RDP 0 (unprotected)",
        Level::Protected => "RDP 1 (read protected)",
    };
    let pages = match guarded(&mut session)? {
        Shield::Absent => "no page is write protected",
        Shield::Loader => "the loader is write protected",
    };
    Ok(format!("{protection}, {pages}"))
}

/// Change only the RDP byte of the previously loaded user options.
const fn updated(options: u32, level: Level) -> u32 {
    (options & 0xFFFF_FF00)
        | match level {
            Level::Open => 0xAA,
            Level::Protected => 0xBB,
        }
}

/// RM0454 section 3.4.2. The registers read the old values until reload.
///
/// The loader is only protected with [`Level::Protected`], when the flash is
/// written.
fn set_level(session: &mut Session, options: u32, level: Level) -> Result<()> {
    let pages = match level {
        Level::Open => Shield::Absent,
        Level::Protected => Shield::Loader,
    };
    let mut core = session.core(0)?;
    core.halt(TIMEOUT)?;
    ready(&mut core)?;
    if core.read_word_32(OPTR)? != options {
        return Err("unexpected option change".into());
    }
    if core.read_word_32(CR)? & 0x8000_0000 != 0 {
        core.write_word_32(0x4002_2008, 0x4567_0123)?;
        core.write_word_32(0x4002_2008, 0xCDEF_89AB)?;
    }
    if core.read_word_32(CR)? & 0x4000_0000 != 0 {
        core.write_word_32(0x4002_200C, 0x0819_2A3B)?;
        core.write_word_32(0x4002_200C, 0x4C5D_6E7F)?;
    }
    if core.read_word_32(CR)? & 0xC000_0000 != 0 {
        return Err("flash options remain locked".into());
    }
    core.write_word_32(OPTR, updated(options, level))?;
    core.write_word_32(WRP1AR, pages.range())?;
    ready(&mut core)?;
    core.write_word_32(CR, 0x0002_0000)?;
    ready(&mut core)?;
    // Only regression uses OBL_LAUNCH. Protection requires a power cycle.
    match level {
        Level::Open => {
            // The chip restarts at once and breaks the connection, so that an
            // error tells nothing. The caller reads the level afterwards.
            let _sent = core.write_word_32(CR, 0x0800_0000).and_then(|()| core.flush());
        },
        Level::Protected => {
            core.write_word_32(CR, 0x8000_0000)?;
            core.flush()?;
        },
    }
    Ok(())
}

/// Connect to the chip while it restarts without protection, and get its
/// options.
fn reconnect(probe: &DebugProbeInfo) -> Result<(Session, u32)> {
    let mut last = "the chip does not answer after its restart".into();
    for _ in 0..CONNECTS {
        thread::sleep(RESTART);
        let found = connect(probe).and_then(|mut session| {
            let (level, options) = inspect(&mut session)?;
            Ok((session, level, options))
        });
        match found {
            Ok((session, Level::Open, options)) => return Ok((session, options)),
            Ok(_) => last = "RDP regression failed".into(),
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Erase exactly once, then verify the entire bank before programming.
fn erase(probe: &DebugProbeInfo, mut session: Session) -> Result<(Session, u32)> {
    let (level, options) = inspect(&mut session)?;
    let absent = missing(options);
    if !absent.is_empty() {
        return Err(format!("the option bytes need {} set, nothing was erased", absent.join(" and ")).into());
    }
    let pages = guarded(&mut session)?;
    if level == Level::Protected || pages == Shield::Loader {
        // With an empty flash the restart would start the bootloader in the
        // ROM.
        if level == Level::Open && session.core(0)?.read_word_32(FLASH.into())? == BLANK {
            return Err("the loader is write protected and the flash is empty, see docs/flashing.md".into());
        }
        set_level(&mut session, options, Level::Open)?;
        drop(session);
        let (restarted, loaded) = reconnect(probe)?;
        session = restarted;
        if loaded != updated(options, Level::Open) || guarded(&mut session)? != Shield::Absent {
            return Err("unexpected option change".into());
        }
    }
    if level == Level::Open {
        erase_all(&mut session, &mut FlashProgress::empty(), false)?;
    }
    let mut blank = vec![0; FLASH_SIZE];
    session.core(0)?.read_8(FLASH.into(), &mut blank)?;
    if blank.iter().any(|&byte| byte != 0xFF) {
        return Err("main flash was not fully erased".into());
    }
    Ok((session, updated(options, Level::Open)))
}

/// Program and verify before requesting protection.
pub(super) fn install(image: &[u8]) -> Result<()> {
    let adapter = probe()?;
    let initial = connect(&adapter)
        .map_err(|error| format!("no connection, the flash is unchanged: {}", crate::chain(&*error)))?;
    let mut loader = initial.target().flash_loader();
    loader.add_data(FLASH.into(), image)?;
    let (mut session, options) = erase(&adapter, initial)?;
    let mut download = DownloadOptions::default();
    download.skip_erase = true;
    download.verify = true;
    loader.commit(&mut session, download)?;
    set_level(&mut session, options, Level::Protected)
}

#[cfg(test)]
mod tests {
    use super::{FREE, GUARDED, Level, Shield, identify, missing, protected, shield, updated};

    #[test]
    fn options_that_change_the_start_are_told() {
        assert!(missing(0xDFFF_01AA).is_empty(), "as from the factory");
        assert_eq!(missing(0xDFBF_01AA), ["RAM_PARITY_CHECK"], "32 KiB of RAM");
        assert_eq!(missing(0xDAFF_01AA), ["nBOOT_SEL", "nBOOT0"], "the pin counts");
    }

    #[test]
    fn only_the_pages_of_the_loader_may_be_protected() {
        assert_eq!(GUARDED, 0x0001_0000, "pages 0 and 1");
        assert_eq!(shield(GUARDED, FREE), Some(Shield::Loader), "after an installation");
        assert_eq!(shield(0xFF81_FF80, 0x7F), Some(Shield::Loader), "other bits do not count");
        assert_eq!(shield(FREE, FREE), Some(Shield::Absent), "none");
        for (first, second) in
            [(0, FREE), (0x0002_0000, FREE), (0x003F_0000, FREE), (FREE, GUARDED), (GUARDED, GUARDED)]
        {
            assert_eq!(shield(first, second), None, "{first:#X} {second:#X}");
        }
    }

    #[test]
    fn only_reversible_levels_and_matching_targets_are_accepted() {
        assert_eq!(identify(0x1000_0460, 128, 0xAA), Ok(Level::Open));
        assert_eq!(identify(0x460, 128, 0x55), Ok(Level::Protected));
        for (id, size, value) in [(0x460, 128, 0xCC), (0x456, 128, 0xAA), (0x460, 64, 0xAA)] {
            assert!(identify(id, size, value).is_err(), "unsupported target");
        }
        assert!(protected(0));
        assert!(protected(0x003F_003F));
        assert!(!protected(0x3F));
        assert_eq!(updated(0xDFFF_01AA, Level::Protected), 0xDFFF_01BB);
        assert_eq!(updated(0xDFFF_01BB, Level::Open), 0xDFFF_01AA);
    }
}
