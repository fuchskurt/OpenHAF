//! Display of the surface, which draws only what changes.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::{
        memory::Half,
        painter::Painter,
        panel::{Panel, Rate},
    },
    tasks::screen::{Parts, follow},
    wires::{Wires, now},
};
use core::sync::atomic::AtomicBool;
use ecam_pictures::{
    canvas::{HEIGHT, WIDTH},
    layer::Window,
};
use ecam_screen::{
    client::Vitals,
    draw::{
        boxes::{Boxes, Changes},
        scene::Scene,
    },
    films::{
        pace::{Pace, limit},
        turns::Turns,
    },
    input::touch::Event,
    screen::Screen,
};
use embassy_time::{Duration, Instant, Timer};

/// All of the display.
const ALL: Window = Window { from: [0; 2], size: [WIDTH, HEIGHT] };

/// Time for which a picture stays if each second one is drawn. The next one
/// then comes with the second picture of the display.
const HOLD: Duration = Duration::from_millis(25);

/// Time until the next look at a page that has not changed.
const STILL: Duration = Duration::from_millis(10);

/// Display with its painter.
pub struct Stage {
    /// Picture that is shown.
    half:      Half,
    /// Whether the pictures of the flash were open.
    has_album: bool,
    /// Whether the camera moved in the last picture.
    has_lens:  bool,
    /// What the other half does not have yet.
    missing:   Boxes,
    /// Pace of the film that runs.
    pace:      Pace,
    /// Painter.
    painter:   Painter,
    /// Display.
    panel:     Panel,
    /// Time of the last picture.
    shown:     Instant,
    /// Turns of a large film.
    turns:     Turns,
}

impl Stage {
    /// Least time between two pages. The display itself sets the pace.
    pub const PAUSE: Duration = Duration::from_millis(1);

    /// Take the `time` of a picture. Only a film has a pace.
    fn judge(&mut self, is_moving: bool, time: Duration, wires: &Wires) {
        if !is_moving {
            self.pace = Pace::new();
            return;
        }
        self.pace.add(time.as_micros().saturating_cast(), self.turns.remedy(), self.panel.hertz());
        // nonzero: one or two.
        let rate = self.panel.hertz().checked_div(self.pace.frames()).unwrap_or_default();
        // nonzero: a constant.
        let frame = self.pace.worst().map(|longest| longest.wrapping_div(100).saturating_cast());
        wires.vitals.update(|own| Vitals { frame: frame.or(own.frame), rate, ..own });
    }

    /// Make the next page, and show it where it differs from the one before.
    /// Returns whether it is the one that is shown: a new touch, which can be
    /// Stop, does not wait for the end of a picture.
    pub async fn show(
        &mut self,
        screen: &mut Screen,
        first: Option<Event>,
        [before, next]: [&mut Scene; 2],
        wires: &Wires,
    ) -> bool {
        // While sectors are written the shelf is taken, and there are no
        // pictures. The screen uses them only while this lock is held.
        let lock = wires.shelf.try_lock().ok();
        let album = lock.as_ref().and_then(|own| own.album());
        screen.open(album);
        follow(screen, first, [&mut *before, &mut *next], wires);
        let mut changes = Changes::between(before, next, album);
        let has_album = album.is_some();
        if has_album != self.has_album {
            changes.quick.add(ALL);
        }
        let is_moving = screen.is_moving(now(), &wires.client.borrow());
        let (mut boxes, turns) = self.turns.take(&changes);
        if boxes.is_empty() {
            drop(lock);
            Timer::after(STILL).await;
            return true;
        }
        let begin = Instant::now();
        let half = self.half.other();
        // What stays as it is comes from the picture that is shown.
        let old = self.missing;
        if !self.painter.copy(self.half, old.iter().flat_map(|own| boxes.beside(own))).await {
            boxes = boxes.with(&old);
        }
        self.missing = boxes;
        let is_whole = self.painter.draw(half, next, &boxes, album, &wires.hand.is_new).await;
        drop(lock);
        if !is_whole {
            return false;
        }
        self.has_album = has_album;
        let has_lens = next.groups().any(|group| group.lens.is_some());
        if has_lens != self.has_lens {
            // The film behind the camera takes less time than its way.
            (self.has_lens, self.pace) = (has_lens, Pace::new());
        }
        self.turns = turns.told(begin.elapsed().as_micros().saturating_cast(), limit(self.panel.hertz()));
        self.judge(is_moving, begin.elapsed(), wires);
        if self.pace.frames() > 1 {
            Timer::at(self.shown.saturating_add(HOLD)).await;
        }
        self.panel.show(half).await;
        self.shown = Instant::now();
        self.half = half;
        true
    }

    /// Set the display up with the first page.
    pub async fn start(parts: Parts, screen: &mut Screen, scene: &mut Scene, wires: &Wires) -> Self {
        let Parts { lines, mut painter, registers } = parts;
        let half = Half::default();
        let mut missing = Boxes::default();
        missing.add(ALL);
        painter.test().await;
        let has_album = {
            let shelf = wires.shelf.lock().await;
            screen.open(shelf.album());
            screen.draw(now(), &wires.client.borrow(), scene);
            let _is_whole = painter.draw(half, scene, &missing, shelf.album(), &AtomicBool::new(false)).await;
            shelf.album().is_some()
        };
        let mut panel = Panel::start(registers, lines, half).await;
        panel.change(Rate::Fast);
        Self {
            half,
            has_album,
            has_lens: false,
            missing,
            pace: Pace::new(),
            painter,
            panel,
            shown: Instant::now(),
            turns: Turns::new(),
        }
    }
}
