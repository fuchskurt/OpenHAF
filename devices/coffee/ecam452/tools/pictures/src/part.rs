//! Finished parts of the pictures, as the scripts in `pictures` leave them.

use core::{error::Error, str::FromStr as _};
use ecam_pictures::{
    index::Format,
    names::{DRINKS, FILMS, FONTS, KEYS, SIGNS, SYMBOLS, TABLES},
    part::{Family, Part, Size},
};
use png::{ColorType, Decoder, Transformations};
use std::{fs, io::Cursor, path::Path};

/// All families that have files.
const GROUPS: [Group; 7] = [
    (Family::Drink, "drinks", &DRINKS),
    (Family::Film, "films", &FILMS),
    (Family::Font, "fonts", &FONTS),
    (Family::Key, "keys", &KEYS),
    (Family::Sign, "signs", &SIGNS),
    (Family::Symbol, "symbols", &SYMBOLS),
    (Family::Table, "tables", &TABLES),
];

/// Sizes of a drink with the ends of their names.
const SIZES: [(Size, &str); 4] =
    [(Size::Large, "-large"), (Size::Middle, "-middle"), (Size::Small, "-small"), (Size::Tile, "-tile")];

/// Family with its folder and the names of its parts.
type Group = (Family, &'static str, &'static [&'static str]);

/// Part with its bytes as the flash has them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Source {
    /// Bytes.
    pub bytes:   Vec<u8>,
    /// Colours of its table.
    pub colours: u16,
    /// Pictures of a loop.
    pub count:   u16,
    /// Format.
    pub format:  Format,
    /// Number.
    pub part:    Part,
    /// Distance from the left and from the top of the display.
    pub place:   [i16; 2],
    /// Width and height.
    pub size:    [u16; 2],
}

impl Source {
    /// Create a part that is no picture.
    pub const fn plain(part: Part, format: Format, bytes: Vec<u8>) -> Self {
        Self { bytes, colours: 0, count: 0, format, part, place: [0; 2], size: [0; 2] }
    }
}

/// Read all parts in `folder`, and get the names of those that are missing.
pub fn all(folder: &Path) -> Result<(Vec<Source>, Vec<String>), Box<dyn Error>> {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for (family, title, names) in GROUPS {
        for name in names {
            let files: Vec<_> = if family == Family::Drink {
                SIZES.iter().map(|&(size, end)| (Part::drink(name, size), format!("{title}/{name}{end}.png"))).collect()
            } else {
                let end = if matches!(family, Family::Font | Family::Table) { "bin" } else { "png" };
                vec![(Part::named(family, name), format!("{title}/{name}.{end}"))]
            };
            for (number, file) in files {
                let part = number.ok_or("a name without a number")?;
                let path = folder.join(&file);
                if path.exists() {
                    let bytes = fs::read(path)?;
                    found.push(read(family, part, bytes).map_err(|error| format!("{file}: {error}"))?);
                } else {
                    missing.push(file);
                }
            }
        }
    }
    Ok((found, missing))
}

/// Get a part from the bytes of its file.
fn read(family: Family, part: Part, bytes: Vec<u8>) -> Result<Source, Box<dyn Error>> {
    match family {
        Family::Font => Ok(Source::plain(part, Format::Font, bytes)),
        Family::Table => Ok(Source::plain(part, Format::Table, bytes)),
        Family::Drink | Family::Film | Family::Key | Family::Program | Family::Sign | Family::Symbol => {
            picture(part, &bytes)
        },
    }
}

/// Read a picture with its kind, its count and its place.
pub fn picture(part: Part, bytes: &[u8]) -> Result<Source, Box<dyn Error>> {
    let mut decoder = Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(Transformations::IDENTITY);
    let mut reader = decoder.read_info()?;
    let mut points = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let frame = reader.next_frame(&mut points)?;
    let info = reader.info();
    let text = info.uncompressed_latin1_text.iter().find(|own| own.keyword == "part").ok_or("the text is missing")?;
    let words: Vec<&str> = text.text.split(' ').collect();
    let &[kind, pictures, x, y] = words.as_array().ok_or("the text needs four words")?;
    let (format, colour) = match kind {
        "colours" => (Format::Colours, ColorType::Indexed),
        "depth" => (Format::Depth, ColorType::Grayscale),
        "haze" => (Format::Haze, ColorType::Grayscale),
        "mask" => (Format::Mask, ColorType::Grayscale),
        _ => return Err("the kind is unknown".into()),
    };
    if (frame.color_type, frame.bit_depth) != (colour, png::BitDepth::Eight) {
        return Err("the points do not fit to the kind".into());
    }
    let count = u16::from_str(pictures)?;
    let height = frame.height.checked_div(count.into()).ok_or("no picture")?;
    // nonzero: the division before it has refused 0.
    if !frame.height.is_multiple_of(count.into()) {
        return Err("the pictures have no whole height".into());
    }
    let mut own = Vec::new();
    let mut colours = 0;
    if format == Format::Colours {
        let palette = info.palette.as_ref().ok_or("the colours are missing")?;
        let alpha = info.trns.as_ref().ok_or("the alpha is missing")?;
        let (table, _) = palette.as_chunks::<3>();
        for (&[red, green, blue], own_alpha) in table.iter().zip(alpha.iter().copied().chain([u8::MAX; 256])) {
            own.extend([blue, green, red, own_alpha]);
        }
        colours = u16::try_from(table.len())?;
        if points.iter().any(|&point| u16::from(point) >= colours) {
            return Err("a point has no colour".into());
        }
    }
    let width = usize::try_from(frame.width)?;
    let length = width.checked_mul(height.try_into()?).filter(|&all| all > 0).ok_or("no points")?;
    // nonzero: no points are refused above.
    for one in points.chunks_exact(length) {
        turn(one, width, format, &mut own);
    }
    let place = [i16::from_str(x)?, i16::from_str(y)?];
    Ok(Source { bytes: own, colours, count, format, part, place, size: [frame.width.try_into()?, height.try_into()?] })
}

/// Add a picture column by column, the rightmost one first, each from the top
/// down. A mask has two points in a byte, the first one in the low bits.
fn turn(points: &[u8], width: usize, format: Format, into: &mut Vec<u8>) {
    for x in (0..width).rev() {
        // nonzero: without a width there is no column.
        let column = points.iter().skip(x).step_by(width).copied();
        if format == Format::Mask {
            let coverage: Vec<u8> = column.map(|point| point.wrapping_shr(4)).collect();
            let (pairs, rest) = coverage.as_chunks::<2>();
            into.extend(pairs.iter().map(|&[low, high]| low | high.wrapping_shl(4)).chain(rest.iter().copied()));
        } else {
            into.extend(column);
        }
    }
}
