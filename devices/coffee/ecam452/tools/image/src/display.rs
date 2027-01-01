//! Programs of the display board and the file for its update, see
//! `docs/display-update.md`.

use crate::{
    firmware,
    programs::{Folder, root},
};
use core::{error::Error, ops::Range};
use ecam_display::{
    seal::{FIRMWARE, Label, MEMORY, SEAL, WORD, is_startable},
    unpack::{Chances, unpack},
};
use ecam_loader::VERSION;
use ecam_model::checksum::{Checksum as _, Software};
use lzma_rust2::{LzmaOptions, LzmaWriter};
use std::{fs, io::Write as _, path::Path};

/// Begin of the file for the radio module.
const MAGIC: [u8; 4] = *b"ECDU";

/// Value that fills the last word up.
const ERASED: u8 = 0xFF;

/// Part of the flash of the processor for the loader.
pub const LOADER: Range<u32> = MEMORY..FIRMWARE;

/// Part for the firmware, up to its seal.
pub const ROOM: Range<u32> = FIRMWARE..FIRMWARE.strict_add(SEAL);

/// Part of the RAM for the firmware, into which the starter unpacks it.
pub const PROGRAM: Range<u32> = 0x240C_0000..0x2410_0000;

/// Addresses that a stack can start at: the DTCM with its end.
const STACKS: Range<u32> = 0x2000_0008..0x2002_0001;

/// Variable that tells the installer where the loader is.
const IMAGE: &str = "ECAM_DISPLAY_LOADER";

/// Variable that tells the starter where the packed firmware is.
const PACKED: &str = "ECAM_DISPLAY_FIRMWARE";

/// Get the file for the radio module: the begin, the version, a zero, the
/// length, the check value and the firmware.
pub fn file(mut firmware: Vec<u8>) -> Result<Vec<u8>, Box<dyn Error>> {
    firmware.resize(firmware.len().checked_next_multiple_of(WORD).ok_or("too large")?, ERASED);
    let mut version = [0; 3];
    for (number, text) in version.iter_mut().zip(VERSION) {
        *number = text.parse()?;
    }
    let length = u32::try_from(firmware.len())?;
    let label = Label::new(length, Software.crc32(&firmware), version)
        .filter(|_| firmware.first_chunk().is_some_and(|first| is_startable(first, length)))
        .ok_or("the firmware does not fit to the loader")?;
    let mut file = MAGIC.to_vec();
    file.extend_from_slice(&label.version());
    file.push(0);
    file.extend_from_slice(&label.length().to_le_bytes());
    file.extend_from_slice(&label.checksum().to_le_bytes());
    file.extend_from_slice(&firmware);
    Ok(file)
}

/// Build the loader and the program that installs it, and write both.
pub fn install(loader: &Path, installer: &Path) -> Result<String, Box<dyn Error>> {
    let root = root()?;
    let folder = Folder::new(&root)?;
    let elf = folder.compile(&root, ["display-loader", "ecam452-display-loader"], &[])?;
    let image = firmware::image(&elf, &STACKS, &LOADER)?;
    let own = folder.path().join("display-loader.bin");
    fs::write(&own, &image)?;
    let program =
        folder.compile_with(&root, ["display-install", "ecam452-display-install"], &[], Some((IMAGE, &own)))?;
    fs::write(loader, &image)?;
    fs::write(installer, program)?;
    Ok(format!("loader {} bytes\n{}: for the RAM of the display board", image.len(), installer.display()))
}

/// Pack the `firmware` for the starter, and unpack it as a check.
pub fn pack(firmware: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut options = LzmaOptions::with_preset(9);
    (options.lc, options.lp, options.pb) = (0, 1, 1);
    options.nice_len = LzmaOptions::NICE_LEN_MAX;
    let mut file = u32::try_from(firmware.len())?.to_le_bytes().to_vec();
    file.extend_from_slice(&Software.crc32(firmware).to_le_bytes());
    let mut writer = LzmaWriter::new_no_header(file, &options, false)?;
    writer.write_all(firmware)?;
    let packed = writer.finish()?;
    let mut copy = vec![0; firmware.len()];
    match unpack(&packed, &mut copy, &mut Chances::new(), &mut Software) {
        Some(own) if own == firmware => Ok(packed),
        Some(_) | None => Err("the starter cannot unpack the firmware".into()),
    }
}

/// Build the firmware and its starter, and write the file for the radio module.
pub fn update(path: &Path) -> Result<String, Box<dyn Error>> {
    let root = root()?;
    let folder = Folder::new(&root)?;
    let elf = folder.compile(&root, ["display-firmware", "ecam452-firmware"], &[])?;
    let program = firmware::image(&elf, &STACKS, &PROGRAM)?;
    let own = folder.path().join("firmware.packed");
    fs::write(&own, pack(&program)?)?;
    let starter = folder.compile_with(&root, ["display-image", "ecam452-display-start"], &[], Some((PACKED, &own)))?;
    let firmware = firmware::image(&starter, &STACKS, &ROOM)?;
    let size = firmware.len();
    fs::write(path, file(firmware)?)?;
    Ok(format!(
        "firmware {} bytes, {size} bytes with its starter\n{}: for the radio module",
        program.len(),
        path.display()
    ))
}
