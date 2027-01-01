//! Builds the loader and the firmware.

use crate::{
    firmware,
    update::Update,
    vectors::{LOADER, RAM, ROOM},
};
use core::error::Error;
use std::{
    env,
    fs,
    path::{Path, PathBuf},
    process::{self, Command},
};

/// Loads that a firmware may use.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loads {
    /// All loads.
    Heater,
    /// Cold operation.
    #[cfg(feature = "probe-rs")]
    Mechanics,
    /// Measurements only.
    #[cfg(feature = "probe-rs")]
    Off,
}

impl Loads {
    /// Get the arguments for Cargo.
    const fn arguments(self) -> &'static [&'static str] {
        match self {
            Self::Heater => &[],
            #[cfg(feature = "probe-rs")]
            Self::Mechanics => &["--no-default-features", "--features", "mechanics"],
            #[cfg(feature = "probe-rs")]
            Self::Off => &["--no-default-features"],
        }
    }

    /// Get the loads as a text.
    #[cfg(feature = "probe-rs")]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Heater => "brew unit, grinder, pump, valves and heater",
            Self::Mechanics => "brew unit, grinder, pump and valves",
            Self::Off => "none",
        }
    }
}

/// Folder for the built programs, which its end removes.
pub struct Folder(PathBuf);

impl Folder {
    /// Build a program with an alias of Cargo, and get its ELF file.
    pub fn compile(
        &self,
        root: &Path,
        [alias, name]: [&str; 2],
        arguments: &[&str],
    ) -> Result<Vec<u8>, Box<dyn Error>> {
        self.compile_with(root, [alias, name], arguments, None)
    }

    /// Build a program that needs another `file` by this variable.
    pub fn compile_with(
        &self,
        root: &Path,
        [alias, name]: [&str; 2],
        arguments: &[&str],
        file: Option<(&str, &Path)>,
    ) -> Result<Vec<u8>, Box<dyn Error>> {
        let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
            .current_dir(root)
            .envs(file)
            .args([alias, "--locked", "-Zunstable-options", "--artifact-dir"])
            .arg(&self.0)
            .args(arguments)
            .status()?;
        if status.success() { Ok(fs::read(self.0.join(name))?) } else { Err(format!("{name} does not build").into()) }
    }

    /// Create a folder in the one for the built files.
    pub fn new(root: &Path) -> Result<Self, Box<dyn Error>> {
        let path = root.join("target").join(format!("ecam-flash-{}", process::id()));
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    /// Get its path.
    pub fn path(&self) -> &Path { &self.0 }
}

impl Drop for Folder {
    #[inline]
    fn drop(&mut self) { let _gone = fs::remove_dir_all(&self.0); }
}

/// Build the loader and the firmware with these `loads`, and get the image of
/// the loader and the sealed firmware.
pub fn build(loads: Loads) -> Result<(Vec<u8>, Update), Box<dyn Error>> {
    let root = root()?;
    let folder = Folder::new(&root)?;
    let loader = folder.compile(&root, ["loader", "ecam452-loader"], &[])?;
    let elf = folder.compile(&root, ["image", "ecam452-power"], loads.arguments())?;
    Ok((firmware::image(&loader, &RAM, &LOADER)?, Update::new(firmware::image(&elf, &RAM, &ROOM)?)?))
}

/// Get the folder of the device.
pub fn root() -> Result<PathBuf, Box<dyn Error>> {
    let tool = Path::new(env!("CARGO_MANIFEST_DIR"));
    Ok(tool.ancestors().nth(2).ok_or("the tool is not in its device")?.to_path_buf())
}
