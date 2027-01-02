//! Display of the firmware, which draws each page as a whole.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::{memory::Half, painter::Painter, panel::Panel},
    tasks::screen::{Parts, follow},
    wires::{Wires, now},
};
use ecam_screen::{draw::scene::Scene, input::touch::Event, screen::Screen};
use embassy_time::Duration;

/// Display with its painter.
pub struct Stage {
    /// Picture that is shown.
    half:    Half,
    /// Painter.
    painter: Painter,
    /// Display.
    panel:   Panel,
}

impl Stage {
    /// Least time between two pages. The display shows one in 23 ms.
    pub const PAUSE: Duration = Duration::from_millis(25);

    /// Make the next page, and show it if it differs from the one before.
    /// Returns whether it is the one that is shown.
    pub async fn show(
        &mut self,
        screen: &mut Screen,
        first: Option<Event>,
        [before, next]: [&mut Scene; 2],
        wires: &Wires,
    ) -> bool {
        follow(screen, first, [before, next], wires);
        if next.shapes() != before.shapes() {
            self.half = self.half.other();
            self.painter.draw(self.half, next.shapes()).await;
            self.panel.show(self.half).await;
        }
        true
    }

    /// Set the display up with the first page.
    #[expect(clippy::needless_pass_by_ref_mut, reason = "the surface needs it")]
    pub async fn start(parts: Parts, screen: &mut Screen, scene: &mut Scene, wires: &Wires) -> Self {
        let Parts { lines, mut painter, registers } = parts;
        let half = Half::default();
        screen.draw(now(), &wires.client.borrow(), scene);
        painter.draw(half, scene.shapes()).await;
        Self { half, painter, panel: Panel::start(registers, lines, half).await }
    }
}
