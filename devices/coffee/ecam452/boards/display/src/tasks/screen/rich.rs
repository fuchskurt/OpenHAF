//! Display of the surface, which draws only what changes.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]

use crate::{
    board::{
        memory::Half,
        painter::{Painter, changes},
        panel::{Panel, Rate},
    },
    logic::{boxes::Boxes, pace::Pace},
    tasks::screen::{Parts, follow},
    wires::{Wires, now},
};
use core::sync::atomic::AtomicBool;
use ecam_pictures::{
    canvas::{HEIGHT, WIDTH},
    layer::Window,
};
use ecam_screen::{client::Vitals, scene::Scene, screen::Screen, touch::Event};
use embassy_time::{Duration, Instant, Timer};

/// All of the display.
const ALL: Window = Window { from: [0; 2], size: [WIDTH, HEIGHT] };

/// Time for which a picture stays if each second one is drawn. The next one
/// then comes with the second picture of the display.
const HOLD: Duration = Duration::from_millis(25);

/// Time after which the display gets slower.
const SETTLING: Duration = Duration::from_secs(1);

/// Time until the next look at a page that has not changed.
const STILL: Duration = Duration::from_millis(10);

/// Display with its painter.
pub struct Stage {
    /// Picture that is shown.
    half:      Half,
    /// Whether the pictures of the flash were open.
    has_album: bool,
    /// What the other half does not have yet.
    missing:   Boxes,
    /// Pace of the film that runs.
    pace:      Pace,
    /// Painter.
    painter:   Painter,
    /// Display.
    panel:     Panel,
    /// Rate that was asked for last. One that the display does not get is not
    /// tried again.
    rate:      Rate,
    /// Time of the last picture.
    shown:     Instant,
    /// Last time at which the display had the rate that was wanted.
    wanted:    Instant,
}

impl Stage {
    /// Least time between two pages. The display itself sets the pace.
    pub const PAUSE: Duration = Duration::from_millis(1);

    /// Give the display the `wanted` rate. It gets slower only after a moment,
    /// as the setting comes back from the power board after the touch.
    fn follow_rate(&mut self, wanted: Rate) {
        if wanted == self.rate {
            self.wanted = Instant::now();
        } else if wanted == Rate::Fast || self.wanted.elapsed() >= SETTLING {
            self.rate = wanted;
            self.panel.change(wanted);
        } else {
            // The setting can still come.
        }
    }

    /// Take the `time` of a picture. Only a film has a pace.
    fn judge(&mut self, is_moving: bool, time: Duration, wires: &Wires) {
        if !is_moving {
            self.pace = Pace::new();
            return;
        }
        self.pace.add(time.as_micros().saturating_cast(), self.panel.hertz());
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
        let mut boxes = changes(before, next, album);
        if album.is_some() != self.has_album {
            self.has_album = album.is_some();
            boxes.add(ALL);
        }
        let (is_moving, is_quick) = {
            let client = wires.client.borrow();
            (screen.is_moving(now(), &client), screen.is_quick(&client))
        };
        self.follow_rate(if is_quick { Rate::Fast } else { Rate::Slow });
        if boxes.iter().next().is_none() {
            drop(lock);
            Timer::after(STILL).await;
            return true;
        }
        let begin = Instant::now();
        let half = self.half.other();
        let all = boxes.with(&self.missing);
        let is_whole = self.painter.draw(half, next, &all, album, &wires.hand.is_new).await;
        drop(lock);
        if !is_whole {
            self.missing = all;
            return false;
        }
        self.judge(is_moving, begin.elapsed(), wires);
        if self.pace.frames() > 1 {
            Timer::at(self.shown.saturating_add(HOLD)).await;
        }
        self.panel.show(half).await;
        self.shown = Instant::now();
        self.half = half;
        self.missing = boxes;
        true
    }

    /// Set the display up with the first page.
    pub async fn start(parts: Parts, screen: &mut Screen, scene: &mut Scene, wires: &Wires) -> Self {
        let Parts { lines, mut painter, registers } = parts;
        let half = Half::default();
        let mut missing = Boxes::default();
        missing.add(ALL);
        let has_album = {
            let shelf = wires.shelf.lock().await;
            screen.open(shelf.album());
            screen.draw(now(), &wires.client.borrow(), scene);
            let _is_whole = painter.draw(half, scene, &missing, shelf.album(), &AtomicBool::new(false)).await;
            shelf.album().is_some()
        };
        let panel = Panel::start(registers, lines, half).await;
        Self {
            half,
            has_album,
            missing,
            pace: Pace::new(),
            painter,
            panel,
            rate: Rate::Slow,
            shown: Instant::now(),
            wanted: Instant::now(),
        }
    }
}
