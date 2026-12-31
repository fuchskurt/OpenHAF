use super::{Failure, Journal};
use crate::test_support::{Memory, PAGE};
use deskshift_model::checksum::Software;
use embassy_futures::block_on;

/// Offset of the journal.
const OFFSET: u32 = PAGE;

/// Records of a page.
const ROOM: u32 = 85;

/// Get the number in the newest record.
fn number(journal: &Journal<16>) -> Option<u32> {
    journal.newest().and_then(|content| content.first_chunk()).map(|bytes| u32::from_le_bytes(*bytes))
}

/// Write `value` as the firmware does at rest.
async fn save(journal: &mut Journal<16>, flash: &mut Memory, value: u32) -> Result<(), Failure> {
    journal.prepare(flash).await?;
    journal.append(flash, &mut Software::default(), &value.to_le_bytes()).await
}

#[test]
fn an_empty_flash_has_no_record() {
    let mut flash = Memory::new(4);
    let mut journal = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
    assert_eq!((number(&journal), journal.has_room()), (None, true), "nothing, but room");
    assert_eq!(block_on(save(&mut journal, &mut flash, 1)), Ok(()), "a blank page");
    assert_eq!(flash.erased, 0, "needs no erase");
}

#[test]
fn pages_of_another_firmware_are_erased_first() {
    let mut flash = Memory::new(4);
    flash.bytes.fill(0xAA);
    let mut journal = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
    assert_eq!((number(&journal), journal.has_room()), (None, false), "no record");
    assert_eq!(block_on(journal.append(&mut flash, &mut Software::default(), &[1])), Err(Failure::Full), "no room");
    assert_eq!(block_on(save(&mut journal, &mut flash, 1)), Ok(()), "after an erase");
}

#[test]
fn the_newest_record_is_found_again() {
    let mut flash = Memory::new(4);
    let mut journal = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
    for value in 0..ROOM.strict_mul(5) {
        assert_eq!(block_on(save(&mut journal, &mut flash, value)), Ok(()), "record {value}");
        let found = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
        assert_eq!(found, journal, "after a reset behind record {value}");
        assert_eq!(number(&found), Some(value), "the last one");
    }
    assert_eq!(flash.erased, 4, "one erase for each further page of records");
    let is_untouched =
        |page: usize| flash.bytes.chunks(0x800).nth(page).is_some_and(|all| all.iter().all(|&byte| byte == 0xFF));
    assert!(is_untouched(0) && is_untouched(3), "the pages around it");
}

#[test]
fn a_lost_supply_keeps_the_old_or_the_new_record() {
    for fuel in 0..700 {
        let mut flash = Memory::new(4);
        flash.fuel = Some(fuel);
        let mut journal = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
        let mut last = None;
        while block_on(save(&mut journal, &mut flash, last.map_or(0, |value: u32| value.strict_add(1)))).is_ok() {
            last = Some(last.map_or(0, |value| value.strict_add(1)));
        }
        flash.fuel = None;
        let mut found = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
        assert_eq!(number(&found), last, "after {fuel} changes");
        assert_eq!(block_on(save(&mut found, &mut flash, 9_999)), Ok(()), "and it goes on");
        let again = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
        assert_eq!(number(&again), Some(9_999), "after {fuel} changes and a new record");
    }
}

#[test]
fn a_mark_outlasts_a_lost_supply() {
    let mut flash = Memory::new(4);
    let mut journal = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
    assert_eq!(block_on(journal.mark(&mut flash)), Ok(()), "nothing to mark");
    for value in 0..ROOM.strict_mul(3) {
        assert_eq!(block_on(save(&mut journal, &mut flash, value)), Ok(()), "record {value}");
        assert!(!journal.is_marked(), "a new record has no mark");
        flash.fuel = Some(0);
        assert_eq!(block_on(journal.mark(&mut flash)), Err(Failure::Flash), "the motors may not start");
        flash.fuel = None;
        for _ in 0_u8..2 {
            assert_eq!(block_on(journal.mark(&mut flash)), Ok(()), "once or twice");
        }
        let found = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 2));
        assert_eq!((found.is_marked(), number(&found)), (true, Some(value)), "after a reset");
        assert_eq!(found, journal, "the same place");
    }
}

#[test]
fn a_worn_page_is_left_out() {
    let mut flash = Memory::new(6);
    flash.worn = Some(2);
    let mut journal = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 4));
    let mut failed = 0_u32;
    for value in 0..ROOM.strict_mul(9) {
        let is_written = (0_u8..3).any(|_| block_on(save(&mut journal, &mut flash, value)).is_ok());
        assert!(is_written, "record {value}");
        failed = failed.strict_add(u32::from(number(&journal) != Some(value)));
        let mut found = block_on(Journal::<16>::open(&mut flash, &mut Software::default(), OFFSET, PAGE, 4));
        assert_eq!(number(&found), Some(value), "after a reset behind record {value}");
        if value.is_multiple_of(50) {
            assert!((0_u8..3).any(|_| block_on(found.prepare(&mut flash)).is_ok()), "it goes on behind {value}");
        }
    }
    assert_eq!(failed, 0, "each is the newest");
}
