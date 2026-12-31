//! Source file discovery.

use std::{
    ffi::OsStr,
    fs,
    io,
    path::{Path, PathBuf},
};

/// Crates that compile or link foreign code.
const BUILDERS: [&str; 5] = ["bindgen", "cc", "cmake", "cxx-build", "nasm-rs"];

/// File extensions of assembly, C, C++, objects and libraries.
const FOREIGN: [&str; 14] = ["a", "asm", "c", "cc", "cpp", "cxx", "h", "hh", "hpp", "inl", "lib", "o", "s", "so"];

/// Files found below the given paths.
#[derive(Default)]
pub struct Files {
    /// Foreign files, and manifest lines that name one of [`BUILDERS`].
    pub foreign: Vec<(PathBuf, usize)>,
    /// Rust source files.
    pub sources: Vec<PathBuf>,
}

impl Files {
    /// Add the file `path` if it is relevant.
    fn add(&mut self, path: &Path) -> io::Result<()> {
        let extension = path.extension().and_then(OsStr::to_str).unwrap_or_default();
        if extension == "rs" {
            self.sources.push(path.to_path_buf());
        } else if FOREIGN.contains(&extension.to_ascii_lowercase().as_str()) {
            self.foreign.push((path.to_path_buf(), 1));
        } else if path.file_name() == Some(OsStr::new("Cargo.toml")) {
            let manifest = fs::read_to_string(path)?;
            let lines = manifest.lines().enumerate().filter(|(_, line)| names_builder(line));
            self.foreign.extend(lines.map(|(index, _)| (path.to_path_buf(), index.saturating_add(1))));
        }
        Ok(())
    }
}

/// Collect the files below `paths`; a path without `.rs` files is an error.
pub fn collect(paths: &[PathBuf]) -> Result<Files, String> {
    let mut files = Files::default();
    for path in paths {
        let mut below = Files::default();
        add(path, &mut below).map_err(|error| format!("{}: {error}", path.display()))?;
        if below.sources.is_empty() {
            return Err(format!("{}: no .rs file", path.display()));
        }
        add_workspace(path, &mut below).map_err(|error| format!("{}: {error}", path.display()))?;
        files.foreign.append(&mut below.foreign);
        files.sources.append(&mut below.sources);
    }
    files.foreign.sort();
    files.foreign.dedup();
    files.sources.sort();
    files.sources.dedup();
    Ok(files)
}

/// Whether `path` is a test file by its name or directory.
pub fn is_test_file(path: &Path) -> io::Result<bool> {
    let whole = path.canonicalize()?;
    let mut below = whole.ancestors().skip(1).take_while(|directory| !directory.join("Cargo.toml").is_file());
    Ok(is_test_name(&whole) || below.any(is_test_directory))
}

/// Whether the file name of `path` is that of a test module.
pub fn is_test_name(path: &Path) -> bool {
    path.file_stem().is_some_and(|stem| stem == "tests" || stem == "test_support")
}

/// Add the files below `path`, except cargo build output.
fn add(path: &Path, files: &mut Files) -> io::Result<()> {
    if fs::metadata(path)?.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?.path();
            if !is_target(&entry) {
                add(&entry, files)?;
            }
        }
        Ok(())
    } else {
        files.add(path)
    }
}

/// Add the manifest of the workspace above `path`, which can rename a crate.
fn add_workspace(path: &Path, files: &mut Files) -> io::Result<()> {
    let whole = path.canonicalize()?;
    for manifest in whole.ancestors().skip(1).map(|directory| directory.join("Cargo.toml")) {
        let is_root = manifest.is_file()
            && fs::read_to_string(&manifest)?.lines().any(|line| line.trim_start().starts_with("[workspace"));
        if is_root {
            return files.add(&manifest);
        }
    }
    Ok(())
}

/// Whether `path` is a cargo target directory and not a module `target`.
fn is_target(path: &Path) -> bool {
    path.file_name() == Some(OsStr::new("target"))
        && (path.join("CACHEDIR.TAG").is_file() || path.with_file_name("Cargo.toml").is_file())
}

/// Whether `path` holds integration tests or the submodules of `tests`.
fn is_test_directory(path: &Path) -> bool {
    path.file_name() == Some(OsStr::new("tests"))
        && (path.with_file_name("Cargo.toml").is_file()
            || path.with_extension("rs").is_file()
            || path.join("mod.rs").is_file())
}

/// Whether the manifest `line` names one of [`BUILDERS`].
fn names_builder(line: &str) -> bool {
    let code = line.split('#').next().unwrap_or_default().trim();
    let bare = |text: &str| BUILDERS.contains(&text.trim().trim_matches(['"', '\'']));
    if let Some(table) = code.strip_prefix('[') {
        return table.trim_end_matches(']').rsplit('.').next().is_some_and(bare);
    }
    let key = code.split(['=', '.']).next().is_some_and(bare);
    let package = code.split("package").nth(1).and_then(|rest| rest.trim_start().strip_prefix('='));
    key || package.is_some_and(|rest| rest.split([',', '}']).next().is_some_and(bare))
}
