//! Pages of the display.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::{
        memory::Half,
        painter::Painter,
        panel::{Lines, Panel, Registers},
    },
    wires::{Glow, Wires, count, now},
};
use ecam_screen::{scene::Scene, screen::Screen};
use embassy_futures::select::{Either3, select3};
use embassy_time::{Duration, Timer};
use static_cell::StaticCell;

/// Time without news after which the page is made anew, as it can depend on the
/// time.
const QUIET: Duration = Duration::from_millis(500);

/// The same while a finger touches the display.
const HELD: Duration = Duration::from_millis(50);

/// Least time between two pages. The display shows one in 23 ms.
const PAUSE: Duration = Duration::from_millis(25);

/// Drawing of the display and the one that is made.
static SCENES: [StaticCell<Scene>; 2] = [const { StaticCell::new() }; 2];

/// Parts of the board for the pages.
pub struct Parts {
    /// Lines of the LTDC.
    pub lines:     Lines,
    /// DMA2D.
    pub painter:   Painter,
    /// Registers of the display.
    pub registers: Registers,
}

/// Show the page that fits to the machine and to the touches.
#[embassy_executor::task]
pub async fn run(parts: Parts, wires: &'static Wires) -> ! {
    let Parts { lines, mut painter, registers } = parts;
    let [mut shown, mut next] = SCENES.each_ref().map(|cell| cell.init_with(Scene::new));
    let mut screen = Screen::new(now());
    let mut half = Half::default();
    screen.draw(now(), &wires.client.borrow(), shown);
    painter.draw(half, shown.shapes()).await;
    let mut panel = Panel::start(registers, lines, half).await;
    loop {
        tell(&mut screen, wires);
        count(&wires.rounds.screen);
        Timer::after(PAUSE).await;
        let wait = Timer::after(if screen.is_held() { HELD } else { QUIET });
        if let Either3::First(first) = select3(wires.touches.receive(), wires.changed.wait(), wait).await {
            let mut client = wires.client.borrow_mut();
            let mut event = Some(first);
            while let Some(own) = event {
                screen.touch(now(), own, shown, &mut client);
                event = wires.touches.try_receive().ok();
            }
        }
        screen.update(now(), &mut wires.client.borrow_mut());
        screen.draw(now(), &wires.client.borrow(), next);
        if next.shapes() != shown.shapes() {
            half = half.other();
            painter.draw(half, next.shapes()).await;
            panel.show(half).await;
        }
        (shown, next) = (next, shown);
    }
}

/// Give the light and the tone to their tasks.
fn tell(screen: &mut Screen, wires: &Wires) {
    let client = wires.client.borrow();
    wires.glow.signal(Glow { key: screen.lit(now(), &client), percent: screen.brightness(now(), &client) });
    if let Some(tone) = screen.take_tone(&client) {
        wires.tone.signal(tone);
    }
}
