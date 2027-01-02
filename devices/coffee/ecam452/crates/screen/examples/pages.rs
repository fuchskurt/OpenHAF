//! Draws each page of the display into a PNG, or the pictures of a demo film:
//! `pages <folder> [flash.bin [film]]`.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]
#![feature(const_trait_impl, integer_casts)]

use core::error::Error;
use ecam_display::{exchange::Message, trial::Program, update::REQUEST};
use ecam_messages::{
    drink::{Drink, Extra},
    name::Name,
    recipe::{Key as Recipe, Order, Profile, Shift, Size},
    request::{ANSWER, Greeting, Outcome, STATE, VALUES, VERSION},
    setting::{Beans, Choices, Comfort, Favourites, Language, Level, Radio, Roast, Setting, Switches as Flags, User},
    state::{Display, Function, Measures, State, Step, Switches},
    values::Values,
};
use ecam_model::{
    checksum::Software,
    observation::Accessory,
    time::Millis,
    view::{Alarm, Alarms, Question},
};
use ecam_pictures::{album::Album, canvas::Strip, layer::Window};
use ecam_screen::{
    action::Key,
    client::{Client, Vitals},
    draw::{
        face::{POINTS, unpack},
        scene::{Colour, HEIGHT, Scene, Shape, WIDTH},
    },
    input::touch::Event,
    screen::Screen,
};
use std::{
    env,
    fs::{self, File, create_dir_all},
    io::BufWriter,
    path::PathBuf,
};

/// Touches from any page to the information.
const INFORMATION: [Touch; 4] =
    [Touch::Key(Key::Hot), Touch::Swipe([240, 4], [240, 150], 750), Touch::Tap(120, 280), Touch::Tap(240, 240)];

/// Touches beginning with the hot drinks, each with the name of its page.
const TOUR: [(Touch, &str); 95] = [
    (Touch::Key(Key::Hot), "02-hot"),
    (Touch::Swipe([300, 150], [140, 150], 60), "03-hot-moving"),
    (Touch::Swipe([300, 150], [60, 150], 700), ""),
    (Touch::Swipe([240, 316], [240, 180], 700), "04-hot-six"),
    (Touch::Swipe([300, 150], [200, 150], 90), "05-hot-six-moving"),
    (Touch::Swipe([300, 150], [200, 150], 700), "06-hot-six-2"),
    (Touch::Key(Key::Hot), "07-all"),
    (Touch::Key(Key::Cold), "08-cold-six"),
    (Touch::Key(Key::ToGo), "09-to-go-six"),
    (Touch::Key(Key::Favourites), "10-favourites-six"),
    (Touch::Swipe([240, 316], [240, 180], 700), "11-favourites"),
    (Touch::Key(Key::Cold), "12-cold"),
    (Touch::Swipe([330, 160], [180, 160], 8_500), "12-cold-drops"),
    (Touch::Swipe([150, 160], [300, 160], 700), ""),
    (Touch::Key(Key::ToGo), "13-to-go"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Tap(240, 150), "14-recipe-coffee"),
    (Touch::Tap(260, 180), ""),
    (Touch::Tap(260, 180), ""),
    (Touch::Tap(260, 180), ""),
    (Touch::Tap(260, 180), ""),
    (Touch::Tap(260, 180), "15-recipe-powder"),
    (Touch::Key(Key::Favourites), ""),
    (Touch::Swipe([300, 150], [150, 150], 700), ""),
    (Touch::Tap(240, 150), "16-recipe-milk"),
    (Touch::Tap(432, 280), "17-amounts"),
    (Touch::Swipe([300, 130], [360, 130], 700), "17-amounts-more"),
    (Touch::Tap(20, 20), "17-recipe-edited"),
    (Touch::Tap(120, 280), "18-failure"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Swipe([240, 316], [240, 180], 700), ""),
    (Touch::Swipe([300, 150], [60, 150], 700), ""),
    (Touch::Swipe([300, 150], [60, 150], 700), "19-hot-six-3"),
    (Touch::Tap(392, 230), "20-recipe-tea"),
    (Touch::Pull([4, 160], [180, 160]), "20-gesture"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(340, 176), "20-teas"),
    (Touch::Tap(20, 20), ""),
    (Touch::Key(Key::Hot), ""),
    (Touch::Swipe([300, 150], [60, 150], 700), ""),
    (Touch::Tap(80, 100), "21-recipe-pot"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Swipe([240, 316], [240, 180], 700), ""),
    (Touch::Swipe([240, 4], [240, 150], 700), "22-panel"),
    (Touch::Swipe([240, 316], [240, 150], 700), ""),
    (Touch::Swipe([240, 4], [240, 150], 700), ""),
    (Touch::Tap(120, 280), "22-menu"),
    (Touch::Tap(80, 100), "23-care"),
    (Touch::Tap(80, 100), "24-ask-rinse"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 100), "25-ask-cleaning"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(400, 100), "26-ask-descaling"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(80, 240), "27-ask-filter"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 240), "28-ask-emptying"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(400, 240), "29-ask-removal"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 100), "30-settings"),
    (Touch::Tap(240, 80), "31-temperature"),
    (Touch::Tap(20, 20), ""),
    (Touch::Swipe([240, 280], [240, 100], 2_500), "32-settings-end"),
    (Touch::Tap(240, 130), "35-tones"),
    (Touch::Tap(120, 280), "36-sounds"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(400, 100), "37-profiles"),
    (Touch::Tap(440, 80), "38-letters"),
    (Touch::Tap(60, 300), "39-signs"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(80, 240), "40-beans"),
    (Touch::Tap(440, 130), "41-blend"),
    (Touch::Tap(120, 280), "42-test"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 240), "43-information"),
    (Touch::Tap(440, 110), "43-ask-filter"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(100, 230), "44-chore-grounds"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(400, 230), "44-chore-tank"),
    (Touch::Tap(20, 20), ""),
    (Touch::Swipe([300, 150], [170, 150], 30), "45-information-moving"),
    (Touch::Swipe([300, 150], [290, 150], 700), "46-information-drinks"),
    (Touch::Swipe([300, 150], [150, 150], 700), "47-information-consumption"),
    (Touch::Swipe([300, 150], [150, 150], 700), "48-information-cleanings"),
    (Touch::Swipe([300, 150], [150, 150], 700), "49-information-boards"),
    (Touch::Swipe([300, 150], [150, 150], 700), "49-information-measurements"),
    (Touch::Key(Key::Hot), ""),
];

/// Alarms in the order of their weight.
const ALARMS: [Alarm; 17] = [
    Alarm::BoilerSensor,
    Alarm::Service,
    Alarm::TankMissing,
    Alarm::WaterLow,
    Alarm::GroundsFull,
    Alarm::BrewUnitMissing,
    Alarm::BrewUnit,
    Alarm::WaterCircuit,
    Alarm::Waiting,
    Alarm::BeansEmpty,
    Alarm::TooFine,
    Alarm::TooMuchCoffee,
    Alarm::MilkDirty,
    Alarm::Descale,
    Alarm::Filter,
    Alarm::Storage,
    Alarm::Module,
];

/// Time in ms from one picture of the demo film to the next one.
const FRAME: u32 = 50;

/// Columns of a strip.
const STRIP: u16 = 48;

/// Result of a step.
type Done = Result<(), Box<dyn Error>>;

/// Touch of the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Touch {
    /// Key beside it.
    Key(Key),
    /// Finger that goes from a place to another one and stays.
    Pull([u16; 2], [u16; 2]),
    /// Way of a finger, and the time in ms after which the page is drawn.
    Swipe([u16; 2], [u16; 2], u32),
    /// Place.
    Tap(u16, u16),
}

/// Display with a machine that is played.
struct Player {
    /// Parts of the flash.
    album:  Option<&'static Album<'static>>,
    /// Client.
    client: Client,
    /// Number of the next picture of the demo film, `None` for single pages.
    film:   Option<u32>,
    /// Folder of the pictures.
    folder: PathBuf,
    /// Time.
    now:    Millis,
    /// Drawing.
    scene:  Box<Scene>,
    /// Display.
    screen: Screen,
    /// State of the machine.
    state:  State,
}

impl Player {
    /// Answer as the power board does.
    fn answer(&self, request: &Message) -> Message {
        let content = match request.kind() {
            1 => Greeting { firmware: [0, 2, 0], reset: 0, version: VERSION }.bytes().to_vec(),
            9 => {
                let key = request.content().as_array().and_then(|&bytes| Recipe::from_bytes(bytes));
                let order = key.map(|own| Order { key: own, recipe: own.drink.given(own.size) });
                order.map_or_else(Vec::new, |own| [vec![Outcome::Done.code()], own.bytes().to_vec()].concat())
            },
            8 if self.film.is_none() => vec![Outcome::Accessory.code()],
            0 | 0xC2 => return message(STATE, 1, &self.state.bytes()),
            _ => vec![Outcome::Done.code()],
        };
        message(request.kind() | ANSWER, request.tag(), &content)
    }

    /// Whether a text from a font of the flash ends with an ellipsis.
    fn is_cut(&self) -> bool {
        self.scene.shapes().iter().any(|shape| {
            let Shape::Letter(letter) = *shape else { return false };
            let Some(font) = self.album.and_then(|album| album.find(letter.font)) else { return false };
            let Some((&[low, high, _, _], rest)) = font.bytes.split_first_chunk::<4>() else { return false };
            let count = u16::from_le_bytes([low, high]);
            let begin = u32::from(count).saturating_mul(12).saturating_add(4);
            rest.as_chunks::<12>().0.iter().take(count.into()).any(|&[first, second, _, _, _, _, _, _, place @ ..]| {
                let offset = begin.saturating_add(u32::from_le_bytes(place));
                u16::from_le_bytes([first, second]) == 0x2026 && offset == letter.offset
            })
        })
    }

    /// Let the time pass with blocks of the power board.
    fn run(&mut self, millis: u32) {
        for time in (0..millis).step_by(10) {
            if let Some(number) = self.film
                && time.is_multiple_of(FRAME)
            {
                self.screen.draw(self.now, &self.client, &mut self.scene);
                self.film = number.checked_add(1);
                assert!(self.save(&format!("{number:04}")).is_ok(), "the folder takes a picture");
            }
            self.now = self.now.after(10);
            let request = self.client.next(self.now);
            let answer = self.answer(&request);
            let _has_changed = self.client.receive(self.now, &answer);
            self.screen.update(self.now, &mut self.client);
        }
        self.screen.draw(self.now, &self.client, &mut self.scene);
    }

    /// Write the display into a file.
    ///
    /// # Errors
    ///
    /// Returns an error if the page has too many shapes or a text without room,
    /// or if the file cannot be written.
    fn save(&self, name: &str) -> Result<(), Box<dyn Error>> {
        if self.scene.is_full() || self.is_cut() {
            return Err(format!("{name} has too many shapes or a text without room").into());
        }
        let points = paint(&self.scene, self.album);
        let file = BufWriter::new(File::create(self.folder.join(name).with_extension("png"))?);
        let mut encoder = png::Encoder::new(file, WIDTH.into(), HEIGHT.into());
        encoder.set_color(png::ColorType::Rgb);
        encoder.write_header()?.write_image_data(&points)?;
        Ok(())
    }

    /// Send values.
    fn send(&mut self, first: u16, values: &[u32]) {
        let mut content = Values::new();
        assert!(content.add(first, values.iter().copied()), "room");
        let _has_changed = self.client.receive(self.now, &message(VALUES, 1, content.as_slice()));
    }

    /// Show a state after the camera has found its film.
    fn show(&mut self, name: &str, state: State) -> Result<(), Box<dyn Error>> {
        self.state = state;
        self.run(1_000);
        if name.is_empty() { Ok(()) } else { self.save(name) }
    }

    /// Send a request of the radio module.
    fn talk(&mut self, content: &[u8]) {
        let _has_changed = self.client.receive(self.now, &message(REQUEST, 7, content));
    }

    /// Tell the display a touch.
    fn tell(&mut self, event: Event) { self.screen.touch(self.now, event, &self.scene, &mut self.client); }

    /// Touch the display or a key beside it.
    fn touch(&mut self, touch: Touch) {
        match touch {
            Touch::Key(key) => self.tell(Event::Key(key)),
            Touch::Swipe(from, to, after) => {
                for step in 0..=6_u16 {
                    let place = from.into_iter().zip(to).map(|(one, next)| {
                        let way = i32::from(next).saturating_sub(one.into()).saturating_mul(step.into());
                        one.saturating_add_signed(way.checked_div(6).unwrap_or_default().saturating_cast())
                    });
                    let mut own = place.clone();
                    self.tell(Event::Finger([(); 2].map(|()| own.next().unwrap_or_default())));
                    self.run(10);
                }
                self.tell(Event::Gone);
                self.run(after);
                return;
            },
            Touch::Pull(from, to) => {
                self.tell(Event::Finger(from));
                self.tell(Event::Finger(to));
            },
            Touch::Tap(x, y) => {
                self.tell(Event::Finger([x, y]));
                self.tell(Event::Gone);
            },
        }
        // A touch right after another one can be meant for the page before.
        self.run(750);
    }
}

/// Draw the shapes as the board does, strip by strip, and turn the picture
/// back. Returns red, green and blue.
fn paint(scene: &Scene, album: Option<&Album<'_>>) -> Vec<u8> {
    let mut masks = vec![0; POINTS];
    unpack(&mut masks);
    let (width, height) = (usize::from(WIDTH), usize::from(HEIGHT));
    let mut columns = vec![Vec::new(); width];
    for left in (0..WIDTH).step_by(STRIP.into()) {
        let area = Window { from: [left, 0], size: [STRIP, HEIGHT] };
        let size = usize::from(STRIP).saturating_mul(height);
        let (mut dots, mut depth) = (vec![[0; 4]; size], vec![0; size]);
        let mut strip = Strip::new(area, &mut dots, &mut depth);
        for group in scene.groups() {
            let Some(lens) = group.lens else {
                for shape in group.shapes {
                    let _is_drawn = shape.draw(&mut strip, &masks, album);
                }
                continue;
            };
            let Some(window) = lens.window(area) else { continue };
            let count = window.size.into_iter().map(usize::from).fold(1, usize::saturating_mul);
            let (mut own_dots, mut own_depth) = (vec![[0; 4]; count], vec![u8::MAX; count]);
            let mut own = Strip::new(window, &mut own_dots, &mut own_depth);
            own.clear(&lens);
            for shape in group.shapes {
                let _is_drawn = shape.draw(&mut own, &masks, album);
            }
            strip.lens(&lens, &own);
        }
        let points: Vec<u16> = strip.points().collect();
        let places = (left..left.saturating_add(STRIP)).rev().map(usize::from);
        for (x, column) in places.zip(points.chunks(height.max(1))) {
            if let Some(into) = columns.get_mut(x) {
                *into = column.iter().flat_map(|&point| Colour::from_bits(point).parts()).collect();
            }
        }
    }
    let lines = (0..height)
        .flat_map(|y| columns.iter().filter_map(move |column: &Vec<u8>| column.as_chunks::<3>().0.get(y)).flatten());
    lines.copied().collect()
}

/// Create a message.
fn message(kind: u8, tag: u8, content: &[u8]) -> Message { Message::new(kind, tag, content).unwrap_or(Message::NONE) }

/// Get alarms.
fn alarms(all: &[Alarm]) -> Alarms {
    let mut alarms = Alarms::default();
    for &alarm in all {
        alarms.set(alarm, true);
    }
    alarms
}

/// Play the demo film: standby, switching on, a latte macchiato with the brew
/// unit, a cold glass, the quick settings, the menu and the information.
fn draw_demo(player: &mut Player, ready: State, language: Language) {
    player.state = State { function: Function::Standby, ..ready };
    player.run(1_500);
    send_tiles(player, language);
    player.film = Some(0);
    player.run(1_500);
    for boiler in (300..=1_000_u16).step_by(50) {
        let measures = Measures { boiler, ..ready.measures };
        player.state = State { function: Function::SwitchOn, measures, step: Step::Heat, ..ready };
        player.run(130);
    }
    player.state = ready;
    player.run(1_200);
    player.touch(Touch::Swipe([330, 150], [190, 150], 1_500));
    player.touch(Touch::Tap(240, 150));
    player.run(900);
    player.touch(Touch::Tap(120, 280));
    let making = State { drink: Drink::new(9), function: Function::Drink, ..ready };
    // Each step with its tenths of a second, the coffee, the milk and the place
    // of the brew unit.
    for (step, length, coffee, milk, place) in [
        (Step::Milk, 32_u16, [0_u16, 0], [0_u16, 320], [0_u16, 0]),
        (Step::Grind, 20, [0, 0], [320, 320], [0, 0]),
        (Step::Move, 28, [0, 0], [320, 320], [0, 444]),
        (Step::Brew, 34, [0, 60], [320, 320], [444, 444]),
        (Step::More, 15, [60, 60], [320, 320], [444, 444]),
        (Step::Finish, 28, [60, 60], [320, 320], [444, 0]),
        (Step::Finish, 11, [60, 60], [320, 320], [0, 0]),
    ] {
        for part in 0..length {
            let at = |[begin, end]: [u16; 2]| {
                let way = i32::from(end).saturating_sub(begin.into()).saturating_mul(part.into());
                begin.saturating_add_signed(way.checked_div(length.into()).unwrap_or_default().saturating_cast())
            };
            let measures = Measures {
                coffee: at(coffee),
                milk: at(milk),
                ordered: [60, 320, 0],
                position: at(place),
                ..ready.measures
            };
            player.state = State { measures, step, ..making };
            player.run(100);
        }
    }
    player.state = ready;
    player.run(500);
    player.touch(Touch::Key(Key::Cold));
    player.run(300);
    player.touch(Touch::Swipe([330, 150], [190, 150], 5_000));
    for (touch, time) in [
        (Touch::Swipe([240, 4], [240, 150], 700), 200),
        (Touch::Tap(120, 280), 100),
        (Touch::Tap(240, 240), 1_300),
        (Touch::Swipe([300, 150], [150, 150], 700), 700),
        (Touch::Swipe([300, 150], [150, 150], 700), 900),
    ] {
        player.touch(touch);
        player.run(time);
    }
}

/// Show the alarms.
fn draw_alarms(player: &mut Player, ready: State, language: Language) -> Done {
    player.show("50-alarm", State { alarms: alarms(&[Alarm::GroundsFull]), ..ready })?;
    player.show("51-alarm-long", State { alarms: alarms(&[Alarm::Module]), ..ready })?;
    player.state = State { alarms: alarms(&ALARMS), fault: 0x29, ..ready };
    player.run(50);
    player.touch(Touch::Tap(240, 308));
    for name in ["52-alarms-1", "53-alarms-2", "54-alarms-3", "55-alarms-4", "56-alarms-5", "57-alarms-6"] {
        player.save(name)?;
        player.touch(Touch::Swipe([240, 280], [240, 120], 2_500));
    }
    for touch in INFORMATION {
        player.touch(touch);
    }
    player.state.switches.is_water_low = true;
    for (number, values) in [(20, &[100, 0, 100][..]), (30, &[100]), (1_007, &[4])] {
        player.send(number, values);
    }
    player.run(1_000);
    player.save("58-information-due")?;
    send_values(player, language);
    let fittings = ready.switches;
    let out = Switches { has_container: false, has_tank: false, ..fittings };
    player.show("59-information-missing", State { switches: out, ..ready })?;
    for (place, name) in [(Touch::Tap(80, 230), "59-chore-grounds-in"), (Touch::Tap(400, 230), "59-chore-tank-in")] {
        player.touch(place);
        player.run(800);
        player.save(name)?;
        player.touch(Touch::Tap(20, 20));
        player.run(1_000);
    }
    let unknown = Measures { left: 0, ..ready.measures };
    player.show("59-information-unknown", State { measures: unknown, ..ready })?;
    player.touch(Touch::Key(Key::Hot));
    Ok(())
}

/// Show the display without a power board that fits.
fn draw_others(player: &mut Player) -> Done {
    for (pause, name) in [(600, "91-no-link-short"), (20_000, "92-no-link")] {
        player.now = player.now.after(pause);
        player.screen.draw(player.now, &player.client, &mut player.scene);
        player.save(name)?;
    }
    let old = Greeting { firmware: [0, 2, 0], reset: 0, version: 2 };
    let _has_changed = player.client.receive(player.now, &Message::NONE);
    let hello = player.client.next(player.now);
    let _is_known = player.client.receive(player.now, &message(1 | ANSWER, hello.tag(), &old.bytes()));
    player.screen.draw(player.now, &player.client, &mut player.scene);
    player.save("93-other-version")?;
    player.client.take_panel(false);
    player.screen.draw(player.now, &player.client, &mut player.scene);
    player.save("94-touch-panel")
}

/// Show the programs and their questions.
fn draw_programs(player: &mut Player, ready: State) -> Done {
    let brewing = State { drink: Drink::new(8), function: Function::Drink, progress: 42, step: Step::Brew, ..ready };
    player.show("60-drink", brewing)?;
    for (boiler, name) in [(300, "61-drink-heat-1"), (600, "61-drink-heat-2"), (940, "61-drink-heat-3")] {
        let measures = Measures { boiler, coffee: 0, milk: 0, target: 960, water: 0, ..ready.measures };
        player.show(name, State { drink: Drink::new(8), measures, step: Step::Heat, ..brewing })?;
    }
    player.state = State { drink: Drink::new(8), step: Step::Move, ..brewing };
    player.run(500);
    let warm = Measures { boiler: 900, coffee: 0, milk: 0, target: 1_050, water: 0, ..ready.measures };
    player.show("61-drink-warm", State { drink: Drink::new(8), measures: warm, step: Step::Heat, ..brewing })?;
    player.show("61-drink-grind", State { drink: Drink::new(1), progress: 4, step: Step::Grind, ..brewing })?;
    player.show("62-drink-water", State { drink: Drink::new(33), progress: 100, step: Step::Water, ..brewing })?;
    player.show("63-drink-more", State { progress: 90, step: Step::More, ..brewing })?;
    for (name, function, step) in [
        ("64-switch-on", Function::SwitchOn, Step::Heat),
        ("65-switch-off", Function::SwitchOff, Step::Rinse),
        ("66-descaling", Function::Descaling, Step::Descale),
        ("67-start", Function::Start, Step::None),
        ("68-cleaning", Function::Cleaning, Step::Rinse),
        ("69-restore", Function::Restore, Step::Store),
    ] {
        player.show(name, State { function, progress: 30, step, ..ready })?;
    }
    for (name, function, question) in [
        ("70-confirm-descaling", Function::Descaling, Question::Confirm),
        ("71-fill", Function::Descaling, Question::FillTank),
        ("72-empty", Function::Emptying, Question::EmptyTank),
        ("73-place-cup", Function::Drink, Question::PlaceCup),
        ("74-take-cup", Function::Rinse, Question::TakeCup),
        ("75-refresh", Function::SwitchOn, Question::Refresh),
        ("76-coffee", Function::Drink, Question::Coffee),
        ("77-brew-unit", Function::Missing, Question::BrewUnit),
        ("78-refit", Function::Drink, Question::Refit),
        ("79-done", Function::Descaling, Question::Done),
        ("80-removal", Function::Removal, Question::Confirm),
        ("81-first-filling", Function::Filling, Question::FillTank),
    ] {
        let drink = (function == Function::Drink).then(|| Drink::new(9)).flatten();
        let alarms = alarms(if question == Question::Coffee { &[Alarm::Waiting] } else { &[] });
        player.show(name, State { alarms, drink, function, question: Some(question), step: Step::Wait, ..ready })?;
    }
    player.show("82-powder", State { drink: Drink::new(1), question: Some(Question::Coffee), ..brewing })?;
    player.show("83-drink-water", State { question: Some(Question::FillTank), ..brewing })?;
    let descaling = State { function: Function::Descaling, ..ready };
    player.show("84-refit-spout", State { question: Some(Question::Refit), ..descaling })?;
    let open = State { switches: Switches { has_tank: true, ..Switches::default() }, ..ready };
    let waiting = State { function: Function::SwitchOn, question: Some(Question::Refresh), ..open };
    player.show("85-container", waiting)?;
    player.show("90-standby", State { alarms: alarms(&[Alarm::Descale]), function: Function::Standby, ..ready })?;
    for (place, name) in [
        (Touch::Swipe([240, 4], [240, 150], 750), "86-panel-standby"),
        (Touch::Tap(120, 280), "87-menu-standby"),
        (Touch::Tap(80, 100), "88-care-due"),
        (Touch::Tap(400, 100), "89-ask-standby"),
    ] {
        player.touch(place);
        player.save(name)?;
    }
    Ok(())
}

/// Draw the pages.
fn main() -> Done {
    let usage = "pages <folder> [flash.bin [film]]";
    let is_film = env::args_os().nth(3).is_some();
    let folder = PathBuf::from(env::args_os().nth(1).ok_or(usage)?);
    let album = match env::args_os().nth(2) {
        None => None,
        Some(path) => {
            let flash: &'static [u8] = Box::leak(fs::read(path)?.into_boxed_slice());
            let own = Album::open(flash, Box::leak(Box::new(Software))).ok_or("no whole index")?;
            Some(&*Box::leak(Box::new(own)))
        },
    };
    for (name, language) in [("de", Language::German), ("en", Language::English)] {
        draw_all(folder.join(name), language, album, is_film)?;
    }
    Ok(())
}

/// Draw all pages in a `language` into a `folder`, or only the demo film.
fn draw_all(folder: PathBuf, language: Language, album: Option<&'static Album<'static>>, is_film: bool) -> Done {
    create_dir_all(&folder)?;
    let now = Millis::new(1_000);
    let measures = Measures {
        boiler: 954,
        coffee: 0,
        flow: 38,
        frequency: 50,
        heater: 64,
        left: 480,
        milk: 0,
        target: 1_050,
        thickness: 96,
        until_off: 1_500,
        voltage: 231,
        water: 0,
        ..Measures::default()
    };
    let ready = State {
        accessory: Accessory::HotMilk,
        display: Display::Firmware,
        function: Function::Ready,
        measures,
        switches: Switches { has_container: true, has_tank: true, ..Switches::default() },
        ..State::default()
    };
    let mut client = Client::new([0, 4, 0]);
    client.take_panel(true);
    client.tell(Vitals {
        frame:      Some(92),
        heat:       Some(61),
        needs_plug: false,
        pictures:   album.map(Album::version),
        program:    Program::Fast,
        rate:       60,
    });
    let mut screen = Screen::new(now);
    screen.open(album);
    let mut player = Player { album, client, film: None, folder, now, scene: Box::default(), screen, state: ready };
    player.screen.draw(now, &player.client, &mut player.scene);
    // The film has only pictures with a number, in whose order they are shown.
    if !is_film {
        player.save("01-connecting")?;
    }
    player.run(200);
    send_values(&mut player, language);
    player.run(200);
    if is_film {
        draw_demo(&mut player, ready, language);
        return Ok(());
    }
    for (touch, name) in TOUR {
        player.touch(touch);
        if !name.is_empty() {
            player.save(name)?;
        }
    }
    draw_films(&mut player, ready)?;
    draw_hands(&mut player, ready)?;
    draw_unit(&mut player, ready)?;
    draw_ways(&mut player, ready)?;
    draw_alarms(&mut player, ready, language)?;
    draw_programs(&mut player, ready)?;
    draw_updates(&mut player, ready, language)?;
    draw_others(&mut player)
}

/// Show the films of some drinks at several times.
fn draw_films(player: &mut Player, ready: State) -> Done {
    for (number, name) in [(8, "cappuccino"), (9, "latte"), (11, "flat-white"), (1, "espresso"), (3, "coffee")]
        .into_iter()
        .chain([(17, "water"), (28, "cold-brew"), (34, "to-go"), (6, "americano"), (16, "hot-milk")])
    {
        let Some(drink) = Drink::new(number) else { continue };
        let recipe = drink.given(Size::Medium);
        let (milk, water) = match drink.extra() {
            Extra::Milk => (u16::from(recipe.extra).saturating_mul(5), 0),
            Extra::None => (0, 0),
            Extra::Water => (0, u16::from(recipe.extra).saturating_mul(5)),
        };
        let whole = [(Step::Brew, u16::from(recipe.coffee)), (Step::Milk, milk), (Step::Water, water)];
        let measures = Measures { ordered: whole.map(|(_, amount)| amount), ..ready.measures };
        let mut state = State { drink: Some(drink), function: Function::Drink, measures, step: Step::Grind, ..ready };
        player.show(&format!("film-{name}-0"), state)?;
        let order: [usize; 3] = if drink.is_coffee_first() { [0, 2, 1] } else { [1, 0, 2] };
        for (count, (step, most)) in (1_u8..).zip(order.into_iter().filter_map(|place| whole.get(place).copied())) {
            if most == 0 {
                continue;
            }
            state.step = step;
            for part in 0..=40_u16 {
                let amount = most.saturating_mul(part).checked_div(40).unwrap_or_default();
                if step == Step::Brew {
                    state.measures.coffee = amount;
                } else if step == Step::Milk {
                    state.measures.milk = amount;
                } else {
                    state.measures.water = amount;
                }
                state.progress = part.saturating_mul(2).saturating_cast();
                player.state = state;
                player.run(200);
                if part == 20 {
                    player.save(&format!("film-{name}-{count}"))?;
                }
            }
        }
        player.show(&format!("film-{name}-4"), State { step: Step::Finish, ..state })?;
        player.show("", State { step: Step::More, ..state })?;
        // The last drops have to land.
        player.run(1_500);
        player.save(&format!("film-{name}-5"))?;
        player.show("", ready)?;
    }
    Ok(())
}

/// Show the hand movements at several times.
fn draw_hands(player: &mut Player, ready: State) -> Done {
    let waiting = alarms(&[Alarm::Waiting]);
    let open = Switches { has_tank: true, ..Switches::default() };
    let making = State { drink: Drink::new(8), function: Function::Drink, step: Step::Wait, ..ready };
    let care = State { function: Function::Descaling, step: Step::Wait, ..ready };
    for (name, question, state) in [
        ("tank", Question::FillTank, care),
        ("tank-out", Question::EmptyTank, care),
        ("tank-in", Question::Refit, State { switches: Switches::default(), ..making }),
        ("beans", Question::Coffee, State { alarms: waiting, ..making }),
        ("powder", Question::Coffee, making),
        ("brew-unit", Question::Confirm, State { function: Function::Removal, ..care }),
        ("milk-in", Question::Refit, making),
        ("spout-in", Question::Refit, care),
        ("grounds", Question::Refresh, State { alarms: alarms(&[Alarm::GroundsFull]), ..making }),
        ("grounds-in", Question::Refit, State { switches: open, ..making }),
        ("clean-milk", Question::Confirm, State { function: Function::Cleaning, ..care }),
        ("cup", Question::PlaceCup, making),
    ] {
        player.show("", ready)?;
        player.state = State { question: Some(question), ..state };
        for (number, time) in (1_u8..).zip([1_500, 2_000, 2_000, 2_500, 2_500]) {
            player.run(time);
            player.save(&format!("hand-{name}-{number}"))?;
        }
    }
    player.show("", ready)?;
    for (name, x, y) in [("descaler", 400, 100), ("filter", 80, 240), ("circuit", 240, 240)] {
        for touch in [
            Touch::Key(Key::Hot),
            Touch::Swipe([240, 4], [240, 150], 700),
            Touch::Tap(120, 280),
            Touch::Tap(80, 100),
            Touch::Tap(x, y),
        ] {
            player.touch(touch);
        }
        for (number, time) in (1_u8..).zip([700, 2_000, 2_000, 2_500, 2_500]) {
            player.run(time);
            player.save(&format!("hand-{name}-{number}"))?;
        }
    }
    player.touch(Touch::Key(Key::Hot));
    Ok(())
}

/// Show the brew unit as it moves with 110 edges in a second.
fn draw_unit(player: &mut Player, ready: State) -> Done {
    let coffee = State { drink: Drink::new(1), function: Function::Drink, ..ready };
    let [off, on, removal] = [Function::SwitchOff, Function::SwitchOn, Function::Removal].map(|function| State {
        function,
        measures: Measures { boiler: 350, ..ready.measures },
        ..ready
    });
    player.show("", ready)?;
    for (name, state, step, [from, to]) in [
        ("off-1-press", off, Step::Move, [0_u16, 475]),
        ("off-2-heat", off, Step::Heat, [475, 475]),
        ("off-3-rinse", off, Step::Rinse, [475, 475]),
        ("off-4-park", off, Step::Finish, [475, 143]),
        ("on-1-press", on, Step::Move, [143, 475]),
        ("on-2-heat", on, Step::Heat, [475, 475]),
        ("on-3-rinse", on, Step::Rinse, [475, 475]),
        ("on-4-home", on, Step::Finish, [475, 0]),
        ("coffee-1-grind", coffee, Step::Grind, [0, 0]),
        ("coffee-2-press", coffee, Step::Move, [0, 444]),
        ("coffee-3-more", coffee, Step::More, [444, 444]),
        ("coffee-4-home", coffee, Step::Finish, [444, 0]),
        ("removal-1-press", removal, Step::Move, [0, 475]),
        ("removal-2-park", removal, Step::Move, [475, 143]),
    ] {
        if name.contains("-1-") {
            player.show("", ready)?;
        }
        let way = i32::from(to).saturating_sub(from.into());
        // At least 2 s, and 0.45 s longer than the unit moves, as the program
        // does.
        let whole = way.unsigned_abs().saturating_mul(1_000).wrapping_div(110).saturating_add(450).max(2_000);
        for (number, time) in (0..whole).step_by(50).enumerate() {
            let passed = time.saturating_mul(110).wrapping_div(1_000).min(way.unsigned_abs()).saturating_cast();
            let position = if way < 0_i32 { from.saturating_sub(passed) } else { from.saturating_add(passed) };
            let pumped = if step == Step::Rinse { time.wrapping_div(80).saturating_cast() } else { 0 };
            let amount = if matches!(step, Step::Finish | Step::More) { 40 } else { 0 };
            let ordered = [40, 0, 0];
            let measures = Measures { coffee: amount, ordered, position, pumped, ..state.measures };
            player.state = State { measures, step, ..state };
            player.run(50);
            if number.is_multiple_of(10) {
                player.save(&format!("unit-{name}-{}", number.wrapping_div(10)))?;
            }
        }
    }
    player.show("", ready)
}

/// Show how the camera goes from one film to the next one, and a film that
/// changes again on its way.
fn draw_ways(player: &mut Player, ready: State) -> Done {
    let full = Measures { coffee: 60, milk: 320, ordered: [60, 320, 0], ..ready.measures };
    let latte = State { drink: Drink::new(9), function: Function::Drink, measures: full, ..ready };
    let milky = State { measures: Measures { coffee: 0, ..full }, ..latte };
    let pressed = State { measures: Measures { position: 444, ..full }, ..latte };
    let cold = Measures { boiler: 500, ordered: [40, 0, 0], target: 1_050, ..ready.measures };
    let empty = State { drink: Drink::new(1), function: Function::Drink, measures: cold, ..ready };
    let high = Measures { boiler: 700, position: 475, pumped: 40, target: 1_050, ..ready.measures };
    let on = State { function: Function::SwitchOn, measures: high, ..ready };
    let way = |state: State, step: Step| State { step, ..state };
    for (name, from, to, back) in [
        ("vessel-mill", way(milky, Step::Milk), way(milky, Step::Grind), None),
        ("mill-unit", way(milky, Step::Grind), way(milky, Step::Move), None),
        ("unit-vessel", way(pressed, Step::Move), way(pressed, Step::Brew), None),
        ("vessel-coil", way(empty, Step::None), way(empty, Step::Heat), None),
        ("coil-vessel", way(empty, Step::Heat), way(empty, Step::Brew), None),
        ("coil-unit", way(on, Step::Heat), way(on, Step::Move), None),
        ("unit-bowl", way(on, Step::Move), way(on, Step::Rinse), None),
        ("bowl-unit", way(on, Step::Rinse), way(on, Step::Finish), None),
        ("back-early", way(milky, Step::Milk), way(milky, Step::Grind), Some((350, way(milky, Step::Milk)))),
        ("back-late", way(pressed, Step::Move), way(pressed, Step::Brew), Some((500, way(pressed, Step::Move)))),
        ("short-step", way(milky, Step::Milk), way(milky, Step::Move), Some((90, way(milky, Step::Brew)))),
    ] {
        player.show("", ready)?;
        player.state = from;
        player.run(1_500);
        for time in (0..1_200_u32).step_by(50) {
            player.state = back.filter(|&(begin, _)| time >= begin).map_or(to, |(_, last)| last);
            player.run(50);
            player.save(&format!("way-{name}-{time:04}"))?;
        }
    }
    player.show("", ready)
}

/// Show the updates and the tiles.
fn draw_updates(player: &mut Player, ready: State, language: Language) -> Done {
    let turn = Touch::Swipe([300, 150], [150, 150], 700);
    let entry = |stage: u8, percent: u8| [stage, percent, 0, 3, 0, 0, 4, 0];
    for (name, place, own) in [
        ("95-update-announced", 1_u8, entry(2, 0)),
        ("96-update-module", 0, entry(3, 42)),
        ("97-update-done", 1, entry(4, 0)),
        ("98-update-failed", 2, entry(5, 0)),
    ] {
        let mut content = vec![0xF6, 3];
        content.extend((0..4_u8).flat_map(|number| if number == place { own } else { [0; 8] }));
        player.talk(&content);
        player.show(name, ready)?;
    }
    player.touch(Touch::Tap(80, 280));
    // A firmware and new pictures wait.
    let waiting = [0_u8, 1, 2, 3].map(|number| if number == 1 { entry(1, 0) } else { [0; 8] });
    player.talk(&[[0xF6, 3].as_slice(), waiting.as_flattened()].concat());
    player.talk(&[0xF6, 7]);
    for touch in INFORMATION.into_iter().chain([(); 4].map(|()| turn)) {
        player.touch(touch);
    }
    player.save("98-information-waiting")?;
    player.talk(&[[0xF6, 3].as_slice(), &[0; 32]].concat());
    player.touch(Touch::Key(Key::Hot));
    player.state = State { function: Function::Standby, ..ready };
    player.talk(&[0xF6, 1, 0, 1, 0xCE, 1, 4, 1, 1]);
    player.show("99-standby-time", player.state)?;
    send_tiles(player, language);
    player.show("99-standby-tiles", player.state)?;
    player.touch(Touch::Pull([240, 4], [240, 90]));
    player.save("99-standby-gesture")?;
    player.tell(Event::Gone);
    player.touch(Touch::Key(Key::Hot));
    player.touch(Touch::Swipe([300, 150], [200, 150], 90));
    player.save("99-standby-tiles-moving")?;
    player.run(700);
    player.save("99-standby-tiles-2")?;
    player.touch(Touch::Swipe([300, 150], [100, 150], 700));
    player.show("99-standby-tiles-3", State { alarms: alarms(&[Alarm::Descale]), ..player.state })?;
    for _ in 0..2_u8 {
        player.touch(Touch::Swipe([200, 150], [400, 150], 700));
    }
    player.touch(Touch::Tap(360, 170));
    player.save("99-standby-question")
}

/// Send the time and the tiles of Home Assistant.
fn send_tiles(player: &mut Player, language: Language) {
    // What the radio module sends for these entities.
    let german = [
        (0, 1, 1, 0, "Wohnzimmer", "on", ""),
        (1, 0, 0, 15, "Sonne, Wolken", "4,2", "°C"),
        (2, 0, 0, 6, "Waschmaschine", "23", "min"),
        (3, 2, 0, 1, "Steckdose Werkstatt", "off", ""),
        (4, 0, 3, 2, "Fenster Bad", "offen", ""),
        (5, 1, 0, 7, "Abend", "Szene", ""),
        (6, 1, 0, 8, "Rollladen Süd", "offen", ""),
        (7, 0, 0, 10, "Solarleistung", "2840", "W"),
        (8, 0, 0, 5, "Luftfeuchte Bad", "61", "%"),
        (9, 1, 1, 9, "Lüfter", "on", ""),
        (10, 0, 0, 12, "Flur", "ruhig", ""),
        (11, 1, 0, 0, "Terrasse", "off", ""),
        (12, 0, 1, 11, "Zuhause", "da", ""),
        (13, 2, 0, 3, "Garage", "zu", ""),
        (14, 0, 0, 13, "Müll", "morgen", ""),
    ];
    let english = [
        (0, 1, 1, 0, "Living room", "on", ""),
        (1, 0, 0, 15, "Sun, clouds", "4.2", "°C"),
        (2, 0, 0, 6, "Washing machine", "23", "min"),
        (3, 2, 0, 1, "Workshop socket", "off", ""),
        (4, 0, 3, 2, "Bathroom window", "open", ""),
        (5, 1, 0, 7, "Evening", "Scene", ""),
        (6, 1, 0, 8, "South blind", "open", ""),
        (7, 0, 0, 10, "Solar power", "2840", "W"),
        (8, 0, 0, 5, "Bathroom humidity", "61", "%"),
        (9, 1, 1, 9, "Fan", "on", ""),
        (10, 0, 0, 12, "Hall", "clear", ""),
        (11, 1, 0, 0, "Terrace", "off", ""),
        (12, 0, 1, 11, "Home", "home", ""),
        (13, 2, 0, 3, "Garage", "closed", ""),
        (14, 0, 0, 13, "Waste", "tomorrow", ""),
    ];
    let tiles = if language == Language::German { german } else { english };
    for (place, touch, flags, symbol, name, value, unit) in tiles {
        let mut content = vec![0xF6, 2, place, touch, flags, symbol];
        for text in [name, value, unit] {
            content.push(text.len().saturating_cast());
            content.extend(text.bytes());
        }
        player.talk(&content);
    }
    player.talk(&[0xF6, 1, 0, 1, 0xCE, 1, 4, 1, 1]);
}

/// Send settings and counters.
fn send_values(player: &mut Player, language: Language) {
    let name = |text: &str| Name::new(text).unwrap_or_default();
    let drinks = [1, 8, 9, 18, 22, 34, 50].into_iter().filter_map(Drink::new);
    let favourites = drinks.fold(Favourites::default(), Favourites::toggled);
    let [first, second, third, fourth] = [0, 1, 2, 3].map(|number| Profile::new(number).unwrap_or_default());
    let places = [0, 1, 2, 3].map(|number| Level::new(number).unwrap_or_default());
    let roast = Beans {
        cup:         None,
        dial:        Level::new(4).unwrap_or_default(),
        name:        name("Röstung Nr. 7"),
        roast:       Roast::Medium,
        shift:       Shift::Stronger,
        temperature: Level::new(2),
    };
    let beans = [roast, Beans { name: name("Brasil Santos"), ..Beans::default() }, Beans::default(), Beans::default()];
    for setting in places.into_iter().zip(beans).map(|(place, own)| Setting::Beans(place, own)).chain([
        Setting::Choices(Choices {
            beans: Level::new(0),
            comfort: Comfort { language, ..Comfort::default() },
            ..Choices::default()
        }),
        Setting::User(first, User { favourites, name: name("Anna") }),
        Setting::User(second, User { favourites, name: name("Großmütterchen") }),
        Setting::User(third, User::default()),
        Setting::User(fourth, User::default()),
        Setting::Hardness(Level::new(3).unwrap_or_default()),
        Setting::Temperature(Level::new(1).unwrap_or_default()),
        Setting::AutoOff(Level::new(1).unwrap_or_default()),
        Setting::Radio(Radio::Remote),
        Setting::Switches(Flags { has_filter: true, has_tones: true, is_saving: true }),
    ]) {
        let (number, values, count) = setting.values();
        player.send(number, values.get(..count).unwrap_or_default());
    }
    for (number, values) in [
        (20, &[34, 9, 61][..]),
        (30, &[88]),
        (60, &[0x15]),
        (1_002, &[12, 3_512_345, 9, 0, 0, 0]),
        (1_010, &[310, 0, 0, 2_204, 41]),
        (2_000, &[1_834, 2_411, 96, 33, 0]),
        (4_000, &[77, 0, 1_204, 513]),
        (7_026, &[140, 3]),
        (8_000, &[123_456, 212_345, 65_432, 1_203, 812_345, 12]),
    ] {
        player.send(number, values);
    }
}
