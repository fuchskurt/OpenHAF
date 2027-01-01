//! What a machine in use has in its EEPROM: names, beans, favourites and
//! counters.
#![expect(clippy::non_ascii_literal, reason = "the beans have a German name")]

use ecam_messages::{
    drink::Drink,
    name::Name,
    recipe::{Profile, Shift},
    setting::{
        Beans,
        Brightness,
        Choices,
        Comfort,
        Dark,
        Favourites,
        Language,
        Level,
        Place,
        Radio,
        Roast,
        Setting,
        Switches,
        User,
    },
};
use ecam_model::record::{Parameter, Record};
use ecam_settings::{id::Id, parameters::Parameters};

/// Switches of the start, bit 0 for a machine that has never been filled.
const START: Parameter = Parameter::new(3);

/// Numbers of the counters and of the content of the tank, which is four times
/// 860 ml, with their values.
const COUNTERS: [(u16, u32); 30] = [
    (19, 0x4D70),
    (1_000, 380_000),
    (1_001, 190),
    (1_002, 12),
    (1_003, 3_512_345),
    (1_004, 9),
    (1_005, 41_000),
    (1_010, 310),
    (1_013, 2_204),
    (1_014, 41),
    (2_000, 1_834),
    (2_001, 2_411),
    (2_002, 96),
    (2_003, 33),
    (2_009, 903),
    (2_010, 614),
    (2_014, 1_120),
    (2_015, 870),
    (2_016, 421),
    (4_000, 77),
    (4_002, 3_012),
    (4_003, 1_362),
    (7_026, 140),
    (7_027, 3),
    (8_000, 123_456),
    (8_001, 212_345),
    (8_002, 65_432),
    (8_003, 1_203),
    (8_004, 812_345),
    (8_005, 12),
];

/// Favourite drinks of both profiles.
const FAVOURITES: [&[u8]; 2] = [&[1, 8, 9, 18, 22, 34, 50], &[3, 9, 11, 17, 28]];

/// Get the parameters of a machine whose display speaks a `language`.
pub fn parameters(language: Language) -> Parameters {
    let mut own = Parameters::default();
    // All of these numbers and values are valid.
    _ = own.apply(Record::ClearBits(START, 1));
    for setting in settings(language).into_iter().flatten() {
        own.change(setting);
    }
    for (number, value) in COUNTERS {
        _ = own.set(Id::new(number), value);
    }
    own
}

/// Get the settings of the user.
fn settings(language: Language) -> [Option<Setting>; 8] {
    let name = |text: &str| Name::new(text).unwrap_or_default();
    let user = |number: u8, text: &str, drinks: &[u8]| {
        let known = drinks.iter().copied().filter_map(Drink::new);
        let favourites = known.fold(Favourites::default(), Favourites::toggled);
        Profile::new(number).map(|own| Setting::User(own, User { favourites, name: name(text) }))
    };
    let roast = Beans {
        cup:         None,
        dial:        Level::new(4).unwrap_or_default(),
        name:        name("Röstung Nr. 7"),
        roast:       Roast::Medium,
        shift:       Shift::None,
        temperature: Level::new(1),
    };
    let other = Beans { name: name("Brasil Santos"), roast: Roast::Dark, temperature: Level::new(0), ..roast };
    let comfort = Comfort { dark: Dark::new(3).unwrap_or_default(), language, ..Comfort::default() };
    let choices = Choices { beans: Place::new(0), brightness: Brightness::MOST, comfort, profile: Profile::default() };
    let [first, second] = FAVOURITES;
    [
        Place::new(0).map(|place| Setting::Beans(place, roast)),
        Place::new(1).map(|place| Setting::Beans(place, other)),
        user(0, "Anna", first),
        user(1, "Ben", second),
        Level::new(2).map(Setting::AutoOff),
        Some(Setting::Radio(Radio::Remote)),
        Some(Setting::Switches(Switches { has_filter: true, has_tones: true, is_saving: true })),
        Some(Setting::Choices(choices)),
    ]
}

#[cfg(test)]
mod tests {
    use super::{COUNTERS, parameters};
    use ecam_messages::setting::Language;
    use ecam_settings::id::Id;

    #[test]
    fn a_machine_in_use_keeps_all_of_it() {
        let own = parameters(Language::English);
        for (number, value) in COUNTERS {
            assert_eq!(own.get(Id::new(number)), value, "counter {number}");
        }
        let settings = own.settings();
        assert!(!settings.is_new && settings.has_filter && settings.is_saving, "it was filled");
        assert_eq!(own.beans().name.as_str(), "R\u{f6}stung Nr. 7", "the beans");
    }
}
