//! Functions that the page calls. Numbers that it does not know do nothing.

#![expect(unsafe_code, reason = "the page finds the functions by their names")]

use crate::{checksum::Table, file, stage::Stage};
use core::{cell::RefCell, mem::take};
use ecam_messages::setting::Language;
use ecam_model::observation::Accessory;
use ecam_pictures::album::Album;
use ecam_screen::{action::Key, input::touch::Event};
use ecam_simulator::play::Deed;
use ecam_talk::request::Clock;

/// What the page uses.
#[derive(Debug, Default)]
struct State {
    /// Pictures.
    album: Option<&'static Album<'static>>,
    /// File with the pictures, until they are open.
    file:  Vec<u8>,
    /// Display with its machine, `None` before its start.
    stage: Option<Stage>,
}

thread_local! {
    /// State of the page, which has one thread.
    static STATE: RefCell<State> = RefCell::default();
}

/// Do something with the display, and get the default before its start.
fn with<T>(work: impl FnOnce(&mut Stage) -> T) -> T
where
    T: Default,
{
    STATE.with_borrow_mut(|own| own.stage.as_mut().map(work)).unwrap_or_default()
}

/// Do something at the machine.
#[unsafe(no_mangle)]
pub extern "C" fn act(number: u32) {
    let deed = match number {
        0 => Deed::PressPower,
        1 => Deed::TakeTank,
        2 => Deed::PutTank,
        3 => Deed::FillTank,
        4 => Deed::TakeContainer,
        5 => Deed::PutContainer,
        6 => Deed::EmptyHopper,
        7 => Deed::FillHopper,
        8 => Deed::Fit(Accessory::None),
        9 => Deed::Fit(Accessory::Spout),
        10 => Deed::Fit(Accessory::HotMilk),
        11 => Deed::Fit(Accessory::ColdMilk),
        12 => Deed::Fit(Accessory::HotMilkCleaning),
        13 => Deed::Fit(Accessory::ColdMilkCleaning),
        14 => Deed::EmptyTank,
        _ => return,
    };
    with(|stage| stage.play().act(deed));
}

/// Draw the next picture, and get whether it is another one.
#[unsafe(no_mangle)]
pub extern "C" fn draw() -> bool { with(Stage::draw) }

/// Put the finger to a place, or move it there.
#[unsafe(no_mangle)]
pub extern "C" fn finger(x: u32, y: u32) { with(|stage| stage.touch(Event::Finger([x, y].map(u32::saturating_cast)))); }

/// Whether the machine is on.
#[unsafe(no_mangle)]
pub extern "C" fn is_on() -> bool { with(|stage| stage.is_on()) }

/// Whether the last tone is soft.
#[unsafe(no_mangle)]
pub extern "C" fn is_soft() -> bool { with(|stage| stage.is_soft()) }

/// Touch a key beside the display: to go, cold, hot or favourites.
#[unsafe(no_mangle)]
pub extern "C" fn key(number: u32) {
    if let Some(key) = [Key::ToGo, Key::Cold, Key::Hot, Key::Favourites].get(number.saturating_cast::<usize>()) {
        with(|stage| stage.touch(Event::Key(*key)));
    }
}

/// Get the brightness in percent.
#[unsafe(no_mangle)]
pub extern "C" fn light() -> u32 { with(|stage| stage.light().into()) }

/// Take the tone that is due, and get the number of its notes.
#[unsafe(no_mangle)]
pub extern "C" fn listen() -> u32 { with(|stage| stage.listen().saturating_cast()) }

/// Get the key beside the display whose light is on, 4 for none.
#[unsafe(no_mangle)]
pub extern "C" fn lit() -> u32 {
    match with(|stage| stage.lit()) {
        Some(Key::ToGo) => 0,
        Some(Key::Cold) => 1,
        Some(Key::Hot) => 2,
        Some(Key::Favourites) => 3,
        None => 4,
    }
}

/// Forget the finger.
#[unsafe(no_mangle)]
pub extern "C" fn lose() { with(|stage| stage.touch(Event::Lost)); }

/// Get a note of the last tone: its frequency in Hz in the high half, and its
/// time in ms.
#[unsafe(no_mangle)]
pub extern "C" fn note(number: u32) -> u32 {
    let (hertz, millis) = with(|stage| stage.note(number.saturating_cast()));
    u32::from(hertz).wrapping_shl(16) | u32::from(millis)
}

/// Open the pictures of the file, and get whether they are whole.
#[unsafe(no_mangle)]
pub extern "C" fn open() -> bool {
    STATE.with_borrow_mut(|own| {
        let packed = take(&mut own.file);
        let mut table = Table::new();
        // The pictures stay as long as the page.
        own.album = file::unpack(&packed, &mut table)
            .and_then(|flash| Album::open(flash.leak(), Box::leak(Box::new(table))))
            .map(|album| &*Box::leak(Box::new(album)));
        own.album.is_some()
    })
}

/// Get the place of the points: red, green, blue and 255 from the left to the
/// right, row by row.
#[unsafe(no_mangle)]
pub extern "C" fn points() -> usize { with(|stage| stage.points().as_ptr().addr()) }

/// Take the finger away.
#[unsafe(no_mangle)]
pub extern "C" fn release() { with(|stage| stage.touch(Event::Gone)); }

/// Get the place of `length` bytes for the file with the pictures.
#[unsafe(no_mangle)]
pub extern "C" fn room(length: usize) -> usize {
    STATE.with_borrow_mut(|own| {
        own.file = vec![0; length];
        own.file.as_mut_ptr().addr()
    })
}

/// Let `millis` pass, in which the machine does `pace` times as much.
#[unsafe(no_mangle)]
pub extern "C" fn run(millis: u32, pace: u32) { with(|stage| stage.run(millis, pace)); }

/// Tell the home date and time. Monday is the weekday 0.
#[unsafe(no_mangle)]
pub extern "C" fn set_clock(minutes: u32, weekday: u32, day: u32, month: u32) {
    with(|stage| stage.play().set_clock(clock(minutes, weekday, day, month)));
}

/// Start the display and the machine anew, in German for 0 and else in
/// English.
#[unsafe(no_mangle)]
pub extern "C" fn start(language: u32, minutes: u32, weekday: u32, day: u32, month: u32) {
    let spoken = if language == 0 { Language::German } else { Language::English };
    let time = clock(minutes, weekday, day, month);
    STATE.with_borrow_mut(|own| own.stage = Some(Stage::new(own.album, spoken, time)));
}

/// Get the water in the tank in ml.
#[unsafe(no_mangle)]
pub extern "C" fn water() -> u32 { with(|stage| stage.play().water().into()) }

/// Get date and time.
const fn clock(minutes: u32, weekday: u32, day: u32, month: u32) -> Clock {
    Clock {
        day:     day.saturating_cast(),
        minutes: minutes.saturating_cast(),
        month:   month.saturating_cast(),
        weekday: weekday.saturating_cast(),
    }
}
