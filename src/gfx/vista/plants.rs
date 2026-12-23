//! The trees of the heath and the fens: their leaves, how they stand in the wind, and roots that stand in water.

use super::base::rgb;
use super::tree::{self, Leaf, Sprite};
use super::wild;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plant {
    Birch,
    Pine,
    BogPine,
    Juniper,
    Rowan,
    Gorse,
    Alder,
    Willow,
    Snag,
    Dead,
    DeadBirch,
}
use Plant::{Alder, Birch, BogPine, Dead, DeadBirch, Gorse, Juniper, Pine, Rowan, Snag, Willow};

const BIRCH_LEAF: Leaf = Leaf {
    deep: rgb(78, 92, 46),
    own: rgb(106, 118, 60),
    young: rgb(142, 146, 80),
    wide: 2.4,
    tall: 2.6,
    ragged: 0.60,
    turn: 1.0,
};
const PINE_LEAF: Leaf = Leaf {
    deep: rgb(42, 62, 48),
    own: rgb(60, 82, 56),
    young: rgb(92, 108, 66),
    wide: 3.4,
    tall: 1.9,
    ragged: 0.65,
    turn: 0.1,
};
const JUNIPER_LEAF: Leaf = Leaf {
    deep: rgb(38, 54, 46),
    own: rgb(58, 76, 60),
    young: rgb(94, 110, 82),
    wide: 1.9,
    tall: 3.6,
    ragged: 0.60,
    turn: 0.1,
};
const ROWAN_LEAF: Leaf = Leaf {
    deep: rgb(58, 76, 40),
    own: rgb(86, 104, 50),
    young: rgb(124, 132, 66),
    wide: 2.8,
    tall: 2.2,
    ragged: 0.60,
    turn: 1.0,
};
const ALDER_LEAF: Leaf = Leaf {
    deep: rgb(40, 58, 38),
    own: rgb(60, 82, 46),
    young: rgb(94, 110, 58),
    wide: 2.8,
    tall: 2.4,
    ragged: 0.55,
    turn: 1.0,
};
const WILLOW_LEAF: Leaf = Leaf {
    deep: rgb(62, 80, 50),
    own: rgb(92, 110, 68),
    young: rgb(130, 144, 94),
    wide: 1.7,
    tall: 4.6,
    ragged: 0.55,
    turn: 1.0,
};

/// A birch that the water has killed: white still, but its fine twigs are gone.
const DEAD_BIRCH: tree::Habit = tree::Habit {
    stem: (0.26, 0.44),
    wide: (0.14, 0.27),
    boughs: (6.0, 11.0),
    bough: 0.46,
    clumps: 2.4,
    clump: 0.045,
    leader: 0.94,
    crook: 1.1,
    lean: 0.20,
    trunk: 0.020,
    thick: 0.0,
    ..tree::BIRCH
};
/// A birch on the open heath, bent by the wind all its life (see `Sprite::leaning`).
const HEATH_BIRCH: tree::Habit = tree::Habit {
    stem: (0.20, 0.38),
    wide: (0.20, 0.32),
    waist: 0.46,
    point: 0.70,
    boughs: (7.0, 12.0),
    leader: 0.86,
    crook: 1.0,
    lean: 0.36,
    trunk: 0.021,
    ..tree::BIRCH
};
/// An old pine by itself: a crooked stem and a broad, flat crown in storeys.
const LONE_PINE: tree::Habit = tree::Habit {
    stem: (0.36, 0.56),
    wide: (0.30, 0.44),
    waist: 0.60,
    point: 0.50,
    boughs: (7.0, 11.0),
    bough: 0.44,
    clumps: 7.0,
    clump: 0.050,
    flat: 0.46,
    crook: 1.7,
    lean: 0.24,
    trunk: 0.032,
    ..tree::PINE
};
/// A dwarf pine on a bog, thin and open, with needles almost down to the moss.
const BOG_PINE: tree::Habit = tree::Habit {
    stem: (0.12, 0.30),
    wide: (0.20, 0.32),
    waist: 0.40,
    point: 0.70,
    boughs: (7.0, 11.0),
    bough: 0.42,
    clumps: 4.0,
    clump: 0.056,
    flat: 0.60,
    crook: 1.8,
    lean: 0.24,
    trunk: 0.024,
    ..tree::PINE
};
/// A juniper: a dense dark flame of needles from the ground up.
const JUNIPER: tree::Habit = tree::Habit {
    stem: (0.01, 0.05),
    wide: (0.15, 0.28),
    waist: 0.34,
    point: 0.55,
    boughs: (6.0, 10.0),
    bough: 0.62,
    clumps: 7.0,
    clump: 0.066,
    flat: 1.45,
    leader: 0.90,
    crook: 0.4,
    lean: 0.10,
    trunk: 0.020,
    bark: tree::Bark::Fir,
    thick: 0.80,
};
/// A rowan or a thorn on the moor: small, low, a round crown on a short stem.
const ROWAN: tree::Habit = tree::Habit {
    stem: (0.16, 0.30),
    wide: (0.30, 0.44),
    waist: 0.50,
    point: 0.55,
    boughs: (6.0, 9.0),
    leader: 0.55,
    crook: 1.1,
    lean: 0.26,
    trunk: 0.030,
    thick: 0.62,
    ..tree::BEECH
};
/// An alder: a dark pointed crown of small clumps, open below.
const ALDER: tree::Habit = tree::Habit {
    stem: (0.22, 0.38),
    wide: (0.20, 0.30),
    waist: 0.36,
    point: 0.70,
    boughs: (9.0, 14.0),
    bough: 0.46,
    clumps: 6.0,
    clump: 0.050,
    flat: 0.80,
    leader: 0.88,
    crook: 0.8,
    lean: 0.14,
    trunk: 0.022,
    bark: tree::Bark::Fir,
    thick: 0.66,
};
/// A willow that leans over the water: a short thick stem, boughs that hang.
const WILLOW: tree::Habit = tree::Habit {
    stem: (0.14, 0.26),
    wide: (0.42, 0.60),
    waist: 0.50,
    point: 0.50,
    boughs: (9.0, 13.0),
    bough: 0.42,
    clumps: 7.0,
    clump: 0.060,
    flat: 1.35,
    leader: 0.46,
    crook: 1.1,
    lean: 0.34,
    trunk: 0.042,
    bark: tree::Bark::Oak,
    thick: 0.42,
};
/// Gorse: thorns so thick that nobody sees a stem, wider than it is high.
pub const GORSE: tree::Habit = tree::Habit {
    stem: (-0.16, -0.06),
    wide: (0.48, 0.80),
    waist: 0.27,
    point: 0.50,
    boughs: (11.0, 16.0),
    bough: 0.40,
    clumps: 11.0,
    clump: 0.095,
    flat: 0.95,
    leader: 0.25,
    crook: 0.7,
    lean: 0.10,
    trunk: 0.016,
    bark: tree::Bark::Fir,
    thick: 0.62,
};

impl Plant {
    /// Grows one, in a green of its own (see `Leaf::own`), bent by a `wind` from the west (above 0) or from the east.
    pub fn grow(self, tall: f32, wind: f32, (warm, dark): (f32, f32), seed: u32) -> Sprite {
        let of =
            |h: &tree::Habit, l: &Leaf| tree::grow(h, Some(&l.own(warm, dark)), tall, seed).leaning(wind);
        match self {
            Birch => of(&HEATH_BIRCH, &BIRCH_LEAF),
            Pine => of(&LONE_PINE, &PINE_LEAF),
            BogPine => of(&BOG_PINE, &PINE_LEAF),
            Juniper => of(&JUNIPER, &JUNIPER_LEAF),
            Rowan => of(&ROWAN, &ROWAN_LEAF),
            Gorse => wild::gorse(tall, 0.27 + 0.12 * warm, seed),
            Alder => {
                let mut s = of(&ALDER, &ALDER_LEAF);
                if tall > 24.0 {
                    wild::stilts(&mut s, tall, seed);
                }
                s
            }
            Willow => of(&WILLOW, &WILLOW_LEAF),
            Snag => wild::snag(tall, wind, seed),
            Dead => tree::grow(&tree::DEAD, None, tall, seed).leaning(wind),
            DeadBirch => tree::grow(&DEAD_BIRCH, None, tall, seed).leaning(wind),
        }
    }
    /// Half the width of its crown.
    pub fn wide(self, tall: f32) -> f32 {
        tall * match self {
            Birch => 0.26,
            Pine => 0.38,
            BogPine | Alder => 0.25,
            Juniper => 0.22,
            Rowan => 0.38,
            Gorse => 0.80,
            Willow => 0.52,
            Snag => 0.10,
            Dead | DeadBirch => 0.20,
        }
    }
}
