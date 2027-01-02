//! Display board without its chip: the same pages, touches and pictures as on
//! the board, with the power board beside it.

use core::mem::swap;
use ecam_display::{
    exchange::{Program, Sender, User},
    trial,
};
use ecam_messages::{
    setting::Language,
    state::{Function, Step},
};
use ecam_model::time::Millis;
use ecam_pictures::{
    album::Album,
    canvas::{HEIGHT, Strip, WIDTH},
    layer::Window,
};
use ecam_screen::{
    action::Key,
    client::{Client, Vitals},
    draw::{
        boxes::{Boxes, Changes, points},
        face::{POINTS, unpack},
        scene::{Group, Scene},
    },
    input::touch::Event,
    screen::Screen,
    tone::Sound,
};
use ecam_simulator::play::Play;
use ecam_talk::request::Clock;

/// Time in ms from one exchange to the next one.
const PERIOD: u32 = 10;

/// Most time in ms that passes for the machine until the next exchange. Without
/// one for 500 ms the display counts as silent.
const MOST: u32 = 100;

/// Time in ms from the start until the machine is in standby and the display
/// has all values.
const BEGIN: u32 = 4_000;

/// Time in ms for which the machine has the pace of the display when a part of
/// a drink has ended, so that its amounts are seen and its keys can be used.
const CALM: u32 = 3_000;

/// Columns of a strip.
const COLUMNS: u16 = 48;

/// Points of a strip.
const DOTS: usize = COLUMNS.saturating_cast::<usize>().strict_mul(HEIGHT.saturating_cast());

/// All of the display.
const ALL: Window = Window { from: [0; 2], size: [WIDTH, HEIGHT] };

/// Point of the picture: red, green, blue and 255.
type Point = [u8; 4];

/// Display with its machine.
#[derive(Debug)]
pub struct Stage {
    /// Pictures.
    album:    Option<&'static Album<'static>>,
    /// Time in ms for which the machine still has the pace of the display.
    calm:     u32,
    /// Client of the power board.
    client:   Client,
    /// Depth of each point of the strip.
    depth:    Vec<u8>,
    /// Points of the strip.
    dots:     Vec<[u8; 4]>,
    /// Depth of each point of the strip of a film.
    far:      Vec<u8>,
    /// Points of the strip of a film behind a lens.
    film:     Vec<[u8; 4]>,
    /// Whether the picture has all of the scene.
    is_drawn: bool,
    /// Whether a finger is on the display.
    is_used:  bool,
    /// Points of all masks.
    masks:    Vec<u8>,
    /// Drawing that is made.
    next:     Box<Scene>,
    /// Time of the display.
    now:      Millis,
    /// Power board and machine.
    play:     Play,
    /// Points of the picture, row by row.
    points:   Vec<Point>,
    /// Time in ms since the last exchange, of the display and of the machine.
    rest:     [u32; 2],
    /// Pages.
    screen:   Screen,
    /// Drawing that is shown.
    shown:    Box<Scene>,
    /// Last tone.
    sound:    Option<Sound>,
    /// Last step of the machine.
    step:     Step,
}

impl Stage {
    /// Draw the next picture, and get whether it is another one.
    pub fn draw(&mut self) -> bool {
        self.screen.update(self.now, &mut self.client);
        self.screen.draw(self.now, &self.client, &mut self.next);
        let mut boxes = Changes::between(&self.shown, &self.next, self.album).all();
        if !self.is_drawn {
            self.is_drawn = true;
            boxes.add(ALL);
        }
        swap(&mut self.shown, &mut self.next);
        self.paint(&boxes);
        boxes.iter().next().is_some()
    }

    /// Exchange a block with the power board.
    fn exchange(&mut self) {
        self.rest = [0; 2];
        self.follow();
        let message = self.client.next(self.now);
        let user = if self.is_used { User::Active } else { User::Away };
        let received = self.play.exchange(Sender { program: Program::Firmware, user }, &message);
        let _has_changed = self.client.receive(self.now, &received);
        self.screen.update(self.now, &mut self.client);
    }

    /// Begin the calm time when a part of a drink has ended.
    fn follow(&mut self) {
        let step = self.client.state().filter(|own| own.function == Function::Drink).map_or(Step::None, |own| own.step);
        if step != self.step && matches!(step, Step::Finish | Step::More) {
            self.calm = CALM;
        }
        self.step = step;
    }

    /// Whether the machine is not in standby.
    pub const fn is_on(&self) -> bool { !matches!(self.play.function(), Function::Standby | Function::Start) }

    /// Whether the last tone is soft.
    pub fn is_soft(&self) -> bool { self.sound.is_some_and(|own| own.is_soft) }

    /// Get the brightness in percent.
    pub fn light(&self) -> u8 { self.screen.brightness(self.now, &self.client) }

    /// Take the tone that is due, and get the number of its notes.
    pub fn listen(&mut self) -> usize {
        self.sound = self.screen.take_tone(&self.client);
        self.sound.map_or(0, |own| own.tone.notes().len())
    }

    /// Get the key beside the display whose light is on.
    pub fn lit(&self) -> Option<Key> { self.screen.lit(self.now, &self.client) }

    /// Start with these pictures, a `language` and the time of the home.
    pub fn new(album: Option<&'static Album<'static>>, language: Language, clock: Clock) -> Self {
        let now = Millis::START;
        let version =
            [env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR"), env!("CARGO_PKG_VERSION_PATCH")];
        let mut client = Client::new(version.map(number));
        client.take_panel(true);
        client.tell(Vitals {
            frame:      None,
            heat:       None,
            needs_plug: false,
            pictures:   album.map(Album::version),
            program:    trial::Program::Fast,
            rate:       60,
        });
        let mut screen = Screen::new(now);
        screen.open(album);
        let mut masks = vec![0; POINTS];
        unpack(&mut masks);
        let mut own = Self {
            album,
            calm: 0,
            client,
            depth: vec![0; DOTS],
            dots: vec![[0; 4]; DOTS],
            far: Vec::new(),
            film: Vec::new(),
            is_drawn: false,
            is_used: false,
            masks,
            next: Box::default(),
            now,
            play: Play::new(language, clock),
            points: vec![[u8::MAX; 4]; usize::from(WIDTH).saturating_mul(HEIGHT.into())],
            rest: [0; 2],
            screen,
            shown: Box::default(),
            sound: None,
            step: Step::None,
        };
        own.run(BEGIN, 1);
        let _start = own.listen();
        own
    }

    /// Get a note of the last tone: its frequency in Hz and its time in ms.
    pub fn note(&self, place: usize) -> (u16, u16) {
        self.sound.and_then(|own| own.tone.notes().get(place).copied()).unwrap_or_default()
    }

    /// Draw the `boxes` of the scene that is shown.
    fn paint(&mut self, boxes: &Boxes) {
        for own in boxes.iter() {
            let Window { from: [left, top], size: [width, height] } = own;
            let end = left.saturating_add(width);
            for x in (left..end).step_by(COLUMNS.into()) {
                let columns = end.saturating_sub(x).min(COLUMNS);
                self.part(Window { from: [x, top], size: [columns, height] });
            }
        }
    }

    /// Draw a part that fits into the strip.
    fn part(&mut self, window: Window) {
        for group in self.shown.groups() {
            let mut strip = Strip::new(window, &mut self.dots, &mut self.depth);
            let Some(lens) = group.lens else {
                shapes(&group, &mut strip, &self.masks, self.album);
                continue;
            };
            let Some(own) = lens.window(window) else { continue };
            let count = points(own).saturating_cast();
            self.film.resize(count, [0; 4]);
            self.far.resize(count, u8::MAX);
            let mut film = Strip::new(own, &mut self.film, &mut self.far);
            film.clear(&lens);
            shapes(&group, &mut film, &self.masks, self.album);
            strip.lens(&lens, &film);
        }
        let Window { from: [left, top], size: [width, height] } = window;
        let rows = self.points.chunks_exact_mut(WIDTH.into()).skip(top.into()).take(height.into());
        for (line, row) in rows.enumerate() {
            let places = row.iter_mut().skip(left.into()).take(width.into());
            // The rightmost column comes first in the strip.
            // nonzero: a box has at least one line.
            let dots = self.dots.iter().skip(line).step_by(height.into()).take(width.into());
            for (into, &[blue, green, red, _]) in places.rev().zip(dots) {
                *into = [red, green, blue, u8::MAX];
            }
        }
    }

    /// Get the machine.
    pub const fn play(&mut self) -> &mut Play { &mut self.play }

    /// Get the points of the picture.
    pub fn points(&self) -> &[Point] { &self.points }

    /// Let `millis` pass for the display, and `pace` times as much for the
    /// machine.
    pub fn run(&mut self, millis: u32, pace: u32) {
        for _ in 0..millis {
            self.now = self.now.after(1);
            let steps = if self.calm > 0 { pace.min(1) } else { pace };
            self.calm = self.calm.saturating_sub(1);
            for _ in 0..steps {
                self.play.step();
            }
            let [display, machine] = self.rest;
            self.rest = [display.saturating_add(1), machine.saturating_add(steps)];
            if self.rest[0] >= PERIOD || self.rest[1] >= MOST {
                self.exchange();
            }
        }
    }

    /// Follow a touch.
    pub fn touch(&mut self, event: Event) {
        self.is_used = matches!(event, Event::Finger(_));
        self.screen.touch(self.now, event, &self.shown, &mut self.client);
    }
}

/// Number of the version in a `text`.
fn number(text: &str) -> u8 { text.parse().unwrap_or_default() }

/// Draw a group of shapes into its strip.
fn shapes(group: &Group<'_>, strip: &mut Strip<'_>, masks: &[u8], album: Option<&Album<'_>>) {
    for shape in group.shapes {
        // A picture that is not there leaves its place as it is.
        let _is_drawn = shape.draw(strip, masks, album);
    }
}
