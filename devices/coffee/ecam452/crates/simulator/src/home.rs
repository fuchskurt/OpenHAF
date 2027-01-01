//! Radio module with an example of a home: it tells the display the time and
//! the tiles, and switches what is pressed.
#![expect(clippy::non_ascii_literal, reason = "the tiles have German names")]

use ecam_display::{exchange::Message, update::REQUEST};
use ecam_messages::{
    request::{ANSWER, Outcome, Request, Stock},
    setting::Language,
};
use ecam_model::time::Millis;
use ecam_talk::{
    request::{Clock, MARK},
    tile::{Symbol, Touch},
};

/// Time in ms from one request to the next one, as the radio module has it
/// while the display shows the tiles.
const PERIOD: u32 = 200;

/// Time in ms after which a request without an answer is given up.
const PATIENCE: u32 = 2_000;

/// Command of a Look.
const LOOK: u8 = 1;
/// Command of a tile.
const TILE: u8 = 2;
/// Bit of a tile that is on.
const ON: u8 = 1;

/// Tiles in the order of their places.
const TILES: [Tile; 15] = [
    tile(Symbol::Light, Touch::Switch, "Wohnzimmer", "Living room", State::Switch(true)),
    tile(Symbol::Temperature, Touch::Show, "Außen", "Outside", value("4,2", "4.2", "°C")),
    tile(Symbol::Washer, Touch::Show, "Waschmaschine", "Washing machine", value("23", "23", "min")),
    tile(Symbol::Socket, Touch::Ask, "Steckdose Werkstatt", "Workshop socket", State::Switch(false)),
    tile(Symbol::Window, Touch::Show, "Fenster Bad", "Bathroom window", value("zu", "closed", "")),
    tile(Symbol::Scene, Touch::Switch, "Abend", "Evening", value("Szene", "Scene", "")),
    tile(Symbol::Cover, Touch::Switch, "Rollladen Süd", "South blind", State::Cover(true)),
    tile(Symbol::Energy, Touch::Show, "Solarleistung", "Solar power", value("2840", "2840", "W")),
    tile(Symbol::Humidity, Touch::Show, "Luftfeuchte Bad", "Bathroom humidity", value("61", "61", "%")),
    tile(Symbol::Fan, Touch::Switch, "Lüfter", "Fan", State::Switch(true)),
    tile(Symbol::Motion, Touch::Show, "Flur", "Hall", value("ruhig", "clear", "")),
    tile(Symbol::Light, Touch::Switch, "Terrasse", "Terrace", State::Switch(false)),
    tile(Symbol::Person, Touch::Show, "Zuhause", "Home", value("da", "home", "")),
    tile(Symbol::Door, Touch::Ask, "Garage", "Garage", State::Cover(false)),
    tile(Symbol::Other, Touch::Show, "Müll", "Waste", value("morgen", "tomorrow", "")),
];

/// Text in both languages.
#[derive(Clone, Copy, Debug)]
struct Words {
    /// English.
    english: &'static str,
    /// German.
    german:  &'static str,
}

impl Words {
    /// Get the text in a `language`.
    const fn tell(self, language: Language) -> &'static str {
        match language {
            Language::English => self.english,
            Language::German => self.german,
        }
    }
}

/// What a tile shows.
#[derive(Clone, Copy, Debug)]
enum State {
    /// Cover or door, and whether it is open.
    Cover(bool),
    /// Value with its unit, which a touch does not change.
    Fixed(Words, &'static str),
    /// Switch, and whether it is on.
    Switch(bool),
}

/// Tile of the example.
#[derive(Clone, Copy, Debug)]
struct Tile {
    /// Name.
    name:   Words,
    /// State.
    state:  State,
    /// Symbol.
    symbol: Symbol,
    /// What a touch does.
    touch:  Touch,
}

/// Request on its way.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    /// Place of the tile that it tells.
    place: Option<usize>,
    /// Time of the request.
    since: Millis,
    /// Tag.
    tag:   u8,
}

/// Radio module with its home.
#[derive(Clone, Debug)]
pub struct Home {
    /// Date and time.
    clock:    Clock,
    /// Language of its words.
    language: Language,
    /// Time of the next request.
    next:     Millis,
    /// Beans that it has counted, and what it has told of them.
    stock:    (Stock, Stock),
    /// Tag of the last request.
    tag:      u8,
    /// Last press that is done.
    taken:    u8,
    /// Tiles, each with whether the display has it.
    tiles:    [(Tile, bool); TILES.len()],
    /// Request without an answer.
    waiting:  Option<Waiting>,
}

impl Home {
    /// Ask the next question at `now`, `None` if none is due.
    pub fn ask(&mut self, now: Millis) -> Option<Message> {
        if self.waiting.is_some_and(|own| now < own.since.after(PATIENCE)) || now < self.next {
            return None;
        }
        self.tag = self.tag.checked_add(1).unwrap_or(1);
        let (counted, told) = self.stock;
        if counted != told {
            self.stock = (counted, counted);
            let (kind, content) = Request::Beans(counted).message();
            return Message::new(kind, self.tag, content.as_slice());
        }
        let place = self.tiles.iter().position(|&(_, is_told)| !is_told);
        let content = place.and_then(|number| self.tell(number)).unwrap_or_else(|| self.look());
        // The tiles follow each other without a pause.
        self.next = if place.is_some() { now } else { now.after(PERIOD) };
        self.waiting = Some(Waiting { place, since: now, tag: self.tag });
        Message::new(REQUEST, self.tag, &content)
    }

    /// Take the `answer` to a request.
    pub fn hear(&mut self, answer: &Message) {
        let is_known = answer.kind() == REQUEST | ANSWER;
        let Some(waiting) = self.waiting.take_if(|own| is_known && own.tag == answer.tag()) else { return };
        let done = Outcome::Done.code();
        match (answer.content(), waiting.place) {
            (&[outcome, MARK, _, 0, ..], Some(place)) if outcome == done => {
                if let Some(own) = self.tiles.get_mut(place) {
                    own.1 = true;
                }
            },
            (&[outcome, MARK, _, 0, _, _, _, _, _, _, number, place], None) if outcome == done => {
                self.press(number, place);
            },
            _ => {},
        }
    }

    /// Get a Look.
    fn look(&self) -> Vec<u8> {
        let Clock { day, minutes, month, weekday } = self.clock;
        let [low, high] = minutes.to_le_bytes();
        vec![MARK, LOOK, self.taken, 1, low, high, weekday, day, month]
    }

    /// Create the home at a time.
    pub fn new(language: Language, clock: Clock) -> Self {
        Self {
            clock,
            language,
            next: Millis::START,
            stock: (Stock::Enough, Stock::Enough),
            tag: 0,
            taken: 0,
            tiles: TILES.map(|own| (own, false)),
            waiting: None,
        }
    }

    /// Do the press with this `number` once, 0 for none.
    fn press(&mut self, number: u8, place: u8) {
        if number == 0 || number == self.taken {
            return;
        }
        self.taken = number;
        let Some(own) = self.tiles.get_mut(usize::from(place)) else { return };
        match own.0.state {
            State::Cover(ref mut is_set) | State::Switch(ref mut is_set) => *is_set = !*is_set,
            State::Fixed(..) => {},
        }
        own.1 = false;
        self.next = Millis::START;
    }

    /// Set date and time.
    pub const fn set_clock(&mut self, clock: Clock) { self.clock = clock; }

    /// Count the beans in the hopper.
    pub const fn set_stock(&mut self, stock: Stock) { self.stock.0 = stock; }

    /// Get the message with the tile at a `place`.
    fn tell(&self, place: usize) -> Option<Vec<u8>> {
        let &(own, _) = self.tiles.get(place)?;
        let (text, unit, is_on) = match own.state {
            State::Cover(true) => (Words { english: "open", german: "offen" }.tell(self.language), "", false),
            State::Cover(false) => (Words { english: "closed", german: "zu" }.tell(self.language), "", false),
            State::Fixed(words, unit) => (words.tell(self.language), unit, false),
            // The display has the words for it.
            State::Switch(true) => ("on", "", true),
            State::Switch(false) => ("off", "", false),
        };
        let touch = match own.touch {
            Touch::Show => 0,
            Touch::Switch => 1,
            Touch::Ask => 2,
        };
        let flags = if is_on { ON } else { 0 };
        let mut content = vec![MARK, TILE, u8::try_from(place).ok()?, touch, flags, number(own.symbol)];
        for part in [own.name.tell(self.language), text, unit] {
            content.push(u8::try_from(part.len()).ok()?);
            content.extend(part.bytes());
        }
        Some(content)
    }
}

/// Get the number of a `symbol` in the messages.
#[expect(clippy::as_conversions, reason = "the discriminant is the number of the symbol")]
const fn number(symbol: Symbol) -> u8 { symbol as u8 }

/// Create a tile.
const fn tile(symbol: Symbol, touch: Touch, german: &'static str, english: &'static str, state: State) -> Tile {
    Tile { name: Words { english, german }, state, symbol, touch }
}

/// Create a value.
const fn value(german: &'static str, english: &'static str, unit: &'static str) -> State {
    State::Fixed(Words { english, german }, unit)
}
