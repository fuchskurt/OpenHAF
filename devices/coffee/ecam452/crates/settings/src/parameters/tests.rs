use super::{Condition, Id, Parameters, REMOTE, Refused};
use crate::table::{BLOCKS, COUNT, GROUPS, LIMITS, RANGES, group};
use alloc::{format, vec::Vec};
use ecam_messages::setting;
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
    for [first, last, default, least, most] in LIMITS {
        assert!(first <= last, "{first} to {last}");
        assert!((least..=most).contains(&default), "the default of {first} is valid");
    }
    assert!(LIMITS.is_sorted(), "the limits are in order");
    assert!(RANGES.is_sorted(), "the ranges are in order");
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
        (Id::RADIO, 3),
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
        is_remote:          true,
        is_saving:          false,
        is_wireless:        true,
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

#[test]
fn a_write_keeps_the_limits() {
    let mut parameters = Parameters::default();
    assert_eq!(parameters.write(50, 2), Ok(Id::HARDNESS), "a valid hardness");
    assert_eq!(parameters.read(50), 2, "is kept");
    assert_eq!(parameters.write(50, 4), Err(Refused), "there is no hardness 4");
    assert_eq!(parameters.write(45, REMOTE), Ok(Id::RADIO), "the caller decides who may do that");
    assert_eq!(parameters.write(74, 1), Err(Refused), "only 0 is valid");
    assert_eq!(parameters.write(74, 0), Ok(Id::new(6)), "0 is");
    assert_eq!(parameters.write(100, u32::MAX), Ok(Id::SCALE), "a counter has no limit");
    assert_eq!(parameters.read(50), 2, "a refused value changes nothing");
}

#[test]
fn a_write_reaches_only_what_it_may() {
    let mut parameters = named();
    let before = parameters.clone();
    for (external, reason) in [
        (59, "unknown"),
        (199, "the identification"),
        (200, "a version"),
        (3_000, "a statistic"),
        (63_005, "the last statistic"),
        (6_004, "no external identifier"),
        (u16::MAX, "out of range"),
    ] {
        assert_eq!(parameters.write(external, 44), Err(Refused), "{external} is {reason}");
    }
    assert_eq!(parameters, before, "nothing changed");
}

#[test]
fn unknown_parameters_are_0() {
    let parameters = Parameters::default();
    assert_eq!(parameters.read(59), 0, "unknown");
    assert_eq!(parameters.read(95), 0, "not in the EEPROM");
    assert_eq!(parameters.read(200), 11, "a version");
    assert_eq!(parameters.read(204), 2_913, "the fifth version");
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
fn learned_values_are_kept_as_the_original_does() {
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
    assert_eq!(parameters.read(41), 10, "portions in an empty container");
    for (grounds, percent, portions) in
        [(59, 10, 9), (281, 50, 5), (561, 99, 1), (562, 100, 0), (563, 100, 0), (651, 115, 0)]
    {
        apply(&mut parameters, Record::Set(Parameter::new(1_001), grounds));
        parameters.derive_grounds();
        assert_eq!((parameters.read(40), parameters.read(41)), (percent, portions), "{grounds}");
    }
    for (number, value) in [(20, 81), (21, 2), (1_001, 563)] {
        apply(&mut parameters, Record::Set(Parameter::new(number), value));
    }
    assert_eq!((parameters.read(40), parameters.read(41)), (81, 2), "they stay until the next start");
    apply(&mut parameters, Record::Set(Parameter::new(1_000), 400_000));
    assert_eq!(parameters.read(42), 50, "half of the water at the highest hardness");
    set(&mut parameters, Id::HARDNESS, 0);
    assert_eq!(parameters.read(42), 8, "less at the lowest one");
    assert_eq!(parameters.read(111), 0x10, "the hardness was changed");
    set(&mut parameters, Id::HARDNESS, 3);
    assert_eq!(parameters.read(111), 0x13, "which stays known");
    apply(&mut parameters, Record::Add(Parameter::new(1_005), 40_000));
    assert_eq!(parameters.read(109), 0, "without a filter nothing is counted");
    apply(&mut parameters, Record::SetBits(Parameter::new(18), 0x80));
    apply(&mut parameters, Record::Add(Parameter::new(1_005), 40_000));
    assert_eq!((parameters.read(109), parameters.read(43)), (40_000, 40), "with one");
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
fn the_debug_output_hides_the_values() {
    assert_eq!(format!("{:?}", named()), "Parameters { condition: Unknown, .. }", "no serial number");
}

#[test]
fn the_digest_tells_a_change() {
    let mut parameters = named();
    set(&mut parameters, Id::AUTO_OFF, 2);
    let before = parameters.digest();
    set(&mut parameters, Id::AUTO_OFF, 1);
    assert_ne!(parameters.digest(), before, "another value");
    set(&mut parameters, Id::AUTO_OFF, 2);
    assert_eq!(parameters.digest(), before, "the same values");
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
