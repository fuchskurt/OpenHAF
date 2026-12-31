//! Writes notes and settings into the flash.
//!
//! An erase stops the core. It follows only a note of a resting desk: the
//! motors stay off until a later note is stored.

use crate::{
    channels::port::{Reader, Writer},
    storage::{Memory, Store, journal::Failure},
};
use deskshift_control::desk::{Experience, Note};
use deskshift_model::{checksum::Checksum, settings::Settings};
use embassy_futures::select::{Either3, select3};
use embedded_storage_async::nor_flash::NorFlash;

/// Attempts to write a record.
const TRIES: u8 = 3;

/// Channels of the task.
#[derive(Debug)]
pub struct Ports {
    /// What the desk has learned.
    pub experience: Reader<Experience>,
    /// Notes of the desk.
    pub note:       Reader<Note>,
    /// Settings.
    pub settings:   Reader<Settings>,
    /// Number of the note that the flash holds.
    pub stored:     Writer<u32>,
}

/// Record and what is still to be written.
#[derive(Debug)]
struct Keeper<F, C> {
    /// Whether the motors are off.
    is_resting: bool,
    /// Whether the last record cannot be marked, so that a new one has to
    /// follow.
    is_worn:    bool,
    /// What the flash holds.
    kept:       Memory,
    /// Flash.
    store:      Store<F, C>,
    /// What it has to hold.
    wanted:     Memory,
}

impl<F, C> Keeper<F, C>
where
    F: NorFlash,
    C: Checksum,
{
    /// Take a `note` of the desk, and write all that is new.
    async fn note(&mut self, note: Note) -> Result<(), Failure> {
        self.is_resting = note.is_resting;
        self.wanted.note = note;
        self.write().await
    }

    /// Write what is new. While the motors may be on, the flash only forgets
    /// the position, and nothing is erased.
    async fn write(&mut self) -> Result<(), Failure> {
        if !self.is_resting {
            let done = self.store.unsettle().await;
            if done.is_ok() {
                self.kept.note.place = None;
            }
            self.is_worn |= done.is_err();
            return done;
        }
        let (wanted, kept) = (&self.wanted, &self.kept);
        let is_noted = kept.note.place == wanted.note.place
            && kept.note.lifetime == wanted.note.lifetime
            && kept.note.recent == wanted.note.recent;
        if self.is_worn || !is_noted || kept.experience != wanted.experience || kept.settings != wanted.settings {
            self.store.prepare().await?;
            self.store.write(&self.wanted).await?;
            self.kept = self.wanted;
            self.is_worn = false;
        }
        // The next record finds room without an erase.
        self.store.prepare().await
    }
}

/// Write each change.
#[inline]
pub async fn run<F, C>(store: Store<F, C>, ports: Ports) -> !
where
    F: NorFlash,
    C: Checksum,
{
    let Ports { mut experience, mut note, mut settings, stored } = ports;
    let known = store.memory();
    let mut keeper = Keeper { is_resting: true, is_worn: false, kept: known, store, wanted: known };
    loop {
        let mut number = None;
        match select3(note.changed(), settings.changed(), experience.changed()).await {
            Either3::First(next) => {
                // What came with the note is stored with it.
                keeper.wanted.settings = settings.fresh().unwrap_or(keeper.wanted.settings);
                keeper.wanted.experience = experience.fresh().unwrap_or(keeper.wanted.experience);
                for _ in 0..TRIES {
                    // Without its number the motors stay off.
                    if keeper.note(next).await.is_ok() {
                        number = Some(next.number);
                        break;
                    }
                }
            },
            Either3::Second(next) => keeper.wanted.settings = next,
            Either3::Third(next) => keeper.wanted.experience = next,
        }
        if let Some(done) = number {
            // The chip may reset from here on.
            stored.set(done);
        } else {
            for _ in 0..TRIES {
                if keeper.write().await.is_ok() {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Keeper;
    use crate::{
        storage::{Layout, Memory, Store},
        test_support::{Memory as Chip, PAGE},
    };
    use deskshift_control::{
        desk::{Experience, Note},
        obstacle::start::{Extent, Habit},
    };
    use deskshift_model::{
        checksum::Software,
        legs::Legs,
        settings::{Lock, Settings},
        units::{Duty, Level, Speed, Steps},
    };
    use embassy_futures::block_on;

    /// Layout of the tests.
    const LAYOUT: Layout = Layout { offset: PAGE, page: PAGE, pages: 2 };

    /// Open the records in `flash`.
    fn open(flash: Chip) -> Keeper<Chip, Software> {
        let store = block_on(Store::open(flash, Software::default(), LAYOUT));
        let known = store.memory();
        Keeper { is_resting: true, is_worn: false, kept: known, store, wanted: known }
    }

    #[test]
    fn all_outlasts_a_reset() {
        let mut keeper = open(Chip::new(6));
        assert_eq!(keeper.kept, Memory::default(), "an empty flash");
        let mut number = 0_u32;
        for round in 1_u16..200 {
            let habit = Habit {
                cruise: Speed::new(600),
                push:   Legs::both(Duty::new(round)),
                rest:   Legs::both(Level::new(2_600)),
                seen:   Legs::both(Extent { current: round.into(), ..Extent::default() }),
            };
            let reached = Some(Legs::both(Steps::new(round.into())));
            for (place, is_resting) in [(None, false), (reached, true)] {
                number = number.strict_add(1);
                if is_resting {
                    keeper.wanted.experience = Experience { habits: [None, Some(habit)], ..Experience::default() };
                }
                let erased = keeper.store.erased();
                let note = Note { is_resting, number, place, ..Note::default() };
                assert_eq!(block_on(keeper.note(note)), Ok(()), "note {number}");
                assert!(is_resting || keeper.store.erased() == erased, "no erase before a movement");
                let found = open(keeper.store.flash()).kept;
                assert_eq!(found.note.place, place, "after a reset behind note {number}");
                assert_eq!(found.experience, keeper.wanted.experience, "and what is learned");
                assert_eq!(found.note.lifetime, note.lifetime, "and the counts");
            }
        }
    }

    #[test]
    fn a_record_that_cannot_be_marked_is_replaced() {
        let mut keeper = open(Chip::new(6));
        let place = Some(Legs::both(Steps::new(700)));
        let rest = |number| Note { is_resting: true, number, place, ..Note::default() };
        assert_eq!(block_on(keeper.note(rest(1))), Ok(()), "at rest");
        // The mark of the first record is not blank any more.
        let mut flash = keeper.store.flash();
        let mark = usize::try_from(PAGE).unwrap_or(0).strict_mul(2).strict_add(136);
        flash.bytes.iter_mut().skip(mark).take(1).for_each(|byte| *byte = 0x7F);
        keeper = open(flash);
        assert_eq!(keeper.kept.note.place, None, "it counts as marked");
        assert_eq!(block_on(keeper.note(rest(2))), Ok(()), "a new record");
        assert_eq!(open(keeper.store.flash()).kept.note.place, place, "with the position");
        keeper.is_worn = true;
        assert_eq!(block_on(keeper.note(rest(3))), Ok(()), "another one for the same values");
        assert!(!keeper.is_worn, "it can be marked");
        assert_eq!(block_on(keeper.note(Note { number: 4, ..Note::default() })), Ok(()), "a movement");
        assert_eq!(open(keeper.store.flash()).kept.note.place, None, "it is marked");
    }

    #[test]
    fn settings_wait_for_a_resting_desk() {
        let mut keeper = open(Chip::new(6));
        assert_eq!(block_on(keeper.note(Note { number: 1, ..Note::default() })), Ok(()), "a movement");
        keeper.wanted.settings.lock = Lock::Locked;
        assert_eq!(block_on(keeper.write()), Ok(()), "not now");
        assert_eq!(open(keeper.store.flash()).kept.settings.lock, Lock::Open, "the old ones");
        let rest = Note { is_resting: true, number: 2, ..Note::default() };
        assert_eq!(block_on(keeper.note(rest)), Ok(()), "at rest");
        assert_eq!(open(keeper.store.flash()).kept.settings.lock, Lock::Locked, "the new ones");
        keeper.wanted.settings = Settings::default();
        assert_eq!(block_on(keeper.write()), Ok(()), "also without a movement");
        assert_eq!(open(keeper.store.flash()).kept.settings, Settings::default(), "at once");
    }
}
