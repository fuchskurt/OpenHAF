use super::{Fault, parse};
use alloc::vec::Vec;
use ecam_model::{
    command::Recipe,
    units::{Milligrams, Millilitres},
};

#[test]
fn a_recipe_has_all_its_parts() {
    let list = [
        1, 0, 40, 2, 3, 8, 1, 9, 1, 44, 12, 1, 13, 2, 15, 3, 0xE8, 27, 3, 29, 0x82, 30, 2, 31, 1, 32, 5, 34, 105, 39, 1,
    ];
    let expected = Recipe {
        aroma:        3,
        coffee:       Millilitres::new(40),
        coffee_first: true,
        cups:         2,
        dose:         Some(Milligrams::new(10_500)),
        is_double:    true,
        is_fixed:     true,
        milk:         300,
        pre_rinse:    true,
        profile:      0x82,
        size:         3,
        tea:          2,
        to_go:        5,
        water:        Millilitres::new(1_000),
    };
    assert_eq!(parse(6, &list), Ok(expected), "a value of each kind");
}

#[test]
fn without_a_dose_the_coffee_is_ground() {
    for list in [&[1, 0, 40][..], &[1, 0, 40, 34, 0]] {
        assert_eq!(parse(6, list).map(|recipe| recipe.dose), Ok(None), "{list:?} does not grind");
    }
}

#[test]
fn a_faulty_recipe_is_refused() {
    for (list, fault, reason) in [
        (&[50, 1, 2, 3][..], Fault::Unknown, "a valid parameter follows"),
        (&[2, 3, 40, 1], Fault::Unknown, "at the end"),
        (&[2, 3, 255], Fault::Unknown, "without a value"),
        (&[2, 3, 2, 3], Fault::Duplicate, "the same value twice"),
        (&[2], Fault::Truncated, "no value"),
        (&[1, 0], Fault::Truncated, "half a value"),
        (&[1], Fault::Truncated, "no long value"),
        (&[1, 0x10, 0], Fault::Limit, "too much coffee"),
    ] {
        assert_eq!(parse(6, list), Err(fault), "{reason}");
    }
}

#[test]
fn every_limit_is_kept() {
    for (id, most) in [
        (0_u8, 2_u16),
        (1, 1_000),
        (2, 6),
        (4, 4),
        (8, 1),
        (9, 1_800),
        (11, 100),
        (12, 1),
        (13, 3),
        (15, 1_000),
        (16, 2),
        (18, 2),
        (20, 0),
        (30, 6),
        (31, 3),
        (33, 1),
        (34, 140),
    ] {
        let list = |value: u16| {
            let [high, low] = value.to_be_bytes();
            let mut list = Vec::from([id]);
            if matches!(id, 1 | 9 | 15) {
                list.push(high);
            }
            list.push(low);
            list
        };
        assert!(parse(6, &list(most)).is_ok(), "parameter {id} may be {most}");
        assert_eq!(parse(6, &list(most.strict_add(1))), Err(Fault::Limit), "parameter {id} above {most}");
    }
    assert_eq!(parse(6, &[9, 0, 29]), Err(Fault::Limit), "too little milk");
    assert!(parse(6, &[9, 0, 30]).is_ok(), "the least milk");
    assert!(parse(6, &[9, 0, 0]).is_ok(), "no milk");
}

#[test]
fn an_empty_recipe_makes_nothing() {
    assert_eq!(parse(6, &[]), Ok(Recipe::default()), "it is not invalid");
}

#[test]
fn a_pot_has_its_size() {
    for (code, size) in [(0x18, 1), (0x19, 4), (0x22, 4), (0x23, 1)] {
        assert_eq!(parse(code, &[27, 1]).map(|recipe| recipe.size), Ok(size), "beverage {code:#X}");
    }
}
