//! Changes of the external flash, whose end its interface tells by an
//! interrupt.
#![expect(unsafe_code, reason = "the interrupt has to be enabled")]

use ecam_pictures::sector::{Content, Sector};
use ecam452_display_chip::flash::{Flash, PAGE, rest};
use embassy_stm32::{interrupt, interrupt::InterruptExt as _};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, with_timeout};

/// Longest time to erase a sector.
const ERASE_LIMIT: Duration = Duration::from_millis(500);

/// Longest time to write a page.
const PAGE_LIMIT: Duration = Duration::from_millis(5);

/// End of a change.
static ENDED: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Handle the end of a change.
#[interrupt]
fn OCTOSPI1() {
    rest();
    ENDED.signal(());
}

/// Erase a sector.
pub async fn erase(flash: &mut Flash, sector: Sector) -> Option<()> {
    flash.erase(sector.address())?;
    settle(flash, ERASE_LIMIT).await
}

/// Wait for the end of a change.
async fn settle(flash: &mut Flash, limit: Duration) -> Option<()> {
    ENDED.reset();
    // SAFETY: the handler only ends the watch and sets a signal.
    unsafe { interrupt::OCTOSPI1.enable() }
    flash.watch()?;
    let has_ended = with_timeout(limit, ENDED.wait()).await.is_ok();
    if !has_ended {
        flash.give_up();
    }
    has_ended.then_some(())
}

/// Write an erased sector.
pub async fn write(flash: &mut Flash, sector: Sector, content: &Content) -> Option<()> {
    for (place, page) in (sector.address()..).step_by(PAGE).zip(content.as_chunks::<PAGE>().0) {
        flash.write(place, page)?;
        settle(flash, PAGE_LIMIT).await?;
    }
    Some(())
}
