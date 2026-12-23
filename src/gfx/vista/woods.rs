//! The trees of the green woods: which kinds there are, their greens, and which of them grow together.

use super::base::{Rgb, mix, rgb};
use super::tree::{self, Leaf, Sprite};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Oak,
    Beech,
    Birch,
    Pine,
    Fir,
    Dead,
}
use Kind::{Beech, Birch, Dead, Fir, Oak, Pine};

/// Kinds that grow together. The two in the middle lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mix(pub [Kind; 4]);
impl Mix {
    pub const COLD: &[Self] = &[
        Self([Pine, Fir, Fir, Birch]),
        Self([Fir, Pine, Fir, Dead]),
        Self([Birch, Fir, Pine, Fir]),
        Self([Fir, Birch, Fir, Fir]),
        Self([Fir, Pine, Pine, Birch]),
    ];
    pub const RED: &[Self] = &[
        Self([Birch, Beech, Oak, Fir]),
        Self([Oak, Beech, Beech, Birch]),
        Self([Beech, Birch, Birch, Pine]),
        Self([Fir, Beech, Birch, Oak]),
        Self([Birch, Oak, Beech, Pine]),
    ];
    pub const GREEN: &[Self] = &[
        Self([Birch, Oak, Beech, Fir]),
        Self([Oak, Birch, Birch, Fir]),
        Self([Birch, Pine, Pine, Fir]),
        Self([Birch, Fir, Fir, Beech]),
        Self([Fir, Beech, Beech, Oak]),
        Self([Pine, Oak, Birch, Oak]),
        Self([Beech, Fir, Pine, Birch]),
        Self([Oak, Pine, Birch, Beech]),
        Self([Birch, Oak, Oak, Pine]),
    ];
    /// The kind at `t`, from 0 to 1.
    pub fn pick(self, t: f32) -> Kind {
        self.0[((t * 4.0).max(0.0) as usize).min(3)]
    }
}

/// What the land wears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dress {
    Summer,
    Autumn,
    Snow,
}

/// How the colours of a stretch differ from those of another: what it wears, and whether its greens are warmer or
/// cooler, darker or paler (-1 to 1).
#[derive(Clone, Copy)]
pub struct Tint {
    pub dress: Dress,
    pub warm: f32,
    pub dark: f32,
}
impl Tint {
    /// Ground and far woods.
    pub fn on(&self, c: Rgb) -> Rgb {
        let k = 1.0 - 0.10 * self.dark;
        let c = [c[0] * k * (1.0 + 0.09 * self.warm), c[1] * k, c[2] * k * (1.0 - 0.10 * self.warm)];
        if self.dress != Dress::Autumn {
            return c;
        }
        let l = c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
        mix(c, [l * 1.34, l * 0.98, l * 0.58], 0.78)
    }
    /// The leaves of one tree. In autumn each kind has its colour, and firs and pines stay green.
    pub fn leaf(&self, kind: Kind, l: &Leaf, warm: f32, dark: f32) -> Leaf {
        let (warm, dark) = (warm * 0.8 + self.warm, dark * 0.8 + self.dark);
        let turned = match kind {
            _ if self.dress != Dress::Autumn => None,
            Oak => Some([rgb(80, 54, 34), rgb(126, 82, 46), rgb(164, 114, 64)]),
            Beech => Some([rgb(86, 48, 34), rgb(134, 74, 46), rgb(168, 108, 66)]),
            Birch => Some([rgb(122, 92, 42), rgb(170, 132, 58), rgb(200, 164, 88)]),
            Pine | Fir | Dead => None,
        };
        match turned {
            // In a land where snow lies all year nothing is ever bare.
            None if self.dress == Dress::Snow => Leaf { turn: l.turn.min(0.9), ..l.own(warm, dark) },
            Some([deep, own, young]) => {
                Leaf { deep, own, young, turn: tree::RED, ..*l }.own(warm * 1.2, dark)
            }
            None => l.own(warm, dark),
        }
    }
}

pub const OAK_LEAF: Leaf = Leaf {
    deep: rgb(58, 76, 36),
    own: rgb(84, 102, 46),
    young: rgb(118, 128, 60),
    wide: 3.6,
    tall: 2.6,
    ragged: 0.55,
    turn: 1.0,
};
pub const BEECH_LEAF: Leaf = Leaf {
    deep: rgb(50, 74, 40),
    own: rgb(72, 98, 48),
    young: rgb(106, 124, 60),
    wide: 3.2,
    tall: 2.2,
    ragged: 0.50,
    turn: 1.0,
};
const BIRCH_LEAF: Leaf = Leaf {
    deep: rgb(76, 92, 46),
    own: rgb(102, 116, 58),
    young: rgb(136, 142, 76),
    wide: 2.4,
    tall: 2.6,
    ragged: 0.60,
    turn: 1.0,
};
const PINE_LEAF: Leaf = Leaf {
    deep: rgb(46, 68, 50),
    own: rgb(66, 88, 56),
    young: rgb(96, 110, 66),
    wide: 3.2,
    tall: 2.0,
    ragged: 0.65,
    turn: 0.1,
};

const FIR_LEAF: Leaf = Leaf {
    deep: rgb(34, 54, 42),
    own: rgb(54, 78, 54),
    young: rgb(88, 106, 66),
    wide: 4.4,
    tall: 2.6,
    ragged: 0.60,
    turn: 0.1,
};

/// A tree with its place on the ground.
pub struct Tree {
    pub kind: Kind,
    pub x: f32,
    pub z: f32,
    pub tall: f32,
    /// How far it has sunk into the air behind the others.
    pub air: f32,
    pub seed: u32,
}
impl Tree {
    /// Grows it, in a green of its own (see `Leaf::own`).
    pub fn sprite(&self, tint: Tint, warm: f32, dark: f32) -> Sprite {
        let (t, s) = (self.tall, self.seed);
        let green = |l: &Leaf| tint.leaf(self.kind, l, warm, dark);
        match self.kind {
            Oak => tree::grow(&tree::OAK, Some(&green(&OAK_LEAF)), t, s),
            Beech => tree::grow(&tree::BEECH, Some(&green(&BEECH_LEAF)), t, s),
            Birch => tree::grow(&tree::BIRCH, Some(&green(&BIRCH_LEAF)), t, s),
            Pine => tree::grow(&tree::PINE, Some(&green(&PINE_LEAF)), t, s),
            Fir => tree::fir(&green(&FIR_LEAF), t, 0.05 + 0.25 * (s % 4) as f32 / 3.0, s),
            Dead => tree::grow(&tree::DEAD, None, t, s),
        }
    }
    /// Half the width of its crown.
    pub fn wide(&self) -> f32 {
        self.tall
            * match self.kind {
                Oak => 0.46,
                Beech => 0.33,
                Birch => 0.21,
                Pine | Dead => 0.18,
                Fir => 0.17,
            }
    }
}
