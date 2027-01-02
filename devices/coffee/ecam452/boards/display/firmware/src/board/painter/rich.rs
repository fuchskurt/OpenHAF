//! Drawing of the surface: only the boxes that changed, each in strips with
//! points of ARGB8888, which then become RGB565 with a pattern.
#![expect(clippy::future_not_send, reason = "a task never leaves its executor")]
#![expect(unsafe_code, reason = "the cache of the strip has to be kept up")]

use crate::board::{
    areas::Caches,
    memory::{DOTS, Dots, Half},
    transfer::{Blend, Colours, DOT, Shading, common, cut, formats, set_colours, set_copy, set_fill, set_glow},
    unit::Unit,
};
use core::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};
use ecam_pictures::{
    album::Album,
    canvas::{self, LINES, Map, Shades, Strip, WIDTH, multiply},
    layer::{Body, Glow, Layer, Lens, Tint, Window},
};
use ecam_screen::draw::{
    boxes::{Boxes, points},
    scene::{Group, Scene, Shape},
};
use embassy_futures::yield_now;
use embassy_stm32::{Peri, pac::dma2d::vals::Mode, peripherals::DMA2D};
use static_cell::ConstStaticCell;

/// Middle of the glow of most pages.
const MIDDLE: u16 = 240;

/// Points of the background from which on the DMA2D is quicker.
const SOME: u32 = 400;

/// Columns of a strip that are put into the picture before the DMA2D gets its
/// next transfer.
const COLUMNS: u16 = 8;

/// Most shapes whose areas are kept.
const KEPT: usize = 512;

/// Edges without a point between them.
const NOTHING: Edges = [0; 4];

/// Areas of the shapes.
static AREAS: ConstStaticCell<[Edges; KEPT]> = ConstStaticCell::new([NOTHING; KEPT]);

/// Depth of each point of the strip.
static DEPTH: ConstStaticCell<[u8; DOTS]> = ConstStaticCell::new([0; DOTS]);

/// Edges of the area of a shape: left, top, right and bottom.
type Edges = [u16; 4];

/// Strip that the DMA2D draws while the processor is at the one before: the
/// lowest shapes up to the first one that it cannot draw.
struct Ahead {
    /// Whether the edge of the glow is filled.
    is_filled: bool,
    /// Whether the processor has to go on.
    is_over:   bool,
    /// Number of the next shape.
    next:      usize,
    /// Strip.
    strip:     Place,
    /// Part of the display.
    window:    Window,
}

impl Ahead {
    /// Begin a strip.
    const fn new(strip: Place, window: Window) -> Self {
        Self { is_filled: false, is_over: false, next: 0, strip, window }
    }

    /// Go on to the next shape.
    const fn proceed(&mut self) {
        self.is_filled = false;
        self.next = self.next.saturating_add(1);
    }
}

/// One of both strips.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// First one.
    First,
    /// Second one.
    Second,
}

impl Place {
    /// Get the other one.
    const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// Strip with its part of the display.
type Target = (Place, Window);

/// What is below a group of shapes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    /// Clear points. There the DMA2D does not multiply the colours with their
    /// alpha, so it only draws the lowest shapes. It copies a single one that
    /// is multiplied already, and the processor multiplies several ones.
    Clear(Shading),
    /// Opaque points.
    Opaque,
}

impl Ground {
    /// Get that of a group behind a `lens`.
    fn new(lens: &Lens, shapes: &[Shape]) -> Self {
        let layers = shapes.iter().take_while(|shape| matches!(**shape, Shape::Layer(_))).count();
        match lens.glow {
            Some(_) => Self::Opaque,
            None => Self::Clear(if layers == 1 { Shading::Copy } else { Shading::Blend }),
        }
    }

    /// Get how the DMA2D draws on it.
    const fn shading(self) -> Shading {
        match self {
            Self::Clear(shading) => shading,
            Self::Opaque => Shading::Blend,
        }
    }
}

/// Who has written a strip last.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Writer {
    /// Processor.
    Processor,
    /// DMA2D.
    Unit,
}

/// What is drawn.
#[derive(Clone, Copy)]
struct Task<'scene, 'flash> {
    /// Pictures.
    album:     Option<&'scene Album<'flash>>,
    /// Picture of the display.
    half:      Half,
    /// Whether the scene has parts with a depth.
    has_depth: bool,
    /// Whether groups of it are seen through a lens. They are drawn into the
    /// second strip, so that the DMA2D cannot draw ahead.
    has_lens:  bool,
    /// Scene.
    scene:     &'scene Scene,
}

/// Painter.
pub struct Painter {
    /// Areas of the shapes of the scene that is drawn.
    areas:   &'static mut [Edges; KEPT],
    /// Caches.
    caches:  Caches,
    /// Depth of each point of the strip.
    depth:   &'static mut [u8; DOTS],
    /// Strips.
    dots:    [&'static mut Dots; 2],
    /// Whether a transfer of this picture has not ended.
    is_lost: bool,
    /// Colours that the DMA2D has, `None` for none.
    known:   Option<Colours>,
    /// Map of a glow.
    map:     &'static mut Map,
    /// Middle of this glow, `None` if the DMA2D cannot read the map.
    middle:  Option<u16>,
    /// Points of all masks.
    points:  &'static [u8],
    /// Steps of the colours.
    shades:  &'static Shades,
    /// DMA2D.
    unit:    Unit,
}

impl Painter {
    /// Let the DMA2D go on with the strip `ahead` if it has nothing to do.
    fn advance(&mut self, ahead: &mut Option<Ahead>, task: &Task<'_, '_>) {
        if let Some(own) = ahead.as_mut().filter(|own| !own.is_over && !self.is_lost)
            && self.unit.is_idle()
        {
            self.step(own, task);
        }
    }

    /// Get the address of a strip.
    fn base(&self, strip: Place) -> usize { self.dots_of(strip).as_ptr().expose_provenance() }

    /// Blend a picture into a strip. Returns whether the DMA2D could do it.
    async fn blend(
        &mut self,
        ((strip, window), writer): (Target, &mut Writer),
        own: &Layer,
        shading: Shading,
        album: &Album<'_>,
    ) -> bool {
        let Some(found) = Blend::new(window, own, shading, album).filter(|_| !self.is_lost) else { return false };
        // It can be at the strip ahead.
        self.end().await;
        let base = self.base(strip);
        found.set(base, &mut self.known);
        if *writer == Writer::Processor {
            self.caches.release(base, bytes(window));
            *writer = Writer::Unit;
        }
        self.unit.start(found.mode());
        self.end().await;
        true
    }

    /// Draw the content of a glass, for which the DMA2D draws all that it can
    /// if the points below are opaque.
    async fn body(&mut self, (target, writer): (Target, &mut Writer), own: Body, ground: Ground, album: &Album<'_>) {
        let (strip, window) = target;
        let (below, rest) = own.split(window).filter(|_| ground == Ground::Opaque).unzip();
        let is_drawn = match below.and_then(|part| cut(&own, part, album)) {
            Some(known) => self.blend((target, &mut *writer), &known, Shading::Blend, album).await,
            None => false,
        };
        self.take_back(target, writer, ground);
        let used = rest.filter(|_| is_drawn).unwrap_or(own);
        let _is_missing = self.strip(strip, window).body(&used, album);
    }

    /// Copy the `boxes` of the picture that the display shows into the other
    /// one. Returns whether all of them are there.
    pub async fn copy<I>(&mut self, from: Half, boxes: I) -> bool
    where
        I: Iterator<Item = Window>,
    {
        for window in boxes {
            if set_copy(from, window).is_some() {
                self.unit.start(Mode::MemoryToMemory);
                self.end().await;
            }
            if self.is_lost {
                return false;
            }
        }
        true
    }

    /// Get a strip.
    const fn dots_of(&self, strip: Place) -> &Dots {
        let [first, second] = self.dots.each_ref();
        match strip {
            Place::First => first,
            Place::Second => second,
        }
    }

    /// Draw the `boxes` of a scene into a picture that the display does not
    /// show. Returns whether it is whole, as it is given up when `is_late`.
    pub async fn draw(
        &mut self,
        half: Half,
        scene: &Scene,
        boxes: &Boxes,
        album: Option<&Album<'_>>,
        is_late: &AtomicBool,
    ) -> bool {
        for (into, shape) in self.areas.iter_mut().zip(scene.shapes()) {
            *into = shape.bounds(album).map_or(NOTHING, |own| {
                [own.x, own.y, own.x.saturating_add(own.width), own.y.saturating_add(own.height)]
            });
        }
        let has_depth = scene.shapes().iter().any(|shape| matches!(shape, Shape::Solid(_)));
        let has_lens = scene.groups().any(|group| group.lens.is_some());
        let task = Task { album, half, has_depth, has_lens, scene };
        let mut is_whole = !self.is_lost && self.pass(boxes, &task, is_late).await;
        if self.is_lost {
            // Nobody knows what a transfer without an end has left, so that the
            // processor draws everything.
            is_whole = self.pass(boxes, &task, is_late).await;
            self.is_lost = false;
        }
        is_whole
    }

    /// Draw the map of the glow with this `middle`.
    fn draw_map(&mut self, middle: u16) {
        canvas::map(self.map, middle);
        self.caches.release(self.map.as_ptr().addr(), size_of::<Map>());
    }

    /// Wait for the end of a transfer.
    async fn end(&mut self) {
        if self.unit.end().await {
            self.known = None;
            self.is_lost = true;
        }
    }

    /// Draw a group of shapes that is seen through a `lens` into a strip, as
    /// many columns at once as the other strip has room for.
    async fn film(&mut self, (strip, window): Target, lens: &Lens, group: &Group<'_>, task: &Task<'_, '_>) {
        let Window { from: [left, top], size: [width, height] } = window;
        let end = left.saturating_add(width);
        let most = lens.columns(height, DOTS.saturating_cast());
        let numbers = group.first..group.first.saturating_add(group.shapes.len());
        // nonzero: at least 1.
        for x in (left..end).step_by(most.into()) {
            let columns = end.saturating_sub(x).min(most);
            let part = Window { from: [x, top], size: [columns, height] };
            let Some(own) = lens.window(part) else { continue };
            let mut film = self.strip(strip.other(), own);
            film.clear(lens);
            if task.has_depth {
                film.forget();
            }
            let ground = Ground::new(lens, group.shapes);
            self.shapes((strip.other(), own), numbers.clone(), ground, (&mut None, task)).await;
            // The rightmost column of the strip comes first.
            let after = Window { from: [0; 2], size: [end.saturating_sub(x.saturating_add(columns)), height] };
            let [first, second] = self.dots.each_mut();
            let (into, from) = match strip {
                Place::First => (first, second),
                Place::Second => (second, first),
            };
            if let Some(dots) = into.get_mut(points(after).saturating_cast::<usize>()..) {
                Strip::new(part, dots, self.depth).lens(lens, &Strip::new(own, &mut **from, &mut []));
            }
        }
    }

    /// Let the DMA2D draw all that it can of a strip.
    async fn finish(&mut self, own: &mut Ahead, task: &Task<'_, '_>) {
        loop {
            self.end().await;
            if own.is_over || self.is_lost || !self.step(own, task) {
                return;
            }
        }
    }

    /// Begin the next transfer for the background of an `area`. Returns whether
    /// there is one, and sets what is next.
    fn glow(&mut self, ahead: &mut Ahead, own: Glow, area: Window) -> bool {
        let found = self.middle.zip(common(ahead.window, area).filter(|&part| points(part) >= SOME));
        let Some((middle, part)) = found else {
            ahead.is_over = true;
            return false;
        };
        let base = self.base(ahead.strip);
        let ([left, top], [width, height]) = (part.from, part.size);
        let end = top.saturating_add(height);
        if !ahead.is_filled {
            ahead.is_filled = true;
            if (top < LINES.start || end > LINES.end) && set_fill(ahead.window, part, base).is_some() {
                self.unit.start(Mode::RegisterToMemory);
                return true;
            }
        }
        let (first, last) = (top.max(LINES.start), end.min(LINES.end));
        let inner = Window { from: [left, first], size: [width, last.saturating_sub(first)] };
        if last <= first {
            ahead.proceed();
            return false;
        }
        if middle != own.middle {
            self.middle = Some(own.middle);
            self.draw_map(own.middle);
        }
        if set_glow(ahead.window, inner, self.map, base).is_none() {
            ahead.is_over = true;
            return false;
        }
        ahead.proceed();
        let colours = Some(Colours::Glow(own.tint));
        if self.known != colours {
            self.known = colours;
            set_colours(own.tint);
        }
        self.unit.start(Mode::MemoryToMemoryPfc);
        true
    }

    /// Create with the memories.
    pub fn new(
        unit: Peri<'static, DMA2D>,
        dots: [&'static mut Dots; 2],
        points: &'static [u8],
        (map, shades, caches): (&'static mut Map, &'static Shades, Caches),
    ) -> Self {
        Self {
            areas: AREAS.take(),
            caches,
            depth: DEPTH.take(),
            dots,
            is_lost: false,
            known: None,
            map,
            middle: Some(0),
            points,
            shades,
            unit: Unit::new(unit, formats),
        }
    }

    /// Draw the rest of a strip, and put it into the picture, while the DMA2D
    /// draws the one `ahead`.
    async fn part(&mut self, own: &Ahead, ahead: &mut Option<Ahead>, task: &Task<'_, '_>) {
        let Ahead { is_filled: _, is_over: _, next, strip, window } = *own;
        if task.has_depth && next > 0 {
            self.strip(strip, window).forget();
        }
        for group in task.scene.groups() {
            if let Some(lens) = group.lens {
                self.film((strip, window), &lens, &group, task).await;
            } else {
                let numbers = group.first.max(next)..group.first.saturating_add(group.shapes.len());
                self.shapes((strip, window), numbers, Ground::Opaque, (&mut *ahead, task)).await;
            }
        }
        let [x, y] = window.from;
        let [width, height] = window.size;
        // The rightmost column comes first.
        for first in (0..width).step_by(COLUMNS.into()) {
            self.advance(ahead, task);
            let count = width.saturating_sub(first).min(COLUMNS);
            let left = x.saturating_add(width).saturating_sub(first.saturating_add(count));
            let shades = self.shades;
            let drawn = self.strip(strip, window);
            task.half.write(Window { from: [left, y], size: [count, height] }, |line, column| {
                drawn.show(line.saturating_add(first.into()), shades, column);
            });
        }
    }

    /// Draw the `boxes` without the DMA2D after the loss of a transfer. Returns
    /// whether all is drawn, as it is given up at a loss and when `is_late`.
    async fn pass(&mut self, boxes: &Boxes, task: &Task<'_, '_>, is_late: &AtomicBool) -> bool {
        let was_lost = self.is_lost;
        let mut windows = boxes.iter().flat_map(strips);
        let mut next = windows.next().map(|window| Ahead::new(Place::First, window));
        self.prepare(next.as_ref());
        while let Some(mut own) = next.take() {
            self.finish(&mut own, task).await;
            let strip = if task.has_lens { own.strip } else { own.strip.other() };
            let after = windows.next().map(|window| Ahead::new(strip, window));
            // SAFETY: the processor has written nothing into this strip since
            // the cache was cleaned, and nothing else is in its lines.
            unsafe { self.caches.forget(self.base(own.strip), bytes(own.window)) }
            let (mut ahead, later) = if task.has_lens { (None, after) } else { (after, None) };
            self.prepare(ahead.as_ref());
            self.part(&own, &mut ahead, task).await;
            self.prepare(later.as_ref());
            next = ahead.or(later);
            // The link goes on between two strips.
            yield_now().await;
            if is_late.load(Ordering::Relaxed) || self.is_lost != was_lost {
                self.end().await;
                return false;
            }
        }
        true
    }

    /// Let the DMA2D write into the strip of the `next` part.
    fn prepare(&mut self, next: Option<&Ahead>) {
        if let Some(own) = next {
            self.caches.release(self.base(own.strip), bytes(own.window));
        }
    }

    /// Whether the shape with this `number` is in a `window`.
    fn reaches(&self, number: usize, Window { from: [x, y], size: [width, height] }: Window) -> bool {
        self.areas.get(number).is_some_and(|&[left, top, right, bottom]| {
            left < x.saturating_add(width) && right > x && top < y.saturating_add(height) && bottom > y
        })
    }

    /// Draw the shapes with these `numbers` into a strip.
    async fn shapes(
        &mut self,
        target: Target,
        numbers: Range<usize>,
        ground: Ground,
        (ahead, task): (&mut Option<Ahead>, &Task<'_, '_>),
    ) {
        let (strip, window) = target;
        let (mut writer, mut is_lowest) = (Writer::Processor, true);
        let used = task.scene.shapes().get(numbers.clone()).unwrap_or_default();
        for (number, shape) in numbers.zip(used) {
            if !self.reaches(number, window) {
                continue;
            }
            self.advance(ahead, task);
            match (*shape, task.album) {
                (Shape::Layer(layer), Some(album))
                    if (is_lowest || ground == Ground::Opaque)
                        && self.blend((target, &mut writer), &layer, ground.shading(), album).await => {},
                (Shape::Body(body), Some(album)) => {
                    is_lowest = false;
                    self.body((target, &mut writer), body, ground, album).await;
                },
                _ => {
                    is_lowest = false;
                    self.take_back(target, &mut writer, ground);
                    let points = self.points;
                    let _is_missing = shape.draw(&mut self.strip(strip, window), points, task.album);
                },
            }
        }
        self.take_back(target, &mut writer, ground);
    }

    /// Begin the next transfer for a strip while the DMA2D has nothing to do.
    /// Returns whether there is one.
    fn step(&mut self, own: &mut Ahead, task: &Task<'_, '_>) -> bool {
        while let Some(shape) = task.scene.shapes().get(own.next) {
            if !self.reaches(own.next, own.window) {
                own.proceed();
                continue;
            }
            match (*shape, task.album) {
                (Shape::Glow(glow, area), _) => {
                    if self.glow(own, glow, area.into()) {
                        return true;
                    }
                    if own.is_over {
                        return false;
                    }
                },
                (Shape::Layer(layer), Some(album)) => {
                    let Some(found) = Blend::new(own.window, &layer, Shading::Blend, album) else { break };
                    found.set(self.base(own.strip), &mut self.known);
                    own.proceed();
                    self.unit.start(Mode::MemoryToMemoryPfcBlending);
                    return true;
                },
                _ => break,
            }
        }
        own.is_over = true;
        false
    }

    /// Get a strip with a part of the display.
    const fn strip(&mut self, strip: Place, window: Window) -> Strip<'_> {
        let [first, second] = self.dots.each_mut();
        let dots = match strip {
            Place::First => first,
            Place::Second => second,
        };
        Strip::new(window, &mut **dots, self.depth)
    }

    /// Let the processor see what the DMA2D has written into a strip, and
    /// multiply the colours on clear points with their alpha if they are not
    /// yet.
    fn take_back(&mut self, (strip, window): Target, writer: &mut Writer, ground: Ground) {
        if *writer == Writer::Unit {
            // SAFETY: the processor has written nothing since the cache was
            // cleaned, and nothing else is in its lines.
            unsafe { self.caches.forget(self.base(strip), bytes(window)) }
            *writer = Writer::Processor;
            if ground == Ground::Clear(Shading::Blend) {
                let [first, second] = self.dots.each_mut();
                let dots = match strip {
                    Place::First => first,
                    Place::Second => second,
                };
                multiply(dots.get_mut(..points(window).saturating_cast()).unwrap_or_default());
            }
        }
    }

    /// Look whether the DMA2D reads the map as the processor has written it.
    pub async fn test(&mut self) {
        let all = Window { from: [MIDDLE, LINES.start], size: [16, LINES.end.saturating_sub(LINES.start)] };
        let own = Glow { middle: MIDDLE, tint: Tint::Hot };
        let base = self.base(Place::First);
        let mut ahead = Ahead::new(Place::First, all);
        self.caches.release(base, bytes(all));
        let is_drawn = self.glow(&mut ahead, own, all);
        self.end().await;
        // SAFETY: as in `draw`.
        unsafe { self.caches.forget(base, bytes(all)) }
        let table = canvas::colours(own.tint);
        let used = usize::from(WIDTH.saturating_sub(all.from[0].saturating_add(all.size[0])));
        let bytes_of = self.map.iter().skip(used).flatten();
        let mut pairs = self.dots_of(Place::First).iter().zip(bytes_of).take(points(all).saturating_cast());
        let is_right = pairs.all(|(dot, &byte)| table.get(usize::from(byte)) == Some(dot));
        if !is_drawn || !is_right {
            self.middle = None;
        }
    }
}

/// Get the bytes of a `window` in the strip.
fn bytes(window: Window) -> usize { points(window).saturating_cast::<usize>().saturating_mul(DOT) }

/// Get the parts of a box that fit into a strip.
fn strips(own: Window) -> impl Iterator<Item = Window> {
    let Window { from: [left, top], size: [width, height] } = own;
    let end = left.saturating_add(width);
    let most = DOTS.saturating_cast::<u16>().checked_div(height).unwrap_or(1).max(1);
    // nonzero: at least 1.
    let begins = (left..end).step_by(most.into());
    begins.map(move |x| Window { from: [x, top], size: [end.saturating_sub(x).min(most), height] })
}
