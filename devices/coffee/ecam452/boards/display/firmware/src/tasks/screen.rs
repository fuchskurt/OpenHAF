//! Pages of the display.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

#[cfg_attr(feature = "surface", path = "screen/rich.rs")]
#[cfg_attr(not(feature = "surface"), path = "screen/plain.rs")]
mod stage;

use crate::{
    board::{
        painter::Painter,
        panel::{Lines, Registers},
    },
    tasks::screen::stage::Stage,
    wires::{Glow, Wires, count, now},
};
use core::sync::atomic::Ordering;
use ecam_screen::{draw::scene::Scene, input::touch::Event, screen::Screen};
use embassy_futures::select::{Either3, select3};
use embassy_time::{Duration, Timer};
use static_cell::StaticCell;

/// Time without news after which the page is made anew, as it can depend on the
/// time.
const QUIET: Duration = Duration::from_millis(500);

/// The same while a finger touches the display.
const HELD: Duration = Duration::from_millis(50);

/// Drawing of the display and the one that is made.
static SCENES: [StaticCell<Scene>; 2] = [const { StaticCell::new() }; 2];

const _: () = assert!(size_of::<Scene>() <= 0x6800, "the stack has room to make a drawing");

/// Parts of the board for the pages.
pub struct Parts {
    /// Lines of the LTDC.
    pub lines:     Lines,
    /// Painter.
    pub painter:   Painter,
    /// Registers of the display.
    pub registers: Registers,
}

/// Show the page that fits to the machine and to the touches.
#[embassy_executor::task]
pub async fn run(parts: Parts, wires: &'static Wires) -> ! {
    let [mut shown, mut next] = SCENES.each_ref().map(make);
    let mut screen = Screen::new(now());
    let mut stage = Stage::start(parts, &mut screen, shown, wires).await;
    loop {
        tell(&mut screen, wires);
        count(&wires.rounds.screen);
        Timer::after(Stage::PAUSE).await;
        let first = wait(&screen, wires).await;
        if stage.show(&mut screen, first, [&mut *shown, &mut *next], wires).await {
            (shown, next) = (next, shown);
        }
    }
}

/// Follow the touches, the time and the machine, and make the `next` page.
fn follow(screen: &mut Screen, first: Option<Event>, [shown, next]: [&mut Scene; 2], wires: &Wires) {
    wires.hand.is_new.store(false, Ordering::Relaxed);
    let mut client = wires.client.borrow_mut();
    let mut event = first;
    while let Some(own) = event {
        screen.touch(now(), own, shown, &mut client);
        event = wires.hand.touches.try_receive().ok();
    }
    screen.update(now(), &mut client);
    screen.draw(now(), &client, next);
}

/// Wait until the page can be another one, and get a touch.
async fn wait(screen: &Screen, wires: &Wires) -> Option<Event> {
    #[cfg(feature = "surface")]
    if screen.is_moving(now(), &wires.client.borrow()) {
        return wires.hand.touches.try_receive().ok();
    }
    let time = Timer::after(if screen.is_held() { HELD } else { QUIET });
    match select3(wires.hand.touches.receive(), wires.changed.wait(), time).await {
        Either3::First(own) => Some(own),
        Either3::Second(()) | Either3::Third(()) => None,
    }
}

/// Make a drawing in its place. Its size is on the stack meanwhile, and would
/// stay there as a part of the task.
#[inline(never)]
fn make(cell: &'static StaticCell<Scene>) -> &'static mut Scene { cell.init_with(Scene::new) }

/// Give the light and the tone to their tasks.
fn tell(screen: &mut Screen, wires: &Wires) {
    let client = wires.client.borrow();
    wires.glow.signal(Glow { key: screen.lit(now(), &client), percent: screen.brightness(now(), &client) });
    if let Some(tone) = screen.take_tone(&client) {
        wires.tone.signal(tone);
    }
}
