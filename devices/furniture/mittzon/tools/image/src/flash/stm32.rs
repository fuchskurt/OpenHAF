//! Access to the STM32G070CB by SWD, RM0454 sections 3.4 and 3.5.

use super::Result;
use crate::vectors::{FLASH, LOADER};
use core::{result, time::Duration};
use deskshift_loader::{FIRMWARE, PAGE_U32};
use probe_rs::{
    Core,
    MemoryInterface as _,
    Permissions,
    Session,
    architecture::arm::{FullyQualifiedApAddress, dp::DpAddress, sequences::DefaultArmSequence},
    config::Registry,
    flashing::{DownloadOptions, FlashProgress, erase_all},
    probe::{DebugProbeInfo, Probe, WireProtocol, list::Lister},
};
use std::{thread, time::Instant};

/// Name of the chip in `probe-rs`.
const CHIP: &str = "STM32G070CBTx";

/// Size of the flash in bytes.
pub(super) const SIZE: usize = 0x2_0000;

/// Identity of the chip, `DBG_IDCODE`.
const IDENTITY: u64 = 0x4001_5800;
/// Size of the flash in KiB.
const DENSITY: u64 = 0x1FFF_75E0;
/// Clocks of the peripherals, `RCC_APBENR1`.
const APBENR: u64 = 0x4002_103C;
/// Access to the flash, `FLASH_ACR`.
const ACR: u64 = 0x4002_2000;
/// Key of the flash, `FLASH_KEYR`.
const KEYR: u64 = 0x4002_2008;
/// Key of the option bytes, `FLASH_OPTKEYR`.
const OPTKEYR: u64 = 0x4002_200C;
/// Status of the flash, `FLASH_SR`.
const SR: u64 = 0x4002_2010;
/// Control of the flash, `FLASH_CR`.
const CR: u64 = 0x4002_2014;
/// Option bytes in use, `FLASH_OPTR`.
const OPTR: u64 = 0x4002_2020;
/// First range of pages that are protected against a write, `FLASH_WRP1AR`.
const WRP1AR: u64 = 0x4002_202C;
/// Both ranges of protected pages, `FLASH_WRP1AR` and `FLASH_WRP1BR`.
const RANGES: [u64; 2] = [WRP1AR, 0x4002_2030];

/// `DBGEN` in `RCC_APBENR1`, which the identity needs.
const DBGEN: u32 = 0x0800_0000;
/// `EMPTY` in `FLASH_ACR`.
const EMPTY: u32 = 0x0001_0000;
/// Errors in `FLASH_SR`.
const ERRORS: u32 = 0x83FA;
/// Errors of an earlier operation in `FLASH_SR` without `OPTVERR`, which a
/// write of them clears.
const STALE: u32 = 0x03FA;
/// `OPTVERR` in `FLASH_SR`, the error of the loaded option bytes.
const MISMATCH: u32 = 0x8000;
/// `BSY1` and `CFGBSY` in `FLASH_SR`.
const BUSY: u32 = 0x0005_0000;
/// `OPTSTRT` in `FLASH_CR`.
const START: u32 = 0x0002_0000;
/// `OBL_LAUNCH` in `FLASH_CR`, which resets the chip.
const LAUNCH: u32 = 0x0800_0000;
/// `LOCK` in `FLASH_CR`.
const LOCK: u32 = 0x8000_0000;
/// `OPTLOCK` in `FLASH_CR`.
const OPTLOCK: u32 = 0x4000_0000;
/// Byte of the read protection in `FLASH_OPTR`.
const RDP: u32 = 0xFF;
/// Options in `FLASH_OPTR` that have to be set, with their names. Without them
/// the last 4 KiB of the RAM are missing, or a pin or an option starts the
/// bootloader in the ROM.
const START_UP: [(u32, &str); 3] =
    [(0x0040_0000, "RAM_PARITY_CHECK"), (0x0100_0000, "nBOOT_SEL"), (0x0400_0000, "nBOOT0")];
/// Value of this byte without a protection.
const OPEN: u32 = 0xAA;
/// Value of this byte for the protection that nothing removes.
const SEALED: u32 = 0xCC;

/// Bits of a page in a range of protected pages, its first page from bit 0
/// and its last one from bit 16 on.
const PAGE: u32 = 0x7F;
/// The same bits without the highest one, which the 64 pages do not need.
const SHORT: u32 = 0x3F;
/// Both pages of a range.
const FIELDS: u32 = PAGE.strict_shl(16) | PAGE;
/// Last page of the loader.
const LAST: u32 = LOADER.end.strict_sub(LOADER.start).strict_div(PAGE_U32).strict_sub(1);
/// `FLASH_WRP1AR` without pages: the range starts behind its end.
const FREE: u32 = SHORT;
/// `FLASH_WRP1AR` with the pages of the loader, from page 0 on.
const GUARDED: u32 = LAST.strict_shl(16);
/// First word of an empty flash, with which the chip starts the bootloader in
/// its ROM.
const BLANK: u32 = 0xFFFF_FFFF;

/// Reset by software, `AIRCR`.
const AIRCR: u64 = 0xE000_ED0C;
/// Control of the core by a probe, `DHCSR`.
const DHCSR: u64 = 0xE000_EDF0;
/// Events at which the core halts, `DEMCR`.
const DEMCR: u64 = 0xE000_EDFC;
/// Key, `SYSRESETREQ` in `AIRCR`.
const RESET: u32 = 0x05FA_0004;
/// Key, `C_HALT` and `C_DEBUGEN` in `DHCSR`.
const HALT: u32 = 0xA05F_0003;
/// `VC_CORERESET` in `DEMCR`.
const CATCH: u32 = 0x0000_0001;

/// Speeds of the probe in kHz, one after the other.
const SPEEDS: [u32; 3] = [1_800, 480, 100];

/// Error of a protection of pages that stays.
const STUCK: &str = "pages are still protected against a write";
/// Error of a chip that is written, but whose protected pages are not checked.
const UNFINISHED: &str = "loader and firmware are written and verified, but the protection of the pages of the loader \
                          is not confirmed. The chip may be halted, or may run the new firmware. Switch its supply off \
                          and on, and repeat the task";

/// Longest time of an operation.
const TIMEOUT: Duration = Duration::from_secs(5);
/// Time of the reset with new option bytes.
const RELOAD: Duration = Duration::from_millis(500);
/// Time between two looks at the status.
const PAUSE: Duration = Duration::from_millis(5);

/// What a task writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Job {
    /// Loader and firmware into an erased flash, with protected pages of the
    /// loader.
    Install,
    /// Loader and firmware into their pages only, with protected pages of the
    /// loader.
    Keep,
    /// A backup into an erased flash, without protected pages.
    Restore,
}

/// Read protection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Level {
    /// None, RDP 0.
    Open,
    /// The flash cannot be read, RDP 1. Its end erases the flash.
    Protected,
}

/// Pages that the chip protects against a write.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shield {
    /// None.
    Absent,
    /// Those of the loader, in the first range.
    Loader,
}

/// Get the first and the last page of a `range` of protected pages in these
/// `bits`, `None` for an empty one, which starts behind its end.
const fn area(range: u32, bits: u32) -> Option<[u32; 2]> {
    let (first, last) = (range & bits, range.wrapping_shr(16) & bits);
    if first <= last { Some([first, last]) } else { None }
}

/// Check that a `range` of protected pages is empty with 6 and with 7 bits of
/// a page.
const fn empty(range: u32) -> bool { area(range, PAGE).is_none() && area(range, SHORT).is_none() }

/// Attach to the chip and halt it at its first instruction, without `NRST`.
fn attach(probe: &DebugProbeInfo) -> Result<Session> {
    let mut failures = Vec::new();
    for speed in SPEEDS {
        match halt(probe, speed) {
            Ok(session) => return Ok(session),
            Err(error) => failures.push(format!("{speed} kHz, attach: {error}")),
        }
        // A chip that sleeps cannot halt, but it takes a reset.
        match reset(probe, speed).and_then(|()| halt(probe, speed)) {
            Ok(session) => return Ok(session),
            Err(error) => failures.push(format!("{speed} kHz, reset by SWD: {error}")),
        }
    }
    Err(format!("the chip does not answer\n{}", failures.join("\n")).into())
}

/// Check that an image fits into the flash of the chip, without a probe.
pub(super) fn check(image: &[u8]) -> Result<()> {
    let target = Registry::from_builtin_families().get_target_by_name(CHIP)?;
    target.flash_loader().add_data(FLASH.into(), image)?;
    Ok(())
}

/// Connect to the chip and halt it at its first instruction.
///
/// The reset turns the motors and the watchdog off, which would reset the chip
/// again meanwhile.
fn connect(probe: &DebugProbeInfo) -> Result<Session> {
    let mut session = attach(probe)?;
    let mut core = session.core(0)?;
    let clocks = core.read_word_32(APBENR)?;
    core.write_word_32(APBENR, clocks | DBGEN)?;
    drop(core);
    Ok(session)
}

/// Tell the protection, the options and the protected pages of a chip.
fn describe(level: Level, options: u32, ranges: [u32; 2]) -> String {
    let protection = match level {
        Level::Open => "RDP 0, not protected",
        Level::Protected => "RDP 1, the flash cannot be read. `cargo make flash` removes the protection",
    };
    let missing = missing(options);
    let start = if missing.is_empty() {
        "the options for the start are set".into()
    } else {
        format!("{} not set, see docs/flashing.md", missing.join(" and "))
    };
    let pages = match shield(ranges) {
        Some(Shield::Absent) => "No page is protected against a write".into(),
        Some(Shield::Loader) => format!("The pages of the loader are protected against a write, {}", registers(ranges)),
        None => format!(
            "Other pages than those of the loader are protected against a write, {}. The tasks that write refuse this \
             chip, see docs/flashing.md",
            registers(ranges)
        ),
    };
    format!("{protection}\nFLASH_OPTR {options:#010X}, {start}\n{pages}")
}

/// Erase the whole flash without protected pages, and check that it is empty.
fn erase(probe: &DebugProbeInfo, mut session: Session, level: Level, options: u32, found: Shield) -> Result<Session> {
    match level {
        Level::Open => {
            if found == Shield::Loader {
                session = release(probe, session)?;
            }
            erase_all(&mut session, &mut FlashProgress::empty(), false)?;
        },
        Level::Protected => {
            unprotect(&mut session, options, found)?;
            session = reload(probe, session)?;
            if inspect(&mut session)?.0 != Level::Open {
                return Err("the read protection is still there".into());
            }
            if shield(ranges(&mut session)?) != Some(Shield::Absent) {
                return Err(STUCK.into());
            }
        },
    }
    if read(&mut session, SIZE)?.iter().any(|&byte| byte != 0xFF) {
        return Err("the flash is not empty after its erase".into());
    }
    Ok(session)
}

/// Attach to the chip once, reset it and halt it.
fn halt(probe: &DebugProbeInfo, speed: u32) -> Result<Session> {
    let mut session = open(probe, speed)?.attach(CHIP, Permissions::default())?;
    session.core(0)?.reset_and_halt(TIMEOUT)?;
    Ok(session)
}

/// Get the protection of a chip with these values, an error if it is another
/// chip or sealed.
const fn identify(id: u32, size: u32, options: u32) -> result::Result<Level, &'static str> {
    if id & 0xFFF != 0x460 || size & 0xFFFF != 128 {
        return Err("this is no STM32G070CB");
    }
    match options & RDP {
        OPEN => Ok(Level::Open),
        SEALED => Err("the chip is sealed for good, RDP 2"),
        _ => Ok(Level::Protected),
    }
}

/// Get the protection and the option bytes of the chip.
fn inspect(session: &mut Session) -> Result<(Level, u32)> {
    let mut core = session.core(0)?;
    let options = core.read_word_32(OPTR)?;
    let level = identify(core.read_word_32(IDENTITY)?, core.read_word_32(DENSITY)?, options)?;
    Ok((level, options))
}

/// Write an `image` as the `job` tells, verify it and start it.
///
/// The protection of pages changes only while the flash has a whole program:
/// before its erase, and after the image is verified. The end of a read
/// protection loads the option bytes with an erased flash.
pub(super) fn install(image: &[u8], job: Job) -> Result<()> {
    let probe = probe()?;
    let mut session = connect(&probe)?;
    let (level, options) = inspect(&mut session)?;
    sound(status_of(&mut session)?)?;
    let found = permit(options, ranges(&mut session)?)?;
    let (address, data, shield) = match (job, level) {
        (Job::Install | Job::Restore, _) => {
            session = erase(&probe, session, level, options, found)?;
            (FLASH, image, Shield::Absent)
        },
        (Job::Keep, Level::Protected) => return Err("the end of the read protection erases the records".into()),
        (Job::Keep, Level::Open) => {
            let pages = read(&mut session, FIRMWARE)?;
            if let Some(firmware) = rest(image, &pages) {
                (LOADER.end, firmware, found)
            } else {
                if found == Shield::Loader {
                    session = release(&probe, session)?;
                }
                (FLASH, image, Shield::Absent)
            }
        },
    };
    let mut loader = session.target().flash_loader();
    loader.add_data(address.into(), data)?;
    let mut download = DownloadOptions::default();
    download.skip_erase = job != Job::Keep;
    download.verify = true;
    loader.commit(&mut session, download)?;
    unmark(&mut session)?;
    if job != Job::Restore && shield == Shield::Absent {
        session = protect(&probe, session).map_err(|error| format!("{UNFINISHED}: {error}"))?;
    }
    session.core(0)?.reset()?;
    Ok(())
}

/// Get the names of the options for the start that are not set.
fn missing(options: u32) -> Vec<&'static str> {
    START_UP.iter().filter(|&&(bit, _)| options & bit == 0).map(|&(_, name)| name).collect()
}

/// Open the probe with this `speed` in kHz.
fn open(probe: &DebugProbeInfo, speed: u32) -> Result<Probe> {
    let mut adapter = probe.open()?;
    adapter.select_protocol(WireProtocol::Swd)?;
    let _set: u32 = adapter.set_speed(speed)?;
    Ok(adapter)
}

/// Get the protected pages of a chip, an error if its options can start the
/// bootloader in the ROM or if other pages than those of the loader are
/// protected against a write.
fn permit(options: u32, ranges: [u32; 2]) -> result::Result<Shield, String> {
    let missing = missing(options);
    if !missing.is_empty() {
        return Err(format!(
            "the option bytes need {} set, FLASH_OPTR is {options:#010X}, see docs/flashing.md",
            missing.join(" and ")
        ));
    }
    shield(ranges).ok_or_else(|| {
        format!(
            "other pages than those of the loader are protected against a write, {}, see docs/flashing.md",
            registers(ranges)
        )
    })
}

/// Get the only probe.
fn probe() -> Result<DebugProbeInfo> {
    <[DebugProbeInfo; 1]>::try_from(Lister::new().list_all())
        .map(|[single]| single)
        .map_err(|found| format!("{} probes are connected instead of one", found.len()).into())
}

/// Unlock the option bytes and program them with these `values` of their
/// registers.
fn program(core: &mut Core<'_>, values: &[(u64, u32)]) -> Result<()> {
    wait(core)?;
    for (lock, register, keys) in
        [(LOCK, KEYR, [0x4567_0123, 0xCDEF_89AB]), (OPTLOCK, OPTKEYR, [0x0819_2A3B, 0x4C5D_6E7F])]
    {
        if core.read_word_32(CR)? & lock != 0 {
            for key in keys {
                core.write_word_32(register, key)?;
            }
        }
        if core.read_word_32(CR)? & lock != 0 {
            return Err("the option bytes stay locked".into());
        }
    }
    for &(register, value) in values {
        core.write_word_32(register, value)?;
    }
    core.write_word_32(CR, START)?;
    wait(core)
}

/// Protect the pages of the loader against a write, which resets the chip.
/// The flash has a whole program then.
fn protect(probe: &DebugProbeInfo, mut session: Session) -> Result<Session> {
    let mut core = session.core(0)?;
    core.write_word_32(SR, STALE)?;
    program(&mut core, &[(WRP1AR, GUARDED)])?;
    drop(core);
    session = reload(probe, session)?;
    if shield(ranges(&mut session)?) != Some(Shield::Loader) {
        return Err("the pages of the loader are not protected".into());
    }
    sound(status_of(&mut session)?)?;
    unmark(&mut session)?;
    Ok(session)
}

/// Get the ranges of the pages that are protected against a write.
fn ranges(session: &mut Session) -> Result<[u32; 2]> {
    let mut core = session.core(0)?;
    let [first, second] = RANGES;
    Ok([core.read_word_32(first)?, core.read_word_32(second)?])
}

/// Read the first `length` bytes of the flash.
fn read(session: &mut Session, length: usize) -> Result<Vec<u8>> {
    let mut content = vec![0; length];
    session.core(0)?.read(FLASH.into(), &mut content)?;
    Ok(content)
}

/// Tell both `ranges` of protected pages as their registers.
fn registers([first, second]: [u32; 2]) -> String { format!("FLASH_WRP1AR {first:#010X}, FLASH_WRP1BR {second:#010X}") }

/// Remove the protection of the pages of the loader, which resets the chip.
/// The flash has to have a program then.
fn release(probe: &DebugProbeInfo, mut session: Session) -> Result<Session> {
    let mut core = session.core(0)?;
    if core.read_word_32(FLASH.into())? == BLANK {
        return Err("the pages of the loader are protected and the flash is empty, see docs/flashing.md".into());
    }
    core.write_word_32(SR, STALE)?;
    program(&mut core, &[(WRP1AR, FREE)])?;
    drop(core);
    session = reload(probe, session)?;
    if shield(ranges(&mut session)?) != Some(Shield::Absent) {
        return Err(STUCK.into());
    }
    Ok(session)
}

/// Load the programmed option bytes, which resets the chip, and connect to it
/// again.
fn reload(probe: &DebugProbeInfo, mut session: Session) -> Result<Session> {
    let mut core = session.core(0)?;
    // Requests a halt at the reset. `connect` halts the chip in any case.
    core.write_word_32(DEMCR, CATCH)?;
    // The chip resets, so that the answer to this write may be missing.
    let _reset = core.write_word_32(CR, LAUNCH).and_then(|()| core.flush());
    drop(core);
    drop(session);
    thread::sleep(RELOAD);
    connect(probe)
}

/// Get the image behind the loader if the flash has its loader in these
/// `pages`.
fn rest<'image>(image: &'image [u8], pages: &[u8]) -> Option<&'image [u8]> {
    let (loader, firmware) = image.split_at_checked(FIRMWARE)?;
    (loader == pages).then_some(firmware)
}

/// Reset the chip by SWD so that it halts at its first instruction, also if it
/// sleeps.
fn reset(probe: &DebugProbeInfo, speed: u32) -> Result<()> {
    let mut adapter = open(probe, speed)?;
    adapter.attach_to_unspecified()?;
    let mut interface =
        adapter.try_into_arm_debug_interface(DefaultArmSequence::create()).map_err(|(_probe, error)| error)?;
    interface.select_debug_port(DpAddress::Default)?;
    let mut memory = interface.memory_interface(&FullyQualifiedApAddress::v1_with_default_dp(0))?;
    memory.write_word_32(DHCSR, HALT)?;
    memory.write_word_32(DEMCR, CATCH)?;
    // The answer to this write may be missing.
    let _reset = memory.write_word_32(AIRCR, RESET).and_then(|()| memory.flush());
    thread::sleep(PAUSE);
    Ok(())
}

/// Get the protected pages of both `ranges`, `None` for other pages than those
/// of the loader or for ranges that 6 and 7 bits of a page read differently.
const fn shield([first, second]: [u32; 2]) -> Option<Shield> {
    if !empty(second) {
        return None;
    }
    if empty(first) {
        Some(Shield::Absent)
    } else if first & FIELDS == GUARDED {
        Some(Shield::Loader)
    } else {
        None
    }
}

/// Check that a `status` of the flash is without `OPTVERR`.
fn sound(status: u32) -> result::Result<(), String> {
    if status & MISMATCH == 0 {
        return Ok(());
    }
    Err(format!(
        "FLASH_SR is {status:#010X} with OPTVERR, an error of the loaded option bytes. The tasks do not change the \
         option bytes of such a chip, see docs/flashing.md"
    ))
}

/// Tell the protection, the options, the protected pages and whether the flash
/// is empty.
pub(super) fn status() -> Result<String> {
    let mut session = connect(&probe()?)?;
    let (level, options) = inspect(&mut session)?;
    let mut text = describe(level, options, ranges(&mut session)?);
    if let Err(error) = sound(status_of(&mut session)?) {
        text = format!("{text}\n{error}");
    }
    if level == Level::Open {
        text = format!("{text}\n{}", tell(&read(&mut session, SIZE)?));
    }
    session.core(0)?.reset()?;
    Ok(text)
}

/// Get the status of the flash, `FLASH_SR`.
fn status_of(session: &mut Session) -> Result<u32> { Ok(session.core(0)?.read_word_32(SR)?) }

/// Tell whether a flash with this `content` is empty.
fn tell(content: &[u8]) -> &'static str {
    if content.iter().all(|&byte| byte == 0xFF) { "Empty" } else { "Contains a program" }
}

/// Clear `EMPTY`, with which a chip starts the bootloader in its ROM, also
/// after a reset.
fn unmark(session: &mut Session) -> Result<()> {
    let mut core = session.core(0)?;
    let access = core.read_word_32(ACR)?;
    core.write_word_32(ACR, access & !EMPTY)?;
    Ok(())
}

/// Program the end of the read protection, which erases the flash, and of the
/// protection of the pages of the loader.
fn unprotect(session: &mut Session, options: u32, found: Shield) -> Result<()> {
    let mut core = session.core(0)?;
    let open = (OPTR, without_protection(options));
    match found {
        Shield::Absent => program(&mut core, &[open]),
        Shield::Loader => program(&mut core, &[open, (WRP1AR, FREE)]),
    }
}

/// Wait until the flash has done its work.
fn wait(core: &mut Core<'_>) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < TIMEOUT {
        let status = core.read_word_32(SR)?;
        if status & ERRORS != 0 {
            return Err(format!("the flash reports {status:#010X}").into());
        }
        if status & BUSY == 0 {
            return Ok(());
        }
        thread::sleep(PAUSE);
    }
    Err("the flash is still busy".into())
}

/// Get the `options` without the read protection.
const fn without_protection(options: u32) -> u32 { options & !RDP | OPEN }

#[cfg(test)]
mod tests {
    use super::{
        FREE,
        GUARDED,
        Level,
        PAGE,
        SEALED,
        SHORT,
        SIZE,
        Shield,
        area,
        check,
        describe,
        empty,
        identify,
        missing,
        permit,
        rest,
        shield,
        sound,
        tell,
        without_protection,
    };
    use crate::vectors::FLASH;
    use deskshift_loader::FIRMWARE;

    #[test]
    fn only_the_right_chip_is_accepted() {
        assert_eq!(identify(0x1000_0460, 128, 0xDFFF_E1AA), Ok(Level::Open), "not protected");
        assert_eq!(identify(0x460, 128, 0xDFFF_E155), Ok(Level::Protected), "RDP 1");
        assert_eq!(identify(0x460, 128, 0xDBFF_E1AA), Ok(Level::Open), "the options do not hide the chip");
        for (id, size, options) in [(0x460, 128, 0xDFFF_E1CC), (0x456, 128, 0xDFFF_E1AA), (0x460, 64, 0xDFFF_E1AA)] {
            assert!(identify(id, size, options).is_err(), "{id:#X} {size} {options:#X}");
        }
    }

    #[test]
    fn wrong_options_and_protected_pages_are_refused_and_told() {
        assert_eq!(permit(0xDFFF_E1AA, [0x3F, 0x3F]), Ok(Shield::Absent), "as from the factory");
        assert_eq!(
            permit(0xDFFF_E155, [0x3F, 0x3F]),
            Ok(Shield::Absent),
            "the read protection is no option for the start"
        );
        assert_eq!(permit(0xDFFF_E1AA, [0x0001_0000, 0x3F]), Ok(Shield::Loader), "the pages of the loader");
        for (options, names) in [
            (0xDFBF_E1AA, vec!["RAM_PARITY_CHECK"]),
            (0xDEFF_E1AA, vec!["nBOOT_SEL"]),
            (0xDBFF_E1AA, vec!["nBOOT0"]),
            (0xDABF_E1AA, vec!["RAM_PARITY_CHECK", "nBOOT_SEL", "nBOOT0"]),
        ] {
            assert_eq!(missing(options), names, "{options:#X}");
            assert!(
                permit(options, [0x3F, 0x3F]).is_err_and(|text| text.contains(&names.join(" and "))),
                "{options:#X}"
            );
        }
        assert!(
            permit(0xDBFF_E1AA, [0x0001_0000, 0x3F]).is_err_and(|text| text.contains("nBOOT0")),
            "the options count with protected pages of the loader"
        );
        assert_eq!(
            permit(0xDFFF_E1AA, [0x3F, 0x0001_0000]),
            Err("other pages than those of the loader are protected against a write, FLASH_WRP1AR 0x0000003F, \
                 FLASH_WRP1BR 0x00010000, see docs/flashing.md"
                .into()),
            "the second range"
        );
        assert_eq!(
            describe(Level::Open, 0xDFFF_E1AA, [0x3F, 0x3F]),
            "RDP 0, not protected\nFLASH_OPTR 0xDFFFE1AA, the options for the start are set\nNo page is protected against \
             a write",
            "as from the factory"
        );
        let text = describe(Level::Protected, 0xDBFF_E155, [0x0001_0000, 0x3F]);
        assert!(text.starts_with("RDP 1"), "the read protection");
        assert!(text.contains("FLASH_OPTR 0xDBFFE155, nBOOT0 not set"), "the option");
        assert!(
            text.ends_with(
                "The pages of the loader are protected against a write, FLASH_WRP1AR 0x00010000, FLASH_WRP1BR 0x0000003F"
            ),
            "the pages of the loader"
        );
        assert!(
            describe(Level::Open, 0xDFFF_E1AA, [0x0002_0000, 0x3F]).ends_with(
                "Other pages than those of the loader are protected against a write, FLASH_WRP1AR 0x00020000, \
                 FLASH_WRP1BR 0x0000003F. The tasks that write refuse this chip, see docs/flashing.md"
            ),
            "other pages"
        );
    }

    #[test]
    fn only_the_pages_of_the_loader_may_be_protected() {
        assert_eq!(GUARDED, 0x0001_0000, "pages 0 and 1, which are the 4 KiB of the loader");
        assert_eq!(FREE, 0x3F, "the range starts at the last page and ends at the first one");
        assert_eq!(shield([GUARDED, FREE]), Some(Shield::Loader), "what the installation sets");
        assert_eq!(shield([FREE, FREE]), Some(Shield::Absent), "what the tasks set before an erase");
        assert_eq!(shield([0x7F, 0x7F]), Some(Shield::Absent), "the first page with 7 bits");
        assert_eq!(shield([0xFF80_FFFF, 0xFF80_FF7F]), Some(Shield::Absent), "bits behind the pages do not count");
        assert_eq!(shield([0xFF81_FF80, FREE]), Some(Shield::Loader), "nor do they here");
        for ranges in [
            [0, FREE],
            [0x0002_0000, FREE],
            [0x0001_0001, FREE],
            [0x003F_0000, FREE],
            [0x0020_0002, FREE],
            [FREE, GUARDED],
            [GUARDED, GUARDED],
            [GUARDED, 0x003F_003D],
            [FREE, 0x003F_003F],
            [0x0001_0040, FREE],
            [0x0041_0000, FREE],
            [0x0041_0040, FREE],
            [0x0040_003F, FREE],
            [FREE, 0x0001_0040],
            [GUARDED, 0x0040_003F],
        ] {
            assert_eq!(shield(ranges), None, "{ranges:#X?}");
            assert!(permit(0xDFFF_E1AA, ranges).is_err(), "{ranges:#X?}");
        }
    }

    #[test]
    fn a_loader_that_is_there_is_not_written() {
        let mut image = vec![1; FIRMWARE];
        image.extend_from_slice(&[2; 16]);
        assert_eq!(rest(&image, &[1; FIRMWARE]), Some(&[2; 16][..]), "the same loader");
        assert_eq!(rest(&image, &[0xFF; FIRMWARE]), None, "an empty flash");
        let mut other = vec![1; FIRMWARE];
        other.pop();
        other.push(0);
        assert_eq!(rest(&image, &other), None, "another last byte");
        assert_eq!(rest(&[1; 16], &[1; 16]), None, "an image without a firmware");
    }

    #[test]
    fn options_and_ranges_are_read() {
        assert_eq!(without_protection(0xDFFF_E1BB), 0xDFFF_E1AA, "only the protection changes");
        for options in [0xDFFF_E1AA, 0xDFFF_E155, 0xDFFF_E100, 0xDFFF_E1FF] {
            assert_ne!(without_protection(options) & 0xFF, SEALED, "{options:#X} is never sealed");
        }
        assert_eq!(area(0, PAGE), Some([0, 0]), "the first page");
        assert_eq!(area(0x0001_0000, PAGE), Some([0, 1]), "the first two pages");
        assert_eq!(area(0x003F_003F, PAGE), Some([63, 63]), "the last page");
        assert_eq!(area(0x3F, PAGE), None, "none");
        assert_eq!(area(0x0001_0002, PAGE), None, "it starts behind its end");
        assert_eq!(area(0x0001_0040, PAGE), None, "7 bits");
        assert_eq!(area(0x0001_0040, SHORT), Some([0, 1]), "6 bits");
        assert_eq!(area(0xFFC0_FFFF, SHORT), None, "bits behind the pages do not count");
        assert!(empty(0x3F) && empty(0x7F), "with both widths");
        assert!(!empty(0x0001_0040) && !empty(0x0040_003F), "with one width only");
        assert!(sound(0).is_ok() && sound(0x0001_03FB).is_ok(), "other flags");
        assert!(sound(0x8000).is_err_and(|text| text.contains("FLASH_SR is 0x00008000 with OPTVERR")), "OPTVERR");
    }

    #[test]
    fn the_content_of_the_flash_is_told() {
        assert_eq!(tell(&vec![0xFF; SIZE]), "Empty", "erased");
        assert_eq!(tell(&vec![0; SIZE]), "Contains a program", "written");
    }

    #[test]
    fn an_image_has_to_fit_into_the_chip() {
        assert!(check(&vec![0; SIZE]).is_ok(), "the whole flash from {FLASH:#X} on");
        assert!(check(&vec![0; SIZE.strict_add(1)]).is_err(), "too large");
    }
}
