//! Tests of the exit code and the file selection.

#![forbid(unsafe_code)]

use std::{
    env,
    fs,
    path::{Path, PathBuf},
    process::{Command, id},
};

/// Source that breaks a rule outside of tests only.
const STRICT: &str = "fn f(a: u32) -> u32 { a.strict_add(1) }\n";

/// Temporary directory, removed on drop.
struct Directory(PathBuf);

impl Directory {
    /// Create the directory `name` with `files` as (path, contents).
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = env::temp_dir().join(format!("arith-check-{}-{name}", id()));
        for (path, content) in files {
            let file = root.join(path);
            fs::create_dir_all(file.parent().expect("a file is in a directory")).expect("it can be made");
            fs::write(file, content).expect("it can be written");
        }
        Self(root)
    }

    /// Get the exit code and output of a check of `paths` in this directory.
    fn check(&self, paths: &[&str]) -> (Option<i32>, String) { check(&self.0, paths) }
}

impl Drop for Directory {
    fn drop(&mut self) { drop(fs::remove_dir_all(&self.0)); }
}

/// Get the exit code and output of a check of `paths` in `root`.
fn check(root: &Path, paths: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_arith-check"))
        .args(paths.iter().map(|path| root.join(path)))
        .output()
        .expect("the tool runs");
    (output.status.code(), String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn a_violation_fails_and_names_its_place() {
    let directory = Directory::new("violation", &[("src/lib.rs", "fn f() {}\nfn g(a: u8) -> u8 { a + 1 }\n")]);
    let (code, output) = directory.check(&["src"]);
    assert_eq!(code, Some(1));
    assert!(output.contains("lib.rs:2:23: an operator"), "{output}");
    assert!(output.ends_with("1 files, 1 findings\n"), "{output}");
}

#[test]
fn clean_code_passes() {
    let directory = Directory::new("clean", &[("src/lib.rs", "fn f(a: u8) -> u8 { a.wrapping_add(1) }\n")]);
    assert_eq!(directory.check(&["src", "src/lib.rs"]), (Some(0), "1 files, 0 findings\n".to_owned()));
}

#[test]
fn a_check_of_nothing_is_an_error() {
    let directory = Directory::new("nothing", &[("src/lib.rs", ""), ("empty/read.me", ""), ("bad/lib.rs", "fn f( {")]);
    for paths in [&[][..], &["empty"], &["src", "empty"], &["src", "missing"], &["src", "bad"]] {
        assert_eq!(directory.check(paths).0, Some(2), "{paths:?}");
    }
}

#[test]
fn directories_above_the_package_make_no_tests() {
    let directory = Directory::new("tests", &[
        ("tests/Cargo.toml", ""),
        ("tests/src/lib.rs", STRICT),
        ("tests/src/a/tests/lib.rs", STRICT),
        ("tests/src/b/tests.rs", STRICT),
        ("tests/src/b/tests/lib.rs", STRICT),
        ("tests/tests/lib.rs", STRICT),
    ]);
    let (code, output) = directory.check(&["tests"]);
    assert_eq!(code, Some(1));
    assert!(output.contains("a/tests/lib.rs:1:25: strict_*"), "a directory that only has the name: {output}");
    assert!(output.ends_with("5 files, 2 findings\n"), "{output}");
    assert_eq!(directory.check(&["tests/tests", "tests/src/b"]).0, Some(0));
}

#[test]
fn only_a_target_of_cargo_is_left_out() {
    let directory = Directory::new("target", &[
        ("Cargo.toml", ""),
        ("other/target/CACHEDIR.TAG", ""),
        ("other/target/built.rs", STRICT),
        ("src/target/lib.rs", STRICT),
        ("target/built.rs", STRICT),
    ]);
    let (code, output) = directory.check(&["."]);
    assert_eq!(code, Some(1));
    assert!(output.ends_with("1 files, 1 findings\n"), "{output}");
}

#[test]
fn what_is_not_rust_fails() {
    let directory = Directory::new("foreign", &[
        ("Cargo.toml", "[package]\nname = \"cc\"\n[build-dependencies]\ncc = \"1\" # builds C\n"),
        ("a/Cargo.toml", "[build-dependencies.cc]\nversion = \"1\"\n"),
        ("b/Cargo.toml", "[build-dependencies]\nx = { version = \"1\", package = \"cc\" }\n"),
        ("ok/Cargo.toml", "# cc = \"1\"\n[dependencies]\ncccc = \"1\"\nriscv = \"0.16\"\n"),
        ("src/lib.rs", "fn f() { unsafe { asm!(\"nop\") } }\n"),
        ("src/start.S", "nop"),
        ("src/start.c", ""),
        ("src/link.ld", ""),
        ("target/built.o", ""),
    ]);
    let (code, output) = directory.check(&["."]);
    assert_eq!(code, Some(1));
    for place in
        ["Cargo.toml:4:1:", "a/Cargo.toml:1:1:", "b/Cargo.toml:2:1:", "start.S:1:1:", "start.c:1:1:", "lib.rs:1:19:"]
    {
        assert!(output.contains(&format!("{place} this is not Rust")), "{place} in {output}");
    }
    assert!(output.ends_with("1 files, 6 findings\n"), "{output}");
}

#[test]
fn the_manifest_of_the_workspace_is_read() {
    let directory = Directory::new("workspace", &[
        ("Cargo.toml", "[workspace.dependencies]\nfoo = { package = \"cc\", version = \"1\" }\n"),
        ("a/Cargo.toml", "[build-dependencies]\nfoo.workspace = true\n"),
        ("a/src/lib.rs", ""),
        ("b/src/lib.rs", ""),
    ]);
    let (code, output) = directory.check(&["a", "b"]);
    assert_eq!(code, Some(1));
    assert!(output.contains("Cargo.toml:2:1: this is not Rust"), "{output}");
    assert!(output.ends_with("2 files, 1 findings\n"), "once: {output}");
}
