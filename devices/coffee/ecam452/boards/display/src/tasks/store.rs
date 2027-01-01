//! Writes the sectors of the pictures, and reads their check values.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{board::flash, wires::Wires};
use ecam_display::checksum::START;
use ecam_pictures::sector::{Content, LENGTH, Sector};
use ecam_screen::client::Vitals;
use ecam_talk::{
    answer::Outcome,
    desk::{Job, Parcel},
};
use ecam452_display_chip::{checksum::Checker, flash::Flash};
use embassy_futures::yield_now;

/// Words of a sector.
const WORDS: usize = LENGTH.strict_div(4);

/// Times that a sector is written until the flash has failed.
const TRIES: u8 = 2;

/// Write a sector and read it back.
async fn write(own: &mut Flash, parcel: Parcel, content: &Content, checker: &mut Checker) -> Option<()> {
    for _ in 0..TRIES {
        flash::erase(own, parcel.sector).await?;
        flash::write(own, parcel.sector, content).await?;
        if own.sum(parcel.sector.address(), WORDS, START, checker)? == parcel.sum {
            return Some(());
        }
    }
    None
}

/// Do the work of the desk.
#[embassy_executor::task]
pub async fn run(content: &'static mut Content, mut checker: Checker, wires: &'static Wires) -> ! {
    let mut has_index = true;
    loop {
        let next = wires.desk.borrow().next();
        match next {
            None => wires.work.wait().await,
            Some(Job::Sum(sector)) => {
                let value = wires.shelf.lock().await.sum(sector, &mut checker);
                wires.desk.borrow_mut().sum(sector, value);
            },
            Some(Job::Store(parcel)) => {
                let outcome = if wires.desk.borrow().unpack(parcel, content, &mut checker) {
                    wires.vitals.update(|own| Vitals { pictures: None, ..own });
                    let done = match wires.shelf.lock().await.change() {
                        Some(own) => store(own, parcel, content, &mut checker, &mut has_index).await,
                        None => None,
                    };
                    done.map_or(Outcome::Flash, |()| Outcome::Done)
                } else {
                    Outcome::Refused
                };
                wires.desk.borrow_mut().end(outcome);
            },
        }
        yield_now().await;
    }
}

/// Write a sector that has another content. The first one is erased before, as
/// the index is not whole any more. `None` if the flash fails.
async fn store(
    own: &mut Flash,
    parcel: Parcel,
    content: &Content,
    checker: &mut Checker,
    has_index: &mut bool,
) -> Option<()> {
    if own.sum(parcel.sector.address(), WORDS, START, checker)? == parcel.sum {
        return Some(());
    }
    if parcel.sector == Sector::FIRST {
        *has_index = true;
    } else if *has_index {
        flash::erase(own, Sector::FIRST).await?;
        *has_index = false;
    } else {
        // The index is gone already.
    }
    write(own, parcel, content, checker).await
}
