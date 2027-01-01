//! Draws each page of the display into a PNG: `pages <folder>`.
#![expect(clippy::non_ascii_literal, reason = "the display shows German texts")]
#![feature(const_trait_impl)]

use core::error::Error;
use ecam_display::exchange::Message;
use ecam_messages::{
    drink::Drink,
    name::Name,
    recipe::{Key as Recipe, Order, Profile, Shift},
    request::{ANSWER, Greeting, Outcome, STATE, VALUES, VERSION},
    setting::{Beans, Choices, Favourites, Level, Radio, Roast, Setting, Switches as Flags, User},
    state::{Display, Function, Measures, State, Step, Switches},
    values::Values,
};
use ecam_model::{
    observation::Accessory,
    time::Millis,
    view::{Alarm, Alarms, Question},
};
use ecam_screen::{
    action::Key,
    client::Client,
    face::{POINTS, unpack},
    scene::{HEIGHT, Scene, Shape, WIDTH},
    screen::Screen,
    touch::Event,
};
use std::{
    env,
    fs::{File, create_dir_all},
    io::BufWriter,
    path::PathBuf,
};

/// Touches beginning with the hot drinks, each with the name of its page.
const TOUR: [(Touch, &str); 65] = [
    (Touch::Key(Key::Hot), "02-hot-1"),
    (Touch::Tap(450, 308), "03-hot-2"),
    (Touch::Tap(450, 308), "04-hot-3"),
    (Touch::Key(Key::Cold), "05-cold-1"),
    (Touch::Tap(450, 308), "06-cold-2"),
    (Touch::Tap(450, 308), "07-cold-3"),
    (Touch::Key(Key::ToGo), "08-to-go-1"),
    (Touch::Tap(450, 308), "09-to-go-2"),
    (Touch::Tap(450, 308), "10-to-go-3"),
    (Touch::Key(Key::Favourites), "11-favourites"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Tap(80, 240), "12-recipe-coffee"),
    (Touch::Tap(240, 110), ""),
    (Touch::Tap(240, 110), ""),
    (Touch::Tap(240, 110), ""),
    (Touch::Tap(240, 110), "18-recipe-powder"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Tap(450, 308), ""),
    (Touch::Tap(240, 100), "13-recipe-milk"),
    (Touch::Tap(440, 170), ""),
    (Touch::Tap(400, 66), ""),
    (Touch::Tap(440, 170), "14-recipe-edited"),
    (Touch::Tap(400, 280), "15-failure"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Tap(450, 308), ""),
    (Touch::Tap(450, 308), ""),
    (Touch::Tap(400, 240), "16-recipe-tea"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Tap(450, 308), ""),
    (Touch::Tap(80, 100), "17-recipe-pot"),
    (Touch::Key(Key::Hot), ""),
    (Touch::Tap(450, 20), "20-menu"),
    (Touch::Tap(80, 100), "21-care"),
    (Touch::Tap(80, 100), "22-ask-rinse"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 100), "23-ask-cleaning"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(400, 100), "24-ask-descaling"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(80, 240), "25-ask-filter"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 240), "26-ask-emptying"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(400, 240), "27-ask-removal"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 100), "30-settings-1"),
    (Touch::Tap(450, 308), "31-settings-2"),
    (Touch::Tap(240, 215), "32-ask-restore"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(400, 100), "33-profiles"),
    (Touch::Tap(440, 60), "34-letters"),
    (Touch::Tap(60, 300), "35-signs"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(80, 240), "36-beans"),
    (Touch::Tap(440, 120), "37-blend"),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(20, 20), ""),
    (Touch::Tap(240, 240), "38-information-1"),
    (Touch::Tap(450, 308), "39-information-2"),
    (Touch::Tap(450, 308), "40-information-3"),
    (Touch::Tap(450, 308), "41-information-4"),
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

/// Result of a step.
type Done = Result<(), Box<dyn Error>>;

/// Red, green and blue.
type Rgb = [u8; 3];

/// Touch of the display.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Touch {
    /// Key beside it.
    Key(Key),
    /// Place.
    Tap(u16, u16),
}

/// Display with a machine that is played.
struct Player {
    /// Client.
    client: Client,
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
            8 => vec![Outcome::Accessory.code()],
            0 | 0xC2 => return message(STATE, 1, &self.state.bytes()),
            _ => vec![Outcome::Done.code()],
        };
        message(request.kind() | ANSWER, request.tag(), &content)
    }

    /// Let the time pass with blocks of the power board.
    fn run(&mut self, millis: u32) {
        for _ in (0..millis).step_by(10) {
            self.now = self.now.after(10);
            let request = self.client.next(self.now);
            let answer = self.answer(&request);
            let _has_changed = self.client.receive(self.now, &answer);
            self.screen.update(self.now, &mut self.client);
        }
        self.screen.draw(self.now, &self.client, &mut self.scene);
    }

    /// Write the display into a file.
    fn save(&self, name: &str) -> Result<(), Box<dyn Error>> {
        let points = paint(&self.scene);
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

    /// Show a state.
    fn show(&mut self, name: &str, state: State) -> Result<(), Box<dyn Error>> {
        self.state = state;
        self.run(750);
        self.save(name)
    }

    /// Touch the display or a key beside it.
    fn touch(&mut self, touch: Touch) {
        let events = match touch {
            Touch::Key(key) => [Event::Keys(fields(key)), Event::Keys(0)],
            Touch::Tap(x, y) => [Event::Finger([x, y]), Event::Gone],
        };
        for event in events {
            self.screen.touch(self.now, event, &self.scene, &mut self.client);
        }
        // A touch right after another one can be meant for the page before.
        self.run(750);
    }
}

/// Draw the shapes as the DMA2D does, and turn the picture back.
fn paint(scene: &Scene) -> Vec<u8> {
    let [width, height] = [usize::from(WIDTH), usize::from(HEIGHT)];
    let mut picture = vec![vec![Rgb::default(); height]; width];
    let mut all = vec![0; POINTS];
    unpack(&mut all);
    for shape in scene.shapes() {
        match *shape {
            Shape::Fill(area, colour) => {
                let lines = picture.iter_mut().rev().skip(area.x.into()).take(area.width.into());
                for point in lines.flat_map(|line| line.iter_mut().skip(area.y.into()).take(area.height.into())) {
                    *point = colour.parts();
                }
            },
            Shape::Mask([left, top], glyph, colour) => {
                let [columns, lines] = glyph.size().map(usize::from);
                let first = width.saturating_sub(columns).saturating_sub(left.into());
                let mut cover = all
                    .get(glyph.points())
                    .unwrap_or_default()
                    .iter()
                    .flat_map(|&pair| [pair & 15, pair.wrapping_shr(4)]);
                for line in picture.iter_mut().skip(first).take(columns) {
                    for (point, own) in line.iter_mut().skip(top.into()).take(lines).zip(&mut cover) {
                        *point = blend(*point, colour.parts(), own.into());
                    }
                }
            },
        }
    }
    (0..height).flat_map(|y| picture.iter().rev().filter_map(move |line| line.get(y)).flatten()).copied().collect()
}

/// Blend a colour over a point with a coverage of 15 steps.
fn blend(below: Rgb, colour: Rgb, coverage: u16) -> Rgb {
    let mut parts = colour.into_iter().zip(below).map(|(above, under)| {
        let sum = u16::from(above).saturating_mul(coverage);
        let whole = sum.saturating_add(u16::from(under).saturating_mul(15_u16.saturating_sub(coverage)));
        // nonzero: a constant.
        u8::try_from(whole.wrapping_div(15)).unwrap_or(u8::MAX)
    });
    [(); 3].map(|()| parts.next().unwrap_or_default())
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

/// Show the alarms.
fn draw_alarms(player: &mut Player, ready: State) -> Done {
    player.show("50-alarm", State { alarms: alarms(&[Alarm::GroundsFull]), ..ready })?;
    player.show("51-alarm-long", State { alarms: alarms(&[Alarm::Module]), ..ready })?;
    player.state = State { alarms: alarms(&ALARMS), fault: 0x29, ..ready };
    player.run(50);
    player.touch(Touch::Tap(240, 308));
    for name in ["52-alarms-1", "53-alarms-2", "54-alarms-3", "55-alarms-4", "56-alarms-5", "57-alarms-6"] {
        player.save(name)?;
        player.touch(Touch::Tap(450, 308));
    }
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
    player.client.miss_panel();
    player.screen.draw(player.now, &player.client, &mut player.scene);
    player.save("94-touch-panel")
}

/// Show the programs and their questions.
fn draw_programs(player: &mut Player, ready: State) -> Done {
    let brewing = State { drink: Drink::new(8), function: Function::Drink, progress: 42, step: Step::Brew, ..ready };
    player.show("60-drink", brewing)?;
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
    for place in [Touch::Tap(450, 20), Touch::Tap(80, 100), Touch::Tap(400, 100)] {
        player.touch(place);
    }
    player.save("89-ask-standby")
}

/// Get a field of a key.
const fn fields(key: Key) -> u8 {
    match key {
        Key::Cold => 0x01,
        Key::Favourites => 0x80,
        Key::Hot => 0x02,
        Key::ToGo => 0x04,
    }
}

/// Draw the pages.
fn main() -> Done {
    let folder = PathBuf::from(env::args_os().nth(1).ok_or("pages <folder>")?);
    create_dir_all(&folder)?;
    let now = Millis::new(1_000);
    let measures = Measures {
        boiler: 954,
        coffee: 42,
        flow: 38,
        frequency: 50,
        heater: 64,
        milk: 125,
        until_off: 1_500,
        voltage: 231,
        water: 110,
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
    let mut client = Client::new([1, 0, 0]);
    client.find_panel();
    let mut player = Player { client, folder, now, scene: Box::default(), screen: Screen::new(now), state: ready };
    player.screen.draw(now, &player.client, &mut player.scene);
    player.save("01-connecting")?;
    player.run(200);
    send_values(&mut player);
    for (touch, name) in TOUR {
        player.touch(touch);
        if !name.is_empty() {
            player.save(name)?;
        }
    }
    draw_alarms(&mut player, ready)?;
    draw_programs(&mut player, ready)?;
    draw_others(&mut player)
}

/// Send settings and counters.
fn send_values(player: &mut Player) {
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
        Setting::Choices(Choices { beans: Level::new(0), ..Choices::default() }),
        Setting::User(first, User { favourites, name: name("Jürgen") }),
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
        (1_002, &[12, 3_512_345, 9, 0, 0, 4]),
        (1_010, &[310, 0, 0, 2_204, 41]),
        (2_000, &[1_834, 2_411, 96, 33, 0]),
        (4_000, &[77, 0, 1_204, 513]),
        (7_026, &[140, 3]),
        (8_000, &[123_456, 212_345, 65_432, 1_203, 812_345, 12]),
    ] {
        player.send(number, values);
    }
}
