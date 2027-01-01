use super::{Condition, Groups, Id, Parameters, Refused};
use crate::{
    limits::Limits,
    table::{BLOCKS, COUNT, FIRST_GROUPS, GROUPS, Width, group},
};
use alloc::{format, vec::Vec};
use core::num::NonZeroU16;
use ecam_messages::{
    book::ROOM,
    drink::Drink,
    name::Name,
    recipe::{Key, Order, Profile, Recipe, Shift, Size},
    setting::{self, Beans, Choices, Comfort, Cup, Language, Level, Place, Radio, Roast, Setting, Switches, User},
};
use ecam_model::{
    record::{Parameter, Record},
    settings::{Coasts, Contents, Grindings, Settings, Storage, Strokes},
    units::Milligrams,
};

/// Set `id` to a valid value.
fn set(parameters: &mut Parameters, id: Id, value: u32) {
    assert_eq!(parameters.set(id, value), Ok(()), "{id:?} may be {value}");
}

/// Get parameters with an identity.
fn named() -> Parameters {
    let mut parameters = Parameters::default();
    for (id, value) in Id::IDENTITY.into_iter().zip([0x0102_0304, 0x0506_0708, 0x090A_0B0C, 0x0D0E_0F10, 0x1112_1314]) {
        set(&mut parameters, id, value);
    }
    parameters
}

#[test]
fn the_tables_fit_together() {
    let mut start = 0_u16;
    let mut number = 0_u8;
    for block in &BLOCKS {
        assert_eq!((block.span.start, block.group), (start, number), "block {} follows the last one", block.span.first);
        start = start.strict_add(block.span.count);
        let share = block.span.width.share();
        number = number.strict_add(block.span.count.div_ceil(share).saturating_cast());
    }
    assert_eq!(usize::from(number), GROUPS, "every group has its number");
    let mut next = 0;
    for span in (0..number).filter_map(group) {
        assert_eq!(span.start, next, "group with {} follows the last one", span.first);
        next = next.strict_add(span.count);
    }
    assert_eq!((next, group(number)), (start, None), "the groups have all values");
    assert_eq!(usize::from(start), COUNT, "every value has its place");
    for span in BLOCKS.map(|block| block.span) {
        for id in (span.first..).take(span.count.into()).map(Id::new) {
            let limits = Limits::of(id, span.width);
            assert!(limits.valid.contains(&limits.default), "the default of {id:?} is valid");
        }
    }
}

#[test]
fn the_format_of_the_eeprom_stays() {
    for (number, first, start, count) in
        [(0, 0, 0, 12), (5, 60, 60, 2), (7, 506, 68, 3), (11, 1_012, 85, 3), (42, 8_000, 311, 6), (58, 9_090, 407, 6)]
    {
        let places = group(number).map(|span| (span.first, span.start, span.count));
        assert_eq!(places, Some((first, start, count)), "group {number}");
    }
    assert_eq!((COUNT, GROUPS, FIRST_GROUPS), (413, 59, 42), "no value has moved");
}

#[test]
fn recipes_profiles_and_beans_have_their_places() {
    let own = BLOCKS.iter().find(|block| block.span.first == setting::CHOICES);
    let end = own.map(|block| block.span.first.strict_add(block.span.count));
    assert_eq!((end, own.map(|block| block.group)), (Some(setting::END), Some(43)), "one block for all");
    let firsts: Vec<_> = (0..GROUPS.saturating_cast()).filter_map(group).map(|span| span.first).collect();
    for place in 0..8 {
        let first = setting::USERS.strict_add(u16::strict_mul(place, 6));
        assert!(firsts.contains(&first), "{first} begins a page, so that no profile is written in two parts");
    }
}

#[test]
fn the_defaults_are_those_of_the_settings() {
    let parameters = Parameters::default();
    assert_eq!(parameters.condition(), Condition::Unknown, "nothing was read");
    assert_eq!(
        parameters.settings(),
        Settings { storage: Storage::ReadOnly, is_new: true, is_saving: true, ..Settings::default() },
        "the defaults"
    );
}

#[test]
fn settings_follow_their_parameters() {
    let mut parameters = Parameters::default();
    for (id, value) in [
        (Id::AUTO_OFF, 3),
        (Id::COFFEE_TEMPERATURE, 2),
        (Id::COAST, 20),
        (Id::COASTS[0], 21),
        (Id::COASTS[1], 22),
        (Id::COASTS[2], 23),
        (Id::EMPTY_STROKE, 480),
        (Id::FIRST_STROKE, 470),
        (Id::STROKE_AVERAGE, 0x23C0),
        (Id::TOLERANCE, 4),
        (Id::FLAGS, 0x80),
        (Id::FILTER, 70_000),
        (Id::INTERRUPTED, 1),
        (Id::FILLED, 1),
        (Id::START, 0),
        (Id::START_RINSE, 0),
        (Id::GRINDING_RATE, 200),
        (Id::GROUNDS, 300),
        (Id::HARDNESS, 0),
        (Id::RESERVE, 0x25DC),
        (Id::SCALE, 90_000),
    ] {
        set(&mut parameters, id, value);
    }
    let expected = Settings {
        auto_off:           179,
        coasts:             Coasts { down: 22, missing: 21, park: 20, up: 23 },
        coffee_temperature: 2,
        contents:           Contents { count: 2, sum: 1_500 },
        filter:             70_000,
        grindings:          Grindings { rate: 200, ..Grindings::default() },
        grounds:            300,
        has_filter:         true,
        has_rinse:          false,
        hardness:           0,
        is_descaling:       true,
        is_first_rinse:     true,
        is_new:             false,
        is_saving:          false,
        scale:              90_000,
        storage:            Storage::ReadOnly,
        strokes:            Some(Strokes {
            count:     2,
            first:     470,
            sum:       960,
            tolerance: 4,
            top:       480,
        }),
    };
    assert_eq!(parameters.settings(), expected, "each has its parameter");
}

#[test]
fn an_empty_grinding_is_no_grinding() {
    for id in [Id::GRINDING_TIMES, Id::GRINDING_DOSES].into_iter().flatten() {
        let mut parameters = Parameters::default();
        set(&mut parameters, Id::GRINDING_RATE, 200);
        set(&mut parameters, id, 0);
        assert_eq!(parameters.settings().grindings, Grindings::default(), "{id:?} would divide by 0");
    }
}

/// Apply `record`, which has to be valid.
fn apply(parameters: &mut Parameters, record: Record) {
    assert_eq!(parameters.apply(record), Ok(()), "{record:?} is valid");
}

#[test]
fn records_change_their_parameters() {
    let mut parameters = Parameters::default();
    let counter = Parameter::new(3_005);
    apply(&mut parameters, Record::Add(counter, 5));
    apply(&mut parameters, Record::Add(counter, u32::MAX));
    assert_eq!(parameters.get(Id::new(3_005)), u32::MAX, "a counter stops at its end");
    apply(&mut parameters, Record::Add(Parameter::new(2_005), 70_000));
    assert_eq!(parameters.get(Id::new(2_005)), 0xFFFF, "of 16 bits, too");
    apply(&mut parameters, Record::SetBits(Parameter::new(18), 0x82));
    apply(&mut parameters, Record::ClearBits(Parameter::new(18), 0x11));
    assert_eq!(parameters.get(Id::FLAGS), 0x8E, "single bits");
}

#[test]
fn records_keep_the_limits_and_the_identity() {
    let mut parameters = named();
    let before = parameters.clone();
    for (number, value) in [(0, 1), (1, 1), (500, 1), (504, 1), (5, 4), (17, 4), (507, 0), (6_000, 1), (9_999, 1)] {
        let parameter = Parameter::new(number);
        assert_eq!(parameters.apply(Record::Set(parameter, value)), Err(Refused), "{number} is not {value}");
    }
    let far = Strokes { count: 0, first: 480, sum: 0, tolerance: 3, top: 506 };
    assert_eq!(parameters.apply(Record::Strokes(Some(far))), Err(Refused), "too far");
    assert_eq!(parameters, before, "nothing changed");
}

#[test]
fn packed_values_have_the_limits_of_their_parts() {
    for (id, least, most) in
        [(Id::RESERVE, 0x1230, 0x4D70), (Id::STROKE_AVERAGE, 0, 0x8FC8), (Id::EMPTY_STROKE, 0, 505)]
    {
        let limits = Limits::of(id, Width::Two);
        assert_eq!(limits.valid, least..=most, "{id:?}");
    }
}

#[test]
fn learned_values_stay_within_their_limits() {
    let mut parameters = Parameters::default();
    let learned = Grindings {
        doses:     [Milligrams::new(9_000), Milligrams::new(20_000)],
        rate:      200,
        thickness: [50, 5],
        times:     [60, 61],
    };
    apply(&mut parameters, Record::Grindings(learned));
    let kept = Grindings { doses: [Milligrams::new(9_000), Milligrams::new(14_000)], thickness: [50, 10], ..learned };
    assert_eq!(parameters.settings().grindings, kept, "within the limits");
    let strokes = Strokes { count: 8, first: 470, sum: 3_880, tolerance: 3, top: 485 };
    apply(&mut parameters, Record::Strokes(Some(strokes)));
    assert_eq!(parameters.get(Id::STROKE_AVERAGE), 0x8F28, "number and sum");
    assert_eq!(parameters.settings().strokes, Some(strokes), "the empty strokes");
    apply(&mut parameters, Record::Strokes(None));
    assert_eq!((parameters.settings().strokes, parameters.get(Id::TOLERANCE)), (None, 14), "forgotten");
    let coasts = Coasts { down: 49, missing: 56, park: 1, up: 30 };
    apply(&mut parameters, Record::Coasts(coasts));
    let contents = Contents { count: 4, sum: 3_000 };
    apply(&mut parameters, Record::Contents(contents));
    let settings = parameters.settings();
    assert_eq!((settings.coasts, settings.contents), (coasts, contents), "coasts and tank");
}

#[test]
fn some_values_follow_from_others() {
    let mut parameters = Parameters::default();
    assert_eq!(parameters.get(Id::GROUNDS_PORTIONS), 10, "portions in an empty container");
    for (grounds, percent, portions) in
        [(59, 10, 9), (281, 50, 5), (561, 99, 1), (562, 100, 0), (563, 100, 0), (651, 115, 0)]
    {
        apply(&mut parameters, Record::Set(Parameter::new(1_001), grounds));
        parameters.derive_grounds();
        assert_eq!(
            (parameters.get(Id::GROUNDS_PERCENT), parameters.get(Id::GROUNDS_PORTIONS)),
            (percent, portions),
            "{grounds}"
        );
    }
    for (number, value) in [(20, 81), (21, 2), (1_001, 563)] {
        apply(&mut parameters, Record::Set(Parameter::new(number), value));
    }
    assert_eq!(
        (parameters.get(Id::GROUNDS_PERCENT), parameters.get(Id::GROUNDS_PORTIONS)),
        (81, 2),
        "they stay until the next start"
    );
    apply(&mut parameters, Record::Set(Parameter::new(1_000), 400_000));
    assert_eq!(parameters.get(Id::SCALE_PERCENT), 50, "half of the water at the highest hardness");
    set(&mut parameters, Id::HARDNESS, 0);
    assert_eq!(parameters.get(Id::SCALE_PERCENT), 8, "less at the lowest one");
    assert_eq!(parameters.get(Id::HARDNESS_HISTORY), 0x10, "the hardness was changed");
    set(&mut parameters, Id::HARDNESS, 3);
    assert_eq!(parameters.get(Id::HARDNESS_HISTORY), 0x13, "which stays known");
    apply(&mut parameters, Record::Add(Parameter::new(1_005), 40_000));
    assert_eq!(parameters.get(Id::FILTER), 0, "without a filter nothing is counted");
    apply(&mut parameters, Record::SetBits(Parameter::new(18), 0x80));
    apply(&mut parameters, Record::Add(Parameter::new(1_005), 40_000));
    assert_eq!((parameters.get(Id::FILTER), parameters.get(Id::FILTER_PERCENT)), (40_000, 40), "with one");
}

#[test]
fn a_reset_restores_the_settings_but_not_the_counters() {
    let mut parameters = named();
    for (id, value) in
        [(Id::HARDNESS, 1), (Id::AUTO_OFF, 2), (Id::RADIO, 3), (Id::SCALE, 9), (Id::FLAGS, 0x80), (Id::VARIANT, 0)]
    {
        set(&mut parameters, id, value);
    }
    parameters.restore();
    let settings = parameters.settings();
    assert_eq!(
        settings,
        Settings { storage: Storage::ReadOnly, has_filter: true, is_new: true, scale: 9, ..Settings::default() },
        "the rest stays"
    );
    assert_eq!(parameters.get(Id::FLAGS), 0x8D, "the kept flag stays, the variant saves no energy");
    set(&mut parameters, Id::VARIANT, 64);
    parameters.restore();
    assert!(parameters.settings().is_saving, "this variant saves energy");
}

#[test]
fn a_setting_changes_its_values() {
    let mut parameters = Parameters::default();
    set(&mut parameters, Id::FLAGS, 0x8D);
    _ = parameters.take_news();
    parameters.change(Setting::Switches(Switches { has_filter: true, has_tones: false, is_saving: true }));
    assert_eq!(parameters.get(Id::FLAGS), 0x99, "the other bits stay");
    parameters.change(Setting::Hardness(Level::new(1).unwrap_or_default()));
    parameters.change(Setting::Radio(Radio::Remote));
    let settings = parameters.settings();
    assert_eq!((settings.hardness, settings.is_saving, parameters.get(Id::RADIO)), (1, true, 3), "the settings");
    let news: Vec<_> = parameters.take_news().all().collect();
    assert_eq!((news, parameters.take_news()), (Vec::from([0, 1, 2, 10]), Groups::NONE), "the groups, once");
    let user = User { name: Name::new("Ada").unwrap_or_default(), ..User::default() };
    parameters.change(Setting::User(Profile::new(3).unwrap_or_default(), user));
    assert_eq!(parameters.take_news().all().collect::<Vec<_>>(), [54], "the page of the profile");
    let values = parameters.group(54).map(|(first, values)| (first, values.collect::<Vec<_>>()));
    assert_eq!(values, Some((9_066, Vec::from([0x0061_6441, 0, 0, 0, 0, 0]))), "its name");
    assert!(parameters.group(59).is_none(), "no such group");
    set(&mut parameters, Id::FILTER, 5);
    parameters.change(Setting::Switches(Switches { has_filter: false, has_tones: false, is_saving: true }));
    assert_eq!((parameters.get(Id::FLAGS), parameters.get(Id::FILTER)), (0x19, 0), "the filter was taken out");
}

#[test]
fn active_beans_count_with_a_name() {
    let mut parameters = Parameters::default();
    let place = Place::new(2).unwrap_or_default();
    let mut beans = Beans { shift: Shift::Stronger, temperature: Level::new(2), ..Beans::default() };
    parameters.change(Setting::Beans(place, beans));
    parameters.change(Setting::Choices(Choices { beans: Some(place), ..Choices::default() }));
    assert_eq!((parameters.beans(), parameters.settings().coffee_temperature), (Beans::default(), 1), "a free place");
    beans.name = Name::new("Haus").unwrap_or_default();
    parameters.change(Setting::Beans(place, beans));
    assert_eq!((parameters.beans(), parameters.settings().coffee_temperature), (beans, 2), "the temperature, too");
    parameters.change(Setting::Choices(Choices::default()));
    assert_eq!(parameters.settings().coffee_temperature, 1, "without beans that of the settings");
    parameters.change(Setting::Choices(Choices { beans: Some(place), ..Choices::default() }));
    parameters.change(Setting::Beans(Place::default(), Beans::default()));
    let active = |own: &Parameters| Choices::from_value(own.get(Id::CHOICES))?.beans;
    assert_eq!(active(&parameters), Some(place), "another place");
    parameters.change(Setting::Beans(place, Beans::default()));
    assert_eq!(active(&parameters), None, "deleted beans are not active");
}

#[test]
fn the_display_the_roast_and_the_good_cup_are_kept_until_a_reset() {
    let mut parameters = Parameters::default();
    let before = parameters.settings();
    let place = Place::new(3).unwrap_or_default();
    let cup = NonZeroU16::new(265).map(|time| Cup { thickness: 30, time });
    let beans = Beans { cup, name: Name::new("Haus").unwrap_or_default(), roast: Roast::Light, ..Beans::default() };
    let comfort = Comfort {
        dark: Level::new(2).unwrap_or_default(),
        is_soft: true,
        language: Language::English,
        ..Comfort::default()
    };
    parameters.change(Setting::Beans(place, beans));
    parameters.change(Setting::Choices(Choices { beans: Some(place), comfort, ..Choices::default() }));
    assert_eq!(parameters.beans(), beans, "roast and cup");
    assert_eq!(parameters.settings(), before, "they change no recipe");
    let shown = |own: &Parameters| Choices::from_value(own.get(Id::CHOICES)).map(|choices| choices.comfort);
    assert_eq!(shown(&parameters), Some(comfort), "the display");
    parameters.change(Setting::Beans(place, Beans::default()));
    assert_eq!(shown(&parameters), Some(comfort), "deleted beans change nothing of it");
    parameters.restore();
    assert_eq!(shown(&parameters), Some(Comfort::default()), "as in a new machine");
}

#[test]
fn recipes_are_kept_until_a_reset() {
    let mut parameters = Parameters::default();
    let amount = |known: &Parameters| Key::from_bytes([1, 1]).map(|key| known.recipe(key).coffee);
    assert_eq!(amount(&parameters), Some(40), "the espresso of the firmware");
    let own = Order::from_bytes([1, 0x11, 55, 0]);
    assert_eq!(own.map(|order| parameters.keep_recipe(order)), Some(Ok(())), "a change");
    assert_eq!(amount(&parameters), Some(55), "is kept");
    assert_eq!(parameters.take_news().all().collect::<Vec<_>>(), [43], "in the first place");
    let mut kept = 0_usize;
    for profile in (1..Profile::COUNT).filter_map(Profile::new) {
        for drink in Drink::all().filter(|known| known.has_coffee()) {
            let key = Key { drink, profile, size: Size::Medium };
            let recipe = Recipe { coffee: 77, ..drink.given(Size::Medium) };
            kept = kept.strict_add(parameters.keep_recipe(Order { key, recipe }).is_ok().into());
        }
    }
    assert_eq!(kept, ROOM.strict_sub(1), "no room for more");
    parameters.restore();
    assert_eq!(amount(&parameters), Some(40), "that of the firmware");
    let is_empty = |group| parameters.group(group).is_some_and(|(_, mut values)| values.all(|one| one == 0));
    assert!((43..59).all(is_empty), "no choice of the user is left");
}

#[test]
fn the_debug_output_hides_the_values() {
    assert_eq!(format!("{:?}", named()), "Parameters { condition: Unknown, .. }", "no serial number");
}

#[test]
fn values_that_belong_together_share_a_page() {
    let strokes = [Id::EMPTY_STROKE, Id::FIRST_STROKE, Id::STROKE_AVERAGE, Id::TOLERANCE];
    let [missing, down, up] = Id::COASTS;
    let [[first, last], [short, long], [thin, thick]] =
        [Id::GRINDING_DOSES, Id::GRINDING_TIMES, Id::GRINDING_THICKNESSES];
    let grindings = [first, last, short, long, thin, thick, Id::GRINDING_RATE];
    for values in [&strokes[..], &[Id::COAST, missing, down, up], &grindings] {
        let spans = (0..GROUPS.saturating_cast()).filter_map(group);
        let shared = spans.filter(|span| values.iter().any(|id| id.get().wrapping_sub(span.first) < span.count));
        assert_eq!(shared.count(), 1, "{values:?}");
    }
}
