//! Page with the display and a simulated machine, one file for a browser.

use crate::programs::{Folder, root};
use core::error::Error;
use std::{env, fs, path::Path};

/// Page in the folder of the device.
const PAGE: &str = "boards/browser/page.html";

/// Licences of the fonts in the pictures and in the program.
const FONTS: [&str; 2] = ["pictures/parts/fonts/LICENSE", "crates/screen/font/LICENSE"];

/// Place of the licences in the page, a comment.
const LICENCES: &str = "{{licences}}";

/// End of a comment in the page.
const END: &str = "-->";

/// Place of the program in the page.
const PROGRAM: &str = "{{program}}";

/// Place of the pictures in the page.
const PICTURES: &str = "{{pictures}}";

/// Begin of a file with pictures.
const MAGIC: [u8; 4] = *b"ECPU";

/// Characters of base64.
const CHARACTERS: [u8; 64] = *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Get `bytes` as base64.
pub fn base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3).saturating_mul(4));
    for three in bytes.chunks(3) {
        let whole = (0..3)
            .fold(0, |sum: u32, place| sum.wrapping_shl(8) | u32::from(three.get(place).copied().unwrap_or_default()));
        for (place, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let number = (whole.wrapping_shr(shift) & 0x3F).try_into().unwrap_or(0_usize);
            let character = CHARACTERS.get(number).copied().filter(|_| place <= three.len());
            text.push(character.map_or('=', char::from));
        }
    }
    text
}

/// Check that the `program` does not tell the `home` of the user that builds
/// it, as everybody can read the page.
pub fn check_paths(program: &[u8], home: &str) -> Result<(), Box<dyn Error>> {
    let sought = home.as_bytes();
    // The folder of all folders is in each path.
    // nonzero: the length is checked first.
    if sought.len() > 1 && program.windows(sought.len()).any(|own| own == sought) {
        return Err(format!("the program for the browser has the folder {home}").into());
    }
    Ok(())
}

/// Put the `licences`, `program` and `pictures` into the `page`.
pub fn fill(page: &str, licences: &str, program: &[u8], pictures: &[u8]) -> Result<String, Box<dyn Error>> {
    if !pictures.starts_with(&MAGIC) {
        return Err("this is no file with pictures".into());
    }
    if licences.contains(END) {
        return Err("the licences end their comment".into());
    }
    let (head, body) = page.split_once(LICENCES).ok_or("the page has no place for the licences")?;
    let (begin, rest) = body.split_once(PROGRAM).ok_or("the page has no place for the program")?;
    let (middle, end) = rest.split_once(PICTURES).ok_or("the page has no place for the pictures")?;
    Ok([head, licences, begin, &base64(program), middle, &base64(pictures), end].concat())
}

/// Build the program, and write the page with it and the `pictures`.
pub fn write(path: &Path, pictures: &Path) -> Result<String, Box<dyn Error>> {
    let root = root()?;
    let packed = fs::read(pictures)?;
    let folder = Folder::new(&root)?;
    let program = folder.compile(&root, ["browser", "ecam452_browser.wasm"], &[])?;
    if let Some(home) = env::home_dir() {
        check_paths(&program, &home.to_string_lossy())?;
    }
    let licences =
        FONTS.iter().map(|file| fs::read_to_string(root.join(file))).collect::<Result<Vec<_>, _>>()?.join("\n");
    let page = fill(&fs::read_to_string(root.join(PAGE))?, &licences, &program, &packed)?;
    fs::write(path, &page)?;
    Ok(format!("program {} bytes, page {} bytes\n{}: for a browser", program.len(), page.len(), path.display()))
}
