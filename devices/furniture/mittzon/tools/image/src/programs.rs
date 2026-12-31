//! Builds the loader and the firmware.

use crate::{
    firmware,
    update::Update,
    vectors::{LOADER, ROOM},
};
use core::error::Error;
use std::{
    env,
    fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

/// Aliases of the loader and the firmware for Cargo, with their names.
const PROGRAMS: [[&str; 2]; 2] = [["loader", "deskshift-stm32g070-loader"], ["image", "deskshift-stm32g070"]];

/// Folder for the built programs, which its end removes.
struct Folder(PathBuf);

impl Drop for Folder {
    #[inline]
    fn drop(&mut self) { let _gone = fs::remove_dir_all(&self.0); }
}

/// Build loader and firmware of this repository, and get the image of the
/// loader and the sealed firmware.
pub fn build() -> Result<(Vec<u8>, Update), Box<dyn Error>> {
    let root = root()?;
    let folder = Folder(env::temp_dir().join(format!("desk-flash-{}", process::id())));
    fs::create_dir_all(&folder.0)?;
    let [loader, elf] = PROGRAMS.map(|program| compile(&root, &folder.0, program));
    let boot = firmware::image(&loader?, &LOADER)?;
    Ok((boot, Update::new(firmware::image(&elf?, &ROOM)?)?))
}

/// Build a program into `directory`, and get its ELF file.
fn compile(root: &Path, directory: &Path, [alias, name]: [&str; 2]) -> Result<Vec<u8>, Box<dyn Error>> {
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args([alias, "--locked", "-Zunstable-options", "--artifact-dir"])
        .arg(directory)
        .status()?;
    if status.success() { Ok(fs::read(directory.join(name))?) } else { Err(format!("{name} does not build").into()) }
}

/// Get the folder of the device.
pub fn root() -> Result<PathBuf, Box<dyn Error>> {
    let tool = Path::new(env!("CARGO_MANIFEST_DIR"));
    Ok(tool.ancestors().nth(2).ok_or("the tool is not in its device")?.to_path_buf())
}
