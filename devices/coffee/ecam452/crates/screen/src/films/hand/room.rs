//! Room with the parts of the machine, and the loops of the hand movements.

use super::Hand;
use crate::draw::scene::{Scene, Shape};
use ecam_pictures::{
    layer::{Layer, Paint, Plane, Solid, Window},
    part::{Family, Part},
};

/// Get a part with its depth.
macro_rules! parts {
    ($name:literal) => {
        const { [Part::named(Family::Film, $name), Part::named(Family::Film, concat!($name, "_tiefe"))] }
    };
}

/// Depth in the units of the format by which a part may be behind.
const BIAS: u8 = 2;

/// A part that is always in front.
const FRONT: u8 = u8::MAX;

/// Opacity of all of a part.
const SEEN: u8 = u8::MAX;

/// Whole machine.
const WHOLE: View = View { axes: [[143, 28, -37], [86, -46, 62], [0, -157, -25]], slope: 12 };

/// Outlet.
const OUTLET: View = View { axes: [[262, 34, -30], [117, -77, 67], [0, -274, -22]], slope: 18 };

/// Right side.
const SIDE: View = View { axes: [[88, 44, -62], [141, -27, 39], [0, -158, -24]], slope: 11 };

/// Hopper.
const HOPPER: View = View { axes: [[194, 58, -23], [86, -130, 52], [0, -158, -51]], slope: 40 };

/// Part at its place.
const REST: &[Key] = &[(0, [0; 3], SEEN, 0)];

/// Flap of the outlet that is pushed up.
const FLAP: &[Key] = &[(700, [0; 3], SEEN, 0), (1_300, [0, 0, 50], SEEN, 0)];

/// What is put to the outlet.
const DOCK: &[Key] = &[
    (1_300, [0, -130, 0], 0, 0),
    (1_800, [0, -130, 0], SEEN, 0),
    (2_000, [0, -130, 0], SEEN, 0),
    (3_200, [0; 3], SEEN, 0),
];

/// Insert the milk container.
const MILK_IN: Reel = Reel {
    pieces: &[
        piece(parts!("z_machine"), REST),
        piece(parts!("z_unit"), REST),
        piece(parts!("z_flap"), FLAP),
        piece(parts!("z_milk"), DOCK),
    ],
    rain:   None,
    jets:   &[],
    time:   5_500,
    view:   OUTLET,
};

/// Insert the water spout.
const SPOUT_IN: Reel = Reel {
    pieces: &[
        piece(parts!("z_machine"), REST),
        piece(parts!("z_unit"), REST),
        piece(parts!("z_flap"), FLAP),
        piece(parts!("z_spout"), DOCK),
    ],
    ..MILK_IN
};

/// Place a cup.
const CUP_IN: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_unit"), REST),
        piece(parts!("m_tankfull"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_cup"), &[
            (0, [0, -120, 0], 0, 0),
            (500, [0, -120, 0], SEEN, 0),
            (900, [0, -120, 0], SEEN, 0),
            (1_900, [0; 3], SEEN, 0),
        ]),
    ],
    rain:   None,
    jets:   &[],
    time:   4_300,
    view:   WHOLE,
};

/// Take the cup away.
const CUP_OUT: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_unit"), REST),
        piece(parts!("m_tankfull"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_cup"), &[(900, [0; 3], SEEN, 0), (1_900, [0, -120, 0], SEEN, 0), (2_400, [0, -120, 0], 0, 0)]),
    ],
    ..CUP_IN
};

/// Tank that is pulled out and pushed in.
const TANK_WAY: &[Key] =
    &[(700, [0; 3], SEEN, 0), (1_700, [0, -240, 0], SEEN, 0), (8_300, [0, -240, 0], SEEN, 0), (9_400, [0; 3], SEEN, 0)];

/// Lid of the tank.
const TANK_LID: &[Key] = &[
    (700, [0; 3], SEEN, 0),
    (1_700, [0, -240, 0], SEEN, 0),
    (1_800, [0, -240, 0], SEEN, 0),
    (2_400, [0, -240, 110], 0, 0),
    (7_600, [0, -240, 110], 0, 0),
    (8_200, [0, -240, 0], SEEN, 0),
    (8_300, [0, -240, 0], SEEN, 0),
    (9_400, [0; 3], SEEN, 0),
];

/// Water in the tank.
const TANK_WATER: &[Key] = &[
    (2_900, [0, -240, 0], 0, 0),
    (3_000, [0, -240, 0], SEEN, 0),
    (8_300, [0, -240, 0], SEEN, 0),
    (9_400, [0; 3], SEEN, 0),
];

/// Water levels of the empty and of the full tank.
const TANK_LEVELS: [i16; 2] = [5_546, 3_797];

/// Fill the water tank.
const TANK: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_unit"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_tankopen"), TANK_WAY),
        Piece { bias: BIAS, keys: TANK_WATER, parts: parts!("m_tankopenfull"), wet: Some(TANK_LEVELS) },
        piece(parts!("m_tanklid"), TANK_LID),
    ],
    rain:   None,
    jets:   &[Jet {
        during: [3_000, 7_000],
        part:   const { Part::named(Family::Film, "strahl_water5") },
        place:  [327, 0, 292, 194],
    }],
    time:   11_000,
    view:   WHOLE,
};

/// Insert the water tank.
const TANK_IN: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_unit"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_tankfull"), &[
            (0, [0, -240, 0], 0, 0),
            (500, [0, -240, 0], SEEN, 0),
            (1_000, [0, -240, 0], SEEN, 0),
            (2_200, [0; 3], SEEN, 0),
        ]),
    ],
    rain:   None,
    jets:   &[],
    time:   4_600,
    view:   WHOLE,
};

/// Take the full water tank out and insert it empty.
const TANK_OUT: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_unit"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_tankfull"), &[
            (700, [0; 3], SEEN, 0),
            (1_900, [0, -240, 0], SEEN, 0),
            (2_600, [0, -240, 0], 0, 0),
        ]),
        piece(parts!("m_tank"), &[
            (3_000, [0, -240, 0], 0, 0),
            (3_700, [0, -240, 0], SEEN, 0),
            (4_200, [0, -240, 0], SEEN, 0),
            (5_400, [0; 3], SEEN, 0),
        ]),
    ],
    time: 7_500,
    ..TANK_IN
};

/// Fill descaler and water into the tank.
const DESCALER: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_unit"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_tankopen"), TANK_WAY),
        Piece { bias: BIAS, keys: TANK_WATER, parts: parts!("m_tankopenfull"), wet: Some([5_546, 4_200]) },
        piece(parts!("m_tanklid"), TANK_LID),
        Piece {
            bias:  FRONT,
            keys:  &[
                (2_100, [0, 0, 40], 0, 0),
                (2_600, [0; 3], SEEN, 0),
                (4_200, [0; 3], SEEN, 0),
                (4_600, [0, 0, 40], 0, 0),
            ],
            parts: parts!("m_bottletilt"),
            wet:   None,
        },
    ],
    jets: &[
        Jet {
            during: [3_000, 4_100],
            part:   const { Part::named(Family::Film, "strahl_rinse16") },
            place:  [316, 160, 292, 284],
        },
        Jet {
            during: [4_700, 7_000],
            part:   const { Part::named(Family::Film, "strahl_water5") },
            place:  [327, 0, 284, 220],
        },
    ],
    ..TANK
};

/// Put the water filter into the tank.
const FILTER: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_unit"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_filter"), &[
            (0, [0, -150, -14], 0, 0),
            (500, [0, -150, -34], SEEN, 0),
            (1_900, [0, -150, -34], SEEN, 0),
            (3_200, [0, -150, -241], SEEN, 0),
            (5_200, [0, -150, -241], SEEN, 0),
            (6_400, [0, 90, -241], SEEN, 0),
        ]),
        piece(parts!("m_tankopenfull"), &[(5_200, [0, -240, 0], SEEN, 0), (6_400, [0; 3], SEEN, 0)]),
        piece(parts!("m_tanklid"), &[
            (3_900, [0, -240, 100], 0, 0),
            (4_600, [0, -240, 0], SEEN, 0),
            (5_200, [0, -240, 0], SEEN, 0),
            (6_400, [0; 3], SEEN, 0),
        ]),
    ],
    rain:   None,
    jets:   &[],
    time:   8_000,
    view:   WHOLE,
};

/// Empty the grounds container.
const GROUNDS: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_tankfull"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_tray"), &[
            (700, [0; 3], SEEN, 0),
            (1_700, [0, -130, 0], SEEN, 0),
            (7_600, [0, -130, 0], SEEN, 0),
            (8_600, [0; 3], SEEN, 0),
        ]),
        piece(parts!("m_bin0"), &[
            (700, [0; 3], SEEN, 0),
            (1_700, [0, -130, 0], SEEN, 0),
            (2_200, [0, -130, 0], SEEN, 0),
            (3_100, [-60, -190, 110], SEEN, 0),
            (3_200, [-60, -190, 110], SEEN, 0),
            (4_100, [-60, -190, 110], SEEN, 11),
            (5_300, [-60, -190, 110], SEEN, 11),
            (6_100, [-60, -190, 110], SEEN, 0),
            (6_200, [-60, -190, 110], SEEN, 0),
            (7_200, [0, -130, 0], SEEN, 0),
            (7_600, [0, -130, 0], SEEN, 0),
            (8_600, [0; 3], SEEN, 0),
        ]),
        piece(parts!("m_pucks"), &[
            (3_900, [-65, -285, 100], 0, 0),
            (4_000, [-65, -285, 60], SEEN, 0),
            (4_700, [-65, -285, -700], SEEN, 0),
            (4_710, [-65, -285, -700], 0, 0),
        ]),
    ],
    rain:   None,
    jets:   &[],
    time:   10_000,
    view:   WHOLE,
};

/// Grounds container and drip tray on their way in.
const DRAWER: &[Key] =
    &[(0, [0, -130, 0], 0, 0), (500, [0, -130, 0], SEEN, 0), (1_000, [0, -130, 0], SEEN, 0), (2_000, [0; 3], SEEN, 0)];

/// Insert the empty grounds container.
const GROUNDS_IN: Reel = Reel {
    pieces: &[
        piece(parts!("m_machine"), REST),
        piece(parts!("m_tankfull"), REST),
        piece(parts!("m_flap"), REST),
        piece(parts!("m_tray"), DRAWER),
        piece(parts!("m_bin0"), DRAWER),
    ],
    time: 4_400,
    ..GROUNDS
};

/// Take the brew unit out, rinse it and put it in.
const BREW_UNIT: Reel = Reel {
    pieces: &[
        piece(parts!("r_machine"), REST),
        piece(parts!("r_unit"), REST),
        piece(parts!("r_brewunit"), &[
            (2_600, [0; 3], SEEN, 0),
            (3_700, [140, -90, -20], SEEN, 0),
            (7_600, [140, -90, -20], SEEN, 0),
            (8_700, [0; 3], SEEN, 0),
        ]),
        piece(parts!("r_tank"), &[
            (600, [0; 3], SEEN, 0),
            (1_200, [0, -130, 0], SEEN, 0),
            (1_700, [0, -200, 0], 0, 0),
            (9_300, [0, -200, 0], 0, 0),
            (9_800, [0, -130, 0], SEEN, 0),
            (10_400, [0; 3], SEEN, 0),
        ]),
    ],
    rain:   None,
    jets:   &[Jet {
        during: [4_200, 6_900],
        part:   const { Part::named(Family::Film, "strahl_water5") },
        place:  [393, 0, 187, 187],
    }],
    time:   11_500,
    view:   SIDE,
};

/// Lid of the hopper.
const HOPPER_LID: &[Key] = &[
    (700, [0; 3], SEEN, 0),
    (1_150, [0, 0, 65], SEEN, 0),
    (1_600, [0, 0, 130], 0, 0),
    (6_100, [0, 0, 130], 0, 0),
    (6_600, [0, 0, 65], SEEN, 0),
    (7_100, [0; 3], SEEN, 0),
];

/// Fill in beans.
const BEANS: Reel = Reel {
    pieces: &[
        piece(parts!("h_machine"), REST),
        piece(parts!("h_beans"), &[(2_100, [0; 3], 0, 0), (4_500, [0; 3], SEEN, 0)]),
        piece(parts!("h_funnelflap"), REST),
        piece(parts!("h_hopperlid"), HOPPER_LID),
    ],
    rain:   Some([2_000, 5_200]),
    jets:   &[],
    time:   8_300,
    view:   HOPPER,
};

/// Fill in ground coffee.
const POWDER: Reel = Reel {
    pieces: &[
        piece(parts!("h_machine"), REST),
        piece(parts!("h_beans"), REST),
        piece(parts!("h_hopperlid"), REST),
        piece(parts!("h_funnelflap"), &[
            (900, [0; 3], SEEN, 0),
            (1_000, [0; 3], 0, 0),
            (4_800, [0; 3], 0, 0),
            (4_900, [0; 3], SEEN, 0),
        ]),
        piece(parts!("h_funnelopen"), &[
            (900, [0; 3], 0, 0),
            (1_000, [0; 3], SEEN, 0),
            (4_800, [0; 3], SEEN, 0),
            (4_900, [0; 3], 0, 0),
        ]),
        Piece {
            bias:  FRONT,
            keys:  &[
                (1_400, [0, -20, 20], 0, 0),
                (1_800, [0, 10, 0], SEEN, 0),
                (2_600, [0, 10, 0], SEEN, 0),
                (2_900, [0, 10, 0], 0, 0),
                (4_100, [0, 10, 0], 0, 0),
                (4_250, [0, 10, 0], SEEN, 0),
                (4_600, [0, -20, 20], 0, 0),
            ],
            parts: parts!("h_scoop"),
            wet:   None,
        },
        Piece {
            bias:  FRONT,
            keys:  &[
                (2_600, [0, 12, 0], 0, 0),
                (2_900, [0, 12, 0], SEEN, 0),
                (4_100, [0, 12, 0], SEEN, 0),
                (4_300, [0, 12, 0], 0, 0),
            ],
            parts: parts!("h_scooptip"),
            wet:   None,
        },
    ],
    rain:   None,
    jets:   &[],
    time:   6_600,
    view:   HOPPER,
};

/// Vessel that is put below the outlet.
const VESSEL: &[Key] =
    &[(0, [0, -130, 0], 0, 0), (400, [0, -130, 0], SEEN, 0), (900, [0, -130, 0], SEEN, 0), (1_900, [0; 3], SEEN, 0)];

/// Water levels of the empty and of the full vessel.
const VESSEL_LEVELS: [i16; 2] = [6_422, 5_448];

/// Clean the milk container.
const CLEAN_MILK: Reel = Reel {
    pieces: &[
        piece(parts!("z_machine"), REST),
        piece(parts!("z_unit"), REST),
        piece(parts!("z_milknoknob"), REST),
        piece(parts!("z_knob0"), &[
            (3_000, [0; 3], SEEN, 0),
            (4_000, [0; 3], SEEN, 11),
            (11_300, [0; 3], SEEN, 11),
            (11_900, [0; 3], SEEN, 0),
        ]),
        piece(parts!("z_vessel"), VESSEL),
        Piece {
            bias:  4,
            keys:  &[(4_700, [0; 3], 0, 0), (5_200, [0; 3], SEEN, 0), (7_000, [0; 3], SEEN, 0), (8_500, [0; 3], 50, 0)],
            parts: parts!("z_vesselfull"),
            wet:   Some(VESSEL_LEVELS),
        },
        Piece {
            bias:  4,
            keys:  &[(6_400, [0; 3], 0, 0), (8_400, [0; 3], SEEN, 0)],
            parts: parts!("z_vesselwater"),
            wet:   Some(VESSEL_LEVELS),
        },
    ],
    rain:   None,
    jets:   &[
        Jet {
            during: [4_600, 6_600],
            part:   const { Part::named(Family::Film, "strahl_milk3") },
            place:  [367, 161, 287, 262],
        },
        Jet {
            during: [6_500, 9_200],
            part:   const { Part::named(Family::Film, "strahl_rinse6") },
            place:  [367, 161, 262, 231],
        },
    ],
    time:   12_500,
    view:   OUTLET,
};

/// Water that rinses the milk container, whose knob is at Clean.
const RINSE: Reel = Reel {
    pieces: &[
        piece(parts!("z_machine"), REST),
        piece(parts!("z_unit"), REST),
        piece(parts!("z_milknoknob"), REST),
        piece(parts!("z_knob0"), &[(0, [0; 3], SEEN, 11)]),
        piece(parts!("z_vessel"), REST),
        Piece { bias: 4, keys: REST, parts: parts!("z_vesselwater"), wet: Some(VESSEL_LEVELS) },
    ],
    jets: &[],
    ..CLEAN_MILK
};

/// Place a vessel while the water circuit runs empty.
const CIRCUIT: Reel = Reel {
    pieces: &[
        piece(parts!("z_machine"), REST),
        piece(parts!("z_unit"), REST),
        piece(parts!("z_spout"), REST),
        piece(parts!("z_vessel"), &[
            (0, [-71, -130, 0], 0, 0),
            (400, [-71, -130, 0], SEEN, 0),
            (600, [-71, -130, 0], SEEN, 0),
            (1_600, [-71, 0, 0], SEEN, 0),
        ]),
        Piece {
            bias:  4,
            keys:  &[(2_200, [-71, 0, 0], 0, 0), (2_700, [-71, 0, 0], SEEN, 0)],
            parts: parts!("z_vesselwater"),
            wet:   Some(VESSEL_LEVELS),
        },
    ],
    rain:   None,
    jets:   &[Jet {
        during: [2_200, 6_600],
        part:   const { Part::named(Family::Film, "strahl_rinse6") },
        place:  [295, 148, 277, 222],
    }],
    time:   8_600,
    view:   OUTLET,
};

/// Camera: how 1 mm to the right, to the back and up moves a part, in 1/256
/// of a point to the right and down and of a unit of the depth.
#[derive(Clone, Copy)]
struct View {
    /// Moves.
    axes:  [[i16; 3]; 3],
    /// Weight of the depth for a level of water in 1/16 of a point.
    slope: i16,
}

/// Time in ms, place in mm to the right, to the back and up, opacity, and
/// number of the picture of a part that turns. Between two of them the part
/// moves softly.
type Key = (u32, [i16; 3], u8, u8);

/// Part that moves.
struct Piece {
    /// Depth by which it may be behind.
    bias:  u8,
    /// Keys.
    keys:  &'static [Key],
    /// Parts with the colours and with the depth.
    parts: [Option<Part>; 2],
    /// Water level at the begin and at the end of all streams, `None` for a
    /// part that is always whole.
    wet:   Option<[i16; 2]>,
}

/// Stream.
struct Jet {
    /// Begin and end in ms.
    during: [u32; 2],
    /// Part.
    part:   Option<Part>,
    /// Distance from the left, from the top where it begins, and where it
    /// lands at its begin and at its end.
    place:  [i16; 4],
}

/// Loop.
struct Reel {
    /// Streams.
    jets:   &'static [Jet],
    /// Parts.
    pieces: &'static [Piece],
    /// Begin and end of beans that fall.
    rain:   Option<[u32; 2]>,
    /// Length in ms.
    time:   u32,
    /// Camera.
    view:   View,
}

/// Create a part.
const fn piece(parts: [Option<Part>; 2], keys: &'static [Key]) -> Piece { Piece { bias: BIAS, keys, parts, wet: None } }

/// Draw a hand movement after this `time` in ms. Returns whether it is
/// there.
pub fn draw(hand: Hand, time: u32, scene: &mut Scene) -> bool {
    let reel = match hand {
        Hand::Beans => &BEANS,
        Hand::BrewUnit => &BREW_UNIT,
        Hand::Circuit => &CIRCUIT,
        Hand::CleanMilk => &CLEAN_MILK,
        Hand::Cup => &CUP_IN,
        Hand::CupAway => &CUP_OUT,
        Hand::Descaler => &DESCALER,
        Hand::Filter => &FILTER,
        Hand::Grounds => &GROUNDS,
        Hand::GroundsIn => &GROUNDS_IN,
        Hand::MilkIn => &MILK_IN,
        Hand::Powder => &POWDER,
        Hand::SpoutIn => &SPOUT_IN,
        Hand::Tank => &TANK,
        Hand::TankIn => &TANK_IN,
        Hand::TankOut => &TANK_OUT,
    };
    let at = time.checked_rem(reel.time).unwrap_or_default();
    if !build(reel, at, filled(reel, at), scene) {
        return false;
    }
    for jet in reel.jets {
        pour(jet, at, scene);
    }
    if let Some([begin, end]) = reel.rain.filter(|&[begin, end]| (begin..end).contains(&at)) {
        rain(at.saturating_sub(begin), end.saturating_sub(begin), reel.view, scene);
    }
    true
}

/// Draw the parts of a loop with water up to a share of 1000. Returns whether
/// they are there.
fn build(reel: &Reel, at: u32, level: u32, scene: &mut Scene) -> bool {
    let is_there = |piece: &Piece| piece.parts.into_iter().all(|part| part.is_some_and(|own| scene.has(own)));
    if !reel.pieces.iter().all(is_there) {
        return false;
    }
    for piece in reel.pieces {
        place(piece, reel, at, level, scene);
    }
    true
}

/// Draw the milk container while water has flowed through it for a `time` in
/// ms, and the vessel with this percent of it. Returns whether it is there.
pub fn clean(time: u32, percent: u8, scene: &mut Scene) -> bool {
    let level = u32::from(percent.min(100)).saturating_mul(10);
    let surface = between(262, 231, level).saturating_cast();
    let jet = Jet {
        during: [0, u32::MAX],
        part:   const { Part::named(Family::Film, "strahl_rinse6") },
        place:  [367, 161, surface, surface],
    };
    let is_there = build(&RINSE, 0, level, scene);
    if is_there {
        pour(&jet, time, scene);
    }
    is_there
}

/// Get how much of 1000 all streams have brought.
fn filled(reel: &Reel, at: u32) -> u32 {
    let (Some(first), Some(last)) = (reel.jets.first(), reel.jets.last()) else { return 1_000 };
    let (begin, end) = (first.during[0], last.during[1]);
    at.saturating_sub(begin).saturating_mul(1_000).checked_div(end.saturating_sub(begin)).unwrap_or(0).min(1_000)
}

/// Get a number between two others, by a share of 1000.
fn between(one: i32, next: i32, share: u32) -> i32 {
    let way = next.saturating_sub(one).saturating_mul(share.saturating_cast());
    one.saturating_add(way.checked_div(1_000_i32).unwrap_or_default())
}

/// Get the place of a part, its opacity and the number of its picture.
fn now(keys: &[Key], at: u32) -> Option<([i32; 3], u8, u8)> {
    let after = keys.partition_point(|key| key.0 <= at);
    let last = after.checked_sub(1).and_then(|place| keys.get(place)).or_else(|| keys.first())?;
    let next = keys.get(after).or_else(|| keys.last())?;
    let whole = next.0.saturating_sub(last.0);
    let part = at.saturating_sub(last.0).saturating_mul(1_000).checked_div(whole).unwrap_or(0).min(1_000);
    // It begins and ends softly.
    let share = part.saturating_mul(part).saturating_mul(3_000_u32.saturating_sub(part.saturating_mul(2)));
    let soft = share.wrapping_div(1_000_000);
    let ([x0, y0, z0], [x1, y1, z1]) = (last.1.map(i32::from), next.1.map(i32::from));
    let byte = |one: u8, other: u8| between(one.into(), other.into(), soft).saturating_cast();
    let own = [between(x0, x1, soft), between(y0, y1, soft), between(z0, z1, soft)];
    Some((own, byte(last.2, next.2), byte(last.3, next.3)))
}

/// Get the shift of a picture and of its depth for a place in the room.
fn shift([x, y, z]: [i32; 3], view: View) -> [i32; 3] {
    let [right, back, up] = view.axes.map(|axis| axis.map(i32::from));
    let mut all = right.into_iter().zip(back).zip(up).map(|((one, two), three)| {
        let sum = x.saturating_mul(one).saturating_add(y.saturating_mul(two)).saturating_add(z.saturating_mul(three));
        sum.saturating_add(128).wrapping_shr(8)
    });
    [(); 3].map(|()| all.next().unwrap_or_default())
}

/// Draw a part.
fn place(piece: &Piece, reel: &Reel, at: u32, filled: u32, scene: &mut Scene) {
    let [Some(first), Some(second)] = piece.parts else { return };
    let Some((room, alpha, turn)) = now(piece.keys, at).filter(|own| own.1 > 0) else { return };
    // The pictures of a part that turns follow each other with their depth.
    let more = u16::from(turn).saturating_mul(2);
    let [colour, depth] = [first, second].map(|part| Part::new(part.get().saturating_add(more)));
    let Some(picture) = scene.album().and_then(|album| album.find(colour)) else { return };
    let [right, down, far] = shift(room, reel.view);
    let [left, top] = [picture.entry.x, picture.entry.y].map(i32::from);
    let wet = piece.wet.map(|[low, high]| Plane {
        depth: reel.view.slope,
        edge:  between(low.into(), high.into(), filled).saturating_sub(top.saturating_mul(16)).saturating_cast(),
    });
    scene.add(Shape::Solid(Solid {
        alpha,
        bias: piece.bias,
        colour,
        depth,
        dim: u8::MAX,
        far: far.saturating_cast(),
        place: [left.saturating_add(right), top.saturating_add(down)].map(i32::saturating_cast),
        wet,
    }));
}

/// Draw a stream, whose front and tail fall.
fn pour(jet: &Jet, at: u32, scene: &mut Scene) {
    let [begin, end] = jet.during;
    let Some(own) = jet.part.filter(|_| at >= begin && at < end.saturating_add(600)) else { return };
    let Some(picture) = scene.album().and_then(|album| album.find(own)) else { return };
    let [x, top, low, high] = jet.place.map(i32::from);
    let share = at.saturating_sub(begin).saturating_mul(1_000).checked_div(end.saturating_sub(begin));
    let bottom = between(low, high, share.unwrap_or_default().min(1_000));
    let fallen = |since: u32, pull: u32| {
        since
            .saturating_mul(since)
            .wrapping_div(1_000)
            .saturating_mul(pull)
            .wrapping_div(1_000)
            .saturating_cast::<i32>()
    };
    let front = top.saturating_add(fallen(at.saturating_sub(begin), 1_600)).min(bottom);
    let tail = top.saturating_add(fallen(at.saturating_sub(end), 750));
    let (width, height) = (picture.entry.width, i32::from(picture.entry.height));
    let first = tail.max(bottom.saturating_sub(height));
    if first >= front {
        return;
    }
    let row = height.saturating_sub(bottom.saturating_sub(first)).saturating_cast();
    let frame = at.saturating_mul(60).wrapping_div(1_000).checked_rem(picture.entry.count.into()).unwrap_or_default();
    scene.picture(Layer {
        alpha:  u8::MAX,
        frame:  frame.saturating_cast(),
        paint:  Paint::Own(u8::MAX),
        part:   own,
        place:  [x.saturating_sub(i32::from(width).wrapping_shr(1)), first].map(i32::saturating_cast),
        window: Some(Window { from: [0, row], size: [width, front.saturating_sub(first).saturating_cast()] }),
    });
}

/// Draw beans that fall into the hopper for a `whole` time.
fn rain(at: u32, whole: u32, view: View, scene: &mut Scene) {
    const FALL: u32 = 390;
    let beans = [parts!("h_bean0"), parts!("h_bean1"), parts!("h_bean2")];
    for number in 0..9_u32 {
        let phase = at.saturating_add(number.saturating_mul(47));
        let (round, time) = (phase.wrapping_div(FALL), phase.wrapping_rem(FALL));
        if phase < FALL || round.saturating_mul(FALL) > whole {
            continue;
        }
        // The golden ratio spreads them.
        let seed = round.saturating_mul(9).saturating_add(number);
        let spread = |factor: u32, room: u32| {
            seed.saturating_mul(factor).wrapping_rem(1_000).saturating_mul(room).wrapping_div(1_000)
        };
        let x = spread(618, 32).saturating_add(20).saturating_cast::<i32>();
        let y = spread(382, 100).saturating_cast::<i32>().saturating_sub(195);
        let drop = time.saturating_mul(time).wrapping_div(1_000).saturating_mul(1_265).wrapping_div(1_000);
        let z = 180_i32.saturating_sub(drop.saturating_cast());
        let [right, down, _] = shift([x, y, z], view);
        let parts = beans.get(seed.wrapping_rem(3).saturating_cast::<usize>()).copied().unwrap_or_default();
        let [Some(colour), Some(depth)] = parts else { continue };
        let Some(picture) = scene.album().and_then(|album| album.find(colour)) else { continue };
        let [left, top] = [picture.entry.x, picture.entry.y].map(i32::from);
        scene.add(Shape::Solid(Solid {
            alpha: SEEN,
            bias: FRONT,
            colour,
            depth,
            dim: u8::MAX,
            far: 0,
            place: [left.saturating_add(right), top.saturating_add(down)].map(i32::saturating_cast),
            wet: None,
        }));
    }
}
