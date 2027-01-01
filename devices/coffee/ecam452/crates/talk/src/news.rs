//! Versions and updates of the three boards and of the pictures.

/// Bytes of an entry.
const ENTRY: usize = 8;

/// State of an update.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stage {
    /// It begins now. The board may be silent until its end.
    Announced,
    /// It is done.
    Done,
    /// It has failed. What ran before, or the loader, runs.
    Failed,
    /// There is none.
    #[default]
    None,
    /// It runs, with its progress in percent.
    Running(u8),
    /// A newer version waits. The user starts it in Home Assistant.
    Waiting,
}

/// Version and update of a board or of the pictures.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Item {
    /// Version that the radio module has or finds, `None` without one.
    pub offered: Option<[u8; 3]>,
    /// Version that runs, `None` if it is not known.
    pub running: Option<[u8; 3]>,
    /// State of the update.
    pub stage:   Stage,
}

impl Item {
    /// Read an entry, `None` if it is invalid.
    fn from_bytes([stage, percent, r0, r1, r2, o0, o1, o2]: [u8; ENTRY]) -> Option<Self> {
        let version = |bytes: [u8; 3]| (bytes != [0; 3]).then_some(bytes);
        Some(Self {
            offered: version([o0, o1, o2]),
            running: version([r0, r1, r2]),
            stage:   match stage {
                0 => Stage::None,
                1 => Stage::Waiting,
                2 => Stage::Announced,
                3 => Stage::Running(Some(percent).filter(|&own| own <= 100)?),
                4 => Stage::Done,
                5 => Stage::Failed,
                _ => return None,
            },
        })
    }
}

/// Versions and updates of all.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct News {
    /// Display board.
    pub display:  Item,
    /// Radio module.
    pub module:   Item,
    /// Pictures.
    pub pictures: Item,
    /// Power board.
    pub power:    Item,
}

impl News {
    /// Read the entries, `None` if one is invalid.
    pub(crate) fn read(content: &[u8]) -> Option<Self> {
        let (entries, rest) = content.as_chunks::<ENTRY>();
        let &[module, power, display, pictures] = entries.as_array().filter(|_| rest.is_empty())?;
        Some(Self {
            display:  Item::from_bytes(display)?,
            module:   Item::from_bytes(module)?,
            pictures: Item::from_bytes(pictures)?,
            power:    Item::from_bytes(power)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Item, News, Stage};

    #[test]
    fn each_board_has_an_entry() {
        let mut content = [0; 32];
        for (into, from) in content.iter_mut().zip([3, 42, 1, 2, 3, 1, 3, 0, 5]) {
            *into = from;
        }
        let module = Item { offered: Some([1, 3, 0]), running: Some([1, 2, 3]), stage: Stage::Running(42) };
        let power = Item { stage: Stage::Failed, ..Item::default() };
        assert_eq!(News::read(&content), Some(News { module, power, ..News::default() }), "all four");
        assert_eq!(News::read(&[0; 31]), None, "too short");
        for (place, wrong) in [(0, 6), (1, 101)] {
            let mut other = content;
            other.iter_mut().skip(place).take(1).for_each(|byte| *byte = wrong);
            assert_eq!(News::read(&other), None, "byte {place}");
        }
    }
}
