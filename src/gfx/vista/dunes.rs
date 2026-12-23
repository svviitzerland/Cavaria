//! The dunes: a sea of sand worn by wind, and what rises out of it. Dice set by the place draw how each strip lies and what
//! stands on it before anything is painted.

use super::base::{Field, Noise, Rgb, lerp, mix, rgb, smooth};
use super::brush::{Brush, Dab};
use super::relief::{Mass, Range, Spot, View, Wear, apart, range};
use super::sand::{self, Crest, Heap, Hue, Look, SQUEEZE, Wind};
use super::thorn::Plant;
use super::tree::Dice;
use super::waste::{Breath, Form, Groves, Growth, Pool, Rock, Stage, Thing, cell, dim, peaks, round};
use super::{Place, Stand, Strip, W};
use Plant::{Acacia, Bleached, Cactus, Camelthorn, Log, Palm, Reed, Saltbush, Straw, Stump, Thorn};
use std::f32::consts::TAU;

/// What stands at the end of the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizon {
    /// Great star dunes over a floor of clay.
    Stars,
    /// A white pan of salt before a far wall of table mountains.
    Pan,
    /// Long crests one behind the other.
    Crests,
    /// Towers and arches of rock that rise out of the sand.
    Towers,
    /// A dry river bed with thorn trees under bare mountains.
    Wadi,
    /// Hills in coloured layers, and a wood that turned to stone.
    Painted,
    /// A pool with palms at the foot of a great dune.
    Oasis,
}
use Horizon::{Crests, Oasis, Painted, Pan, Stars, Towers, Wadi};

impl Horizon {
    const ALL: [Self; 7] = [Stars, Pan, Crests, Towers, Wadi, Painted, Oasis];
    /// No two stretches of a world side by side have the same one, and over seven stretches each comes up once.
    pub fn of(place: Place) -> Self {
        let mut dice = Dice::new(Place { stretch: 0, ..place }.salt() ^ 0x51F1_5EED);
        let (first, step) = ((dice.roll() * 7.0) as i64, 1 + (dice.roll() * 6.0) as i64);
        Self::ALL[(first + i64::from(place.stretch) * step).rem_euclid(7) as usize]
    }
    /// Lands without hills: there the ground runs out level to the sky.
    fn flat(self) -> bool {
        matches!(self, Pan | Towers)
    }
}

/// The sand of the play field, and the sands of the far land: gold, rose, red, white.
const HERE: Hue = Hue { deep: rgb(164, 124, 82), pale: rgb(198, 160, 108) };
const HUES: [Hue; 5] = [
    Hue { deep: rgb(192, 142, 92), pale: rgb(228, 184, 122) },
    Hue { deep: rgb(192, 132, 84), pale: rgb(230, 172, 108) },
    Hue { deep: rgb(184, 108, 60), pale: rgb(224, 148, 80) },
    Hue { deep: rgb(196, 166, 132), pale: rgb(230, 204, 166) },
    Hue { deep: rgb(180, 146, 104), pale: rgb(218, 188, 138) },
];
/// Rock from its darkest to its palest layer: red sandstone, ochre, chalk, brown granite, violet porphyry.
const ROCKS: [[Rgb; 2]; 5] = [
    [rgb(138, 80, 58), rgb(194, 130, 94)],
    [rgb(150, 110, 72), rgb(206, 166, 116)],
    [rgb(178, 164, 142), rgb(228, 216, 192)],
    [rgb(104, 82, 70), rgb(154, 126, 104)],
    [rgb(110, 80, 80), rgb(160, 122, 112)],
];

/// The layers of soft hills that the rain laid bare.
const CLAYS: [[Rgb; 5]; 4] = [
    // Rust and cream, violet and white, ochre and brown, grey clay with one red vein.
    [rgb(168, 92, 66), rgb(216, 188, 150), rgb(188, 124, 94), rgb(146, 78, 60), rgb(204, 154, 112)],
    [rgb(138, 100, 104), rgb(214, 178, 146), rgb(180, 118, 98), rgb(116, 84, 92), rgb(200, 146, 116)],
    [rgb(202, 158, 96), rgb(160, 112, 70), rgb(222, 194, 144), rgb(134, 92, 62), rgb(188, 140, 84)],
    [rgb(164, 144, 118), rgb(194, 172, 138), rgb(164, 94, 66), rgb(140, 124, 106), rgb(212, 190, 154)],
];
/// What all strips of a stretch have in common.
struct Common {
    horizon: Horizon,
    wind: Wind,
    hue: Hue,
    rock: [Rgb; 2],
    salt: u32,
}
impl Common {
    fn new(place: Place) -> Self {
        let salt = place.salt();
        let mut dice = Dice::new(salt);
        let mut one = |n: usize| (dice.roll() * n as f32) as usize % n;
        let (hue, rock, wind) = (HUES[one(HUES.len())], ROCKS[one(ROCKS.len())], one(2));
        Self { horizon: Horizon::of(place), wind: Wind(if wind == 0 { 1.0 } else { -1.0 }), hue, rock, salt }
    }
    /// The layers of the soft hills of this stretch.
    fn clays(&self) -> &'static [Rgb; 5] {
        &CLAYS[self.salt as usize / 7 % CLAYS.len()]
    }
    fn dice(&self, part: u32) -> Dice {
        Dice::new(self.salt ^ part.wrapping_mul(0x9E37_79B9))
    }
    /// The nearer, the more it is like the sand under our feet.
    fn hue(&self, layer: usize) -> Hue {
        HERE.towards(self.hue, [1.0, 0.9, 0.75, 0.55, 0.35][layer])
    }
}

// ---------------- The plan of a strip ----------------

/// What lies where there is little sand.
#[derive(Clone, Copy, PartialEq)]
enum Floor {
    /// Sand everywhere.
    Sand,
    /// Dark gravel, all sand blown out of it.
    Gravel,
    /// Pale clay that cracked while it dried.
    Clay,
    /// Salt in many-sided plates.
    Salt,
    /// Bare rock.
    Rock,
    /// Soft stone in many colours, layer on layer.
    Layers,
}
/// A dry river: it winds through the land at the depth `z`, and is `wide` to each side.
struct Bed {
    z: f32,
    wide: f32,
    turn: f32,
}
impl Bed {
    /// How far a place is from its bank, less than 0 inside.
    fn bank(&self, x: f32, z: f32) -> f32 {
        let a = x / W as f32 * TAU;
        let mid = self.z + 15.0 * (a * 3.0 + self.turn).sin() + 9.0 * (a * 7.0 + self.turn * 2.0).sin();
        (z - mid).abs() - self.wide * (1.0 + 0.35 * (a * 5.0 + self.turn * 3.0).sin())
    }
}
struct Lay {
    layer: usize,
    deep: f32,
    rise: f32,
    crests: Vec<Crest>,
    /// Mountains instead of sand.
    range: Option<Range>,
    /// How uneven the land is under the sand, and how far its back edge stands up.
    swell: f32,
    lift: f32,
    /// How many shoulders the back of the two nearest strips has over its whole width, and how high they are.
    brim: (i32, f32),
    floor: Floor,
    bed: Option<Bed>,
    pool: Option<Pool>,
    rocks: Vec<Rock>,
    plants: Vec<Growth>,
    /// Sand blown off a crest: where, and how far.
    blown: Vec<(f32, f32, f32)>,
}

impl Lay {
    fn new(c: &Common, layer: usize) -> Self {
        let mut dice = c.dice(layer as u32 + 1);
        let mut own = c.dice(layer as u32 + 90);
        let flat = c.horizon.flat();
        let mut l = Self {
            layer,
            deep: [280.0, 208.0, 170.0, 200.0, 280.0][layer],
            rise: if flat { [0.035, 0.13, 0.30, 0.42, 0.52] } else { [0.13, 0.17, 0.30, 0.42, 0.52] }[layer],
            crests: Vec::new(),
            range: None,
            swell: if flat { [1.0, 2.0, 3.0, 4.0, 8.0] } else { [5.0, 9.0, 12.0, 13.0, 9.0] }[layer],
            lift: if flat { [1.0, 1.0, 2.0, 5.0, 24.0] } else { [5.0, 9.0, 12.0, 14.0, 38.0] }[layer],
            brim: (own.from(5.0, 17.0) as i32, own.from(1.2, 4.4) * if c.horizon == Pan { 0.6 } else { 1.0 }),
            floor: Floor::Gravel,
            bed: None,
            pool: None,
            rocks: Vec::new(),
            plants: Vec::new(),
            blown: Vec::new(),
        };
        match c.horizon {
            Stars => l.stars(c, &mut dice),
            Crests => l.crests(c, &mut dice),
            Towers => l.towers(c, &mut dice),
            Pan => l.pan(c, &mut dice),
            Wadi => l.wadi(c, &mut dice),
            Oasis => l.oasis(c, &mut dice),
            Painted => l.painted(c, &mut dice),
        }
        l
    }
    /// Star dunes at uneven steps, the first one leads.
    fn heap_up(&mut self, c: &Common, dice: &mut Dice, high: (f32, f32), step: (f32, f32), back: (f32, f32)) {
        let mut tops: Vec<(f32, f32)> = Vec::new();
        for (k, x) in round(dice, step).into_iter().enumerate() {
            let tall = if k == 0 {
                high.1 * dice.from(0.88, 1.0)
            } else {
                lerp(high.0, high.1 * 0.66, dice.roll().powf(1.4))
            };
            let z = self.deep * dice.from(back.0, back.1);
            // The flank of a great dune swallows a small one all but its tip, and that would look like a stain.
            let flank = |(o, high): &(f32, f32)| high - apart(*o, x).abs() / 2.7;
            if tops.iter().map(flank).fold(0.0, f32::max) > 0.7 * tall {
                continue;
            }
            tops.push((x, tall));
            let dune =
                sand::star(c.wind, SQUEEZE[self.layer], (x, z), tall, tall * dice.from(2.2, 3.1), dice);
            if k < 2 && self.layer < 2 && tall > 30.0 {
                // It smokes at the top, and along the crest that runs away from there with the wind.
                self.blown.push((x, z, tall));
                let crest = &dune[usize::from(c.wind.0 > 0.0)].line;
                self.blown.extend(
                    [(3, 0.62), (7, 0.44)]
                        .map(|(k, share)| (crest[k][0].rem_euclid(W as f32), crest[k][1], tall * share)),
                );
            }
            self.crests.extend(dune);
        }
    }
    /// Long crests, row behind row.
    fn rows(&mut self, c: &Common, dice: &mut Dice, high: (f32, f32), rows: &[f32]) {
        for back in rows {
            for (k, x) in round(dice, (560.0, 940.0)).into_iter().enumerate() {
                let tall =
                    if k == 0 { high.1 } else { dice.from(high.0, high.1 * 0.85) } * (0.55 + 0.5 * back);
                let z = self.deep * (back + dice.swing() * 0.07);
                let long = dice.from(640.0, 1080.0);
                self.crests.extend(sand::wave(
                    c.wind,
                    SQUEEZE[self.layer],
                    (x, z),
                    long,
                    tall,
                    self.deep * dice.from(0.09, 0.16),
                    dice,
                ));
            }
        }
    }
    fn grow(&mut self, dice: &mut Dice, g: &Groves) {
        self.plants.extend(g.plant(dice));
    }
    /// Single rocks at uneven steps, each of them as tall as a tree.
    fn crags(&mut self, dice: &mut Dice, form: Form, step: (f32, f32), high: (f32, f32), wide: (f32, f32)) {
        for x in round(dice, step) {
            let (tall, z) = (dice.from(high.0, high.1), self.deep - dice.from(14.0, 46.0));
            self.rocks.push(Rock { form, x, z, tall, wide: tall * dice.from(wide.0, wide.1) });
        }
    }
    /// Boulders near a few places.
    fn boulders(&mut self, dice: &mut Dice, step: (f32, f32), wide: (f32, f32)) {
        for x in round(dice, step) {
            let (w, z) = (dice.from(wide.0, wide.1), self.deep - dice.from(16.0, 40.0));
            for (off, share) in [(0.0, 1.0), (0.66, 0.5), (-0.6, 0.36)] {
                if off == 0.0 || dice.roll() < 0.6 {
                    let (wide, tall) = (w * share, w * share * dice.from(0.42, 0.60));
                    self.rocks.push(Rock {
                        form: Form::Boulder,
                        x: x + off * w,
                        z: z - off.abs() * 6.0,
                        tall,
                        wide,
                    });
                }
            }
        }
    }

    fn stars(&mut self, c: &Common, dice: &mut Dice) {
        self.floor = if dice.roll() < 0.7 { Floor::Clay } else { Floor::Gravel };
        match self.layer {
            0 => self.heap_up(c, dice, (32.0, 134.0), (250.0, 520.0), (0.45, 0.66)),
            1 => self.heap_up(c, dice, (16.0, 54.0), (260.0, 520.0), (0.45, 0.70)),
            2 => {
                self.heap_up(c, dice, (12.0, 40.0), (300.0, 560.0), (0.45, 0.75));
                self.grow(
                    dice,
                    &Groves {
                        step: (120.0, 330.0),
                        back: (110.0, 160.0),
                        lead: &[(Camelthorn, 9.0, 16.0), (Bleached, 9.0, 15.0)],
                        under: &[(Thorn, 3.0, 5.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            3 => {
                self.heap_up(c, dice, (16.0, 58.0), (420.0, 760.0), (0.55, 0.85));
                self.grow(
                    dice,
                    &Groves {
                        step: (240.0, 560.0),
                        back: (140.0, 190.0),
                        lead: &[(Camelthorn, 26.0, 46.0), (Bleached, 26.0, 40.0)],
                        under: &[(Thorn, 6.0, 12.0), (Straw, 5.0, 9.0)],
                        empty: 0.4,
                        many: 3,
                    },
                );
            }
            _ => {
                self.heap_up(c, dice, (18.0, 66.0), (560.0, 900.0), (0.80, 0.94));
                self.grow(
                    dice,
                    &Groves {
                        step: (230.0, 520.0),
                        back: (226.0, 268.0),
                        lead: &[(Bleached, 74.0, 108.0), (Camelthorn, 72.0, 104.0), (Thorn, 22.0, 36.0)],
                        under: &[(Straw, 9.0, 17.0), (Straw, 7.0, 13.0), (Thorn, 10.0, 22.0)],
                        empty: 0.45,
                        many: 3,
                    },
                );
            }
        }
    }
    fn crests(&mut self, c: &Common, dice: &mut Dice) {
        match self.layer {
            0 => self.rows(c, dice, (34.0, dice_high(c, 60.0, 96.0)), &[0.86, 0.56, 0.26]),
            1 => self.rows(c, dice, (28.0, 58.0), &[0.80, 0.42]),
            2 => self.rows(c, dice, (22.0, 48.0), &[0.80, 0.40]),
            3 => {
                self.rows(c, dice, (20.0, 52.0), &[0.80, 0.34]);
                self.grow(
                    dice,
                    &Groves {
                        step: (420.0, 800.0),
                        back: (140.0, 190.0),
                        lead: &[(Thorn, 9.0, 16.0)],
                        under: &[(Straw, 5.0, 9.0)],
                        empty: 0.4,
                        many: 3,
                    },
                );
            }
            _ => {
                self.rows(c, dice, (24.0, 58.0), &[0.88]);
                self.grow(
                    dice,
                    &Groves {
                        step: (330.0, 640.0),
                        back: (226.0, 268.0),
                        lead: &[(Thorn, 20.0, 34.0), (Straw, 14.0, 22.0)],
                        under: &[(Straw, 8.0, 16.0)],
                        empty: 0.35,
                        many: 3,
                    },
                );
            }
        }
        if self.layer < 2 {
            let line = self.crests.iter().filter(|c| c.line.len() > 30).flat_map(|c| &c.line).step_by(23);
            self.blown = line
                .filter(|p| p[2] > 30.0)
                .map(|p| (p[0].rem_euclid(W as f32), p[1], p[2]))
                .take(5)
                .collect();
        }
    }
    fn towers(&mut self, c: &Common, dice: &mut Dice) {
        match self.layer {
            0 => {
                for (k, x) in round(dice, (190.0, 470.0)).into_iter().enumerate() {
                    let form = if k == 0 || dice.roll() < 0.55 { Form::Mesa } else { Form::Tower };
                    let tall = if k == 0 { dice.from(74.0, 104.0) } else { dice.from(26.0, 70.0) };
                    let wide = if matches!(form, Form::Mesa) {
                        dice.from(46.0, 130.0)
                    } else {
                        tall * dice.from(0.12, 0.26)
                    };
                    self.rocks.push(Rock { form, x, z: self.deep * dice.from(0.3, 0.8), tall, wide });
                }
            }
            1 => {
                self.heap_up(c, dice, (8.0, 26.0), (420.0, 800.0), (0.5, 0.8));
                for (k, x) in round(dice, (250.0, 540.0)).into_iter().enumerate() {
                    let form = if dice.roll() < 0.36 { Form::Arch } else { Form::Tower };
                    let tall = if k == 0 { dice.from(92.0, 132.0) } else { dice.from(36.0, 82.0) };
                    let wide = if matches!(form, Form::Arch) {
                        tall * dice.from(0.62, 0.95)
                    } else {
                        tall * dice.from(0.12, 0.34)
                    };
                    self.rocks.push(Rock { form, x, z: self.deep * dice.from(0.35, 0.75), tall, wide });
                }
            }
            2 => {
                self.heap_up(c, dice, (8.0, 24.0), (340.0, 700.0), (0.5, 0.8));
                self.boulders(dice, (260.0, 620.0), (12.0, 30.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (60.0, 190.0),
                        back: (90.0, 165.0),
                        lead: &[(Cactus, 7.0, 13.0), (Thorn, 5.0, 8.0)],
                        under: &[(Thorn, 3.0, 6.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            3 => {
                for x in round(dice, (640.0, 1300.0)) {
                    let tall = dice.from(38.0, 74.0);
                    self.rocks.push(Rock {
                        form: if dice.roll() < 0.3 { Form::Arch } else { Form::Tower },
                        x,
                        z: dice.from(130.0, 180.0),
                        tall,
                        wide: tall * dice.from(0.3, 0.7),
                    });
                }
                self.grow(
                    dice,
                    &Groves {
                        step: (150.0, 380.0),
                        back: (140.0, 192.0),
                        lead: &[(Cactus, 22.0, 44.0), (Cactus, 18.0, 36.0), (Thorn, 9.0, 18.0)],
                        under: &[(Thorn, 6.0, 12.0), (Straw, 5.0, 9.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            _ => {
                self.boulders(dice, (330.0, 760.0), (30.0, 74.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (190.0, 430.0),
                        back: (226.0, 268.0),
                        lead: &[(Cactus, 54.0, 92.0), (Thorn, 24.0, 42.0), (Bleached, 60.0, 84.0)],
                        under: &[(Straw, 8.0, 16.0), (Thorn, 10.0, 22.0)],
                        empty: 0.42,
                        many: 3,
                    },
                );
            }
        }
    }
    fn pan(&mut self, c: &Common, dice: &mut Dice) {
        self.floor = Floor::Salt;
        // At the shore of the salt lies sand, old lava, or a wood that died when the water went.
        let shore = c.dice(79).from(0.0, 3.0) as i32;
        match self.layer {
            0 => {
                for (k, x) in round(dice, (330.0, 700.0)).into_iter().enumerate() {
                    let tall = if k == 0 { dice.from(64.0, 92.0) } else { dice.from(26.0, 66.0) };
                    self.rocks.push(Rock {
                        form: Form::Mesa,
                        x,
                        z: self.deep * dice.from(0.4, 0.9),
                        tall,
                        wide: dice.from(120.0, 330.0),
                    });
                }
            }
            1 => {
                for x in round(dice, (760.0, 1500.0)) {
                    let tall = dice.from(16.0, 46.0);
                    self.rocks.push(Rock {
                        form: Form::Crag,
                        x,
                        z: self.deep * dice.from(0.4, 0.7),
                        tall,
                        wide: tall * dice.from(1.0, 2.2),
                    });
                }
            }
            2 => self.grow(
                dice,
                &Groves {
                    step: (240.0, 700.0),
                    back: (20.0, 70.0),
                    lead: &[(Saltbush, 4.0, 7.0)],
                    under: &[(Saltbush, 3.0, 5.0)],
                    empty: 0.4,
                    many: 3,
                },
            ),
            3 => {
                match shore {
                    0 => self.heap_up(c, dice, (12.0, 46.0), (420.0, 860.0), (0.5, 0.8)),
                    1 => self.crags(dice, Form::Crag, (460.0, 1000.0), (20.0, 58.0), (0.7, 1.6)),
                    _ => self.grow(
                        dice,
                        &Groves {
                            step: (120.0, 300.0),
                            back: (110.0, 190.0),
                            lead: &[(Bleached, 26.0, 46.0)],
                            under: &[(Saltbush, 6.0, 11.0)],
                            empty: 0.35,
                            many: 6,
                        },
                    ),
                }
                self.grow(
                    dice,
                    &Groves {
                        step: (160.0, 420.0),
                        back: (60.0, 180.0),
                        lead: &[(Saltbush, 9.0, 17.0), (Bleached, 22.0, 36.0)],
                        under: &[(Saltbush, 6.0, 11.0), (Straw, 5.0, 9.0)],
                        empty: 0.4,
                        many: 3,
                    },
                );
            }
            _ => {
                match shore {
                    0 => self.heap_up(c, dice, (18.0, 62.0), (520.0, 900.0), (0.78, 0.93)),
                    1 => self.crags(dice, Form::Crag, (560.0, 1150.0), (34.0, 88.0), (0.7, 1.5)),
                    _ => self.grow(
                        dice,
                        &Groves {
                            step: (190.0, 440.0),
                            back: (222.0, 268.0),
                            lead: &[(Bleached, 64.0, 108.0)],
                            under: &[(Saltbush, 9.0, 18.0)],
                            empty: 0.3,
                            many: 5,
                        },
                    ),
                }
                self.boulders(dice, (560.0, 1100.0), (24.0, 48.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (210.0, 470.0),
                        back: (220.0, 268.0),
                        lead: &[(Saltbush, 20.0, 38.0), (Bleached, 60.0, 88.0), (Straw, 14.0, 22.0)],
                        under: &[(Straw, 8.0, 16.0), (Saltbush, 9.0, 18.0)],
                        empty: 0.35,
                        many: 3,
                    },
                );
            }
        }
    }
    fn wadi(&mut self, c: &Common, dice: &mut Dice) {
        self.floor = if self.layer < 2 { Floor::Rock } else { Floor::Gravel };
        let water = Wear { bite: 0.11, spring: 8.0, steep: 1.0 };
        let seed = c.salt.wrapping_add(self.layer as u32 * 20 + 5);
        let range = |masses: Vec<Mass>, high: f32, deep: f32| Range {
            masses,
            deep: deep as usize,
            ages: 55,
            water,
            high,
            round: 0.1,
            seed,
        };
        match self.layer {
            0 | 1 => {
                let (wide, rest, high) = [
                    ((90.0, 230.0), (0.24, 0.86), (74.0, 118.0)),
                    ((90.0, 200.0), (0.20, 0.70), (38.0, 66.0)),
                ][self.layer];
                self.range = Some(range(peaks(dice, wide, rest), dice.from(high.0, high.1), self.deep));
            }
            2 => {
                self.swell = 9.0;
                self.bed = Some(Bed { z: 118.0, wide: dice.from(15.0, 24.0), turn: dice.from(0.0, TAU) });
                self.boulders(dice, (260.0, 560.0), (8.0, 20.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (34.0, 120.0),
                        back: (140.0, 166.0),
                        lead: &[(Acacia, 10.0, 19.0), (Camelthorn, 10.0, 18.0)],
                        under: &[(Thorn, 3.0, 6.0)],
                        empty: 0.24,
                        many: 3,
                    },
                );
                self.grow(
                    dice,
                    &Groves {
                        step: (90.0, 260.0),
                        back: (60.0, 88.0),
                        lead: &[(Acacia, 13.0, 22.0)],
                        under: &[(Thorn, 4.0, 7.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            3 => {
                self.boulders(dice, (260.0, 640.0), (16.0, 44.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (150.0, 390.0),
                        back: (130.0, 192.0),
                        lead: &[(Acacia, 30.0, 54.0), (Acacia, 30.0, 54.0), (Camelthorn, 28.0, 46.0)],
                        under: &[(Thorn, 6.0, 13.0), (Straw, 5.0, 10.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            _ => {
                self.boulders(dice, (260.0, 600.0), (24.0, 62.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (250.0, 520.0),
                        back: (222.0, 268.0),
                        lead: &[(Acacia, 88.0, 124.0), (Acacia, 80.0, 116.0), (Camelthorn, 76.0, 104.0)],
                        under: &[(Straw, 9.0, 18.0), (Thorn, 11.0, 26.0), (Straw, 8.0, 14.0)],
                        empty: 0.32,
                        many: 3,
                    },
                );
            }
        }
    }
    fn oasis(&mut self, c: &Common, dice: &mut Dice) {
        self.floor = Floor::Sand;
        match self.layer {
            0 => self.heap_up(c, dice, (30.0, 118.0), (300.0, 560.0), (0.45, 0.66)),
            1 => {
                self.heap_up(c, dice, (16.0, 46.0), (320.0, 640.0), (0.45, 0.7));
                self.grow(
                    dice,
                    &Groves {
                        step: (300.0, 800.0),
                        back: (20.0, 60.0),
                        lead: &[(Palm, 7.0, 11.0)],
                        under: &[(Palm, 6.0, 9.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            2 => {
                let pools = round(dice, (760.0, 1200.0));
                let (x, wide) = (pools[0], dice.from(210.0, 330.0));
                self.pool = Some(Pool { x, z: 108.0, wide, deep: 42.0 });
                self.swell = 6.0;
                for side in [-1.0, 1.0] {
                    for k in 0..dice.from(5.0, 11.0) as i32 {
                        let at = x + side * wide * dice.from(0.55, 1.25);
                        self.plants.push(Growth(Palm, at, dice.from(96.0, 164.0), dice.from(13.0, 30.0)));
                        self.plants.push(Growth(
                            if k % 3 == 0 { Thorn } else { Reed },
                            at + dice.swing() * 24.0,
                            dice.from(84.0, 150.0),
                            dice.from(4.0, 8.0),
                        ));
                    }
                }
                for _ in 0..dice.from(3.0, 8.0) as i32 {
                    self.plants.push(Growth(
                        Palm,
                        x + dice.swing() * wide,
                        dice.from(150.0, 166.0),
                        dice.from(14.0, 28.0),
                    ));
                }
                for _ in 0..44 {
                    let a = dice.from(0.0, TAU);
                    self.plants.push(Growth(
                        Reed,
                        x + a.cos() * wide * dice.from(0.94, 1.12),
                        108.0 + a.sin() * 42.0 * dice.from(0.98, 1.15),
                        dice.from(3.0, 7.0),
                    ));
                }
            }
            3 => {
                self.heap_up(c, dice, (10.0, 30.0), (460.0, 900.0), (0.5, 0.8));
                self.grow(
                    dice,
                    &Groves {
                        step: (170.0, 420.0),
                        back: (130.0, 192.0),
                        lead: &[(Palm, 38.0, 70.0), (Palm, 34.0, 64.0), (Camelthorn, 26.0, 40.0)],
                        under: &[(Straw, 6.0, 11.0), (Thorn, 6.0, 12.0), (Palm, 14.0, 24.0)],
                        empty: 0.25,
                        many: 6,
                    },
                );
            }
            _ => {
                self.lift = 28.0;
                self.heap_up(c, dice, (10.0, 34.0), (560.0, 900.0), (0.75, 0.9));
                self.grow(
                    dice,
                    &Groves {
                        step: (290.0, 560.0),
                        back: (222.0, 268.0),
                        lead: &[(Palm, 92.0, 134.0)],
                        under: &[
                            (Straw, 9.0, 18.0),
                            (Palm, 20.0, 34.0),
                            (Straw, 8.0, 14.0),
                            (Thorn, 10.0, 20.0),
                        ],
                        empty: 0.25,
                        many: 5,
                    },
                );
            }
        }
    }
    fn painted(&mut self, c: &Common, dice: &mut Dice) {
        self.floor = Floor::Layers;
        // Some of these hills are soft and round, some torn by every rain.
        let soft = if self.layer < 2 { c.dice(78).roll() } else { 0.9 };
        let water = Wear { bite: lerp(0.15, 0.05, soft), spring: lerp(2.0, 6.0, soft), steep: 0.9 };
        let seed = c.salt.wrapping_add(self.layer as u32 * 20 + 6);
        let high =
            [dice.from(44.0, 98.0), dice.from(34.0, 62.0), dice.from(20.0, 40.0), dice.from(18.0, 70.0), 0.0]
                [self.layer];
        if self.layer < 4 {
            let wide = [(80.0, 210.0), (70.0, 190.0), (60.0, 150.0), (70.0, 170.0)][self.layer];
            let masses = peaks(dice, wide, if self.layer < 2 { (0.30, 0.88) } else { (0.10, 0.70) });
            self.range = Some(Range {
                masses,
                deep: self.deep as usize,
                ages: 34,
                water,
                high,
                round: lerp(0.4, 0.95, soft),
                seed,
            });
        }
        // Near us lie trunks of stone, stand pillars that the rain spared, or trees that died not so long ago.
        let near = c.dice(79).from(0.0, 3.0) as i32;
        match self.layer {
            2 => {
                self.grow(
                    dice,
                    &Groves {
                        step: (90.0, 260.0),
                        back: (40.0, 160.0),
                        lead: &[(Log, 14.0, 26.0), (Stump, 5.0, 9.0)],
                        under: &[(Thorn, 3.0, 5.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            3 => {
                self.grow(
                    dice,
                    &Groves {
                        step: (190.0, 460.0),
                        back: (120.0, 190.0),
                        lead: &[(Log, 34.0, 62.0), (Stump, 13.0, 26.0), (Stump, 11.0, 22.0)],
                        under: &[(Straw, 5.0, 9.0), (Thorn, 6.0, 11.0), (Stump, 6.0, 12.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            4 => {
                self.floor = Floor::Clay;
                match near {
                    0 => self.boulders(dice, (520.0, 1000.0), (18.0, 36.0)),
                    1 => self.crags(dice, Form::Tower, (420.0, 980.0), (44.0, 112.0), (0.14, 0.42)),
                    _ => self.grow(
                        dice,
                        &Groves {
                            step: (220.0, 520.0),
                            back: (222.0, 266.0),
                            lead: &[(Bleached, 72.0, 110.0), (Camelthorn, 66.0, 96.0)],
                            under: &[(Straw, 8.0, 16.0)],
                            empty: 0.3,
                            many: 4,
                        },
                    ),
                }
                self.grow(
                    dice,
                    &Groves {
                        step: (240.0, 480.0),
                        back: (222.0, 266.0),
                        lead: &[
                            (Log, 84.0, 136.0),
                            (Stump, 34.0, 62.0),
                            (Log, 74.0, 124.0),
                            (Bleached, 66.0, 92.0),
                        ],
                        under: &[(Straw, 8.0, 16.0), (Stump, 9.0, 20.0), (Thorn, 9.0, 18.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            _ => {}
        }
    }
}
/// The height of the farthest crests hangs on the place, not on the order of the dice.
fn dice_high(c: &Common, low: f32, high: f32) -> f32 {
    c.dice(77).from(low, high)
}

// ---------------- How it is painted ----------------

pub fn stand(place: Place, layer: usize) -> Stand {
    let far = if matches!(Horizon::of(place), Pan | Towers | Wadi) { 0.42 } else { 0.34 };
    Stand {
        pace: [0.02, 0.045, 0.10, 0.24, 0.48][layer],
        foot: [6.0, 26.0, 60.0, 112.0, 205.0][layer],
        haze: [far, 0.26, 0.18, 0.12, 0.07][layer],
    }
}

/// The colours of a strip.
struct Skin<'a> {
    c: &'a Common,
    l: &'a Lay,
    look: Look,
    patch: Noise,
    fine: Noise,
    bend: Noise,
}
impl<'a> Skin<'a> {
    fn new(c: &'a Common, l: &'a Lay) -> Self {
        let k = l.layer;
        let seed = c.salt.wrapping_add(k as u32 * 40);
        let look = Look {
            hue: c.hue(k),
            wind: c.wind,
            ripple: [0.08, 0.08, 0.09, 0.11, 0.12][k],
            step: [9.0, 9.0, 9.0, 11.0, 13.0][k],
            shade: 0.03,
            seed,
        };
        let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, seed.wrapping_add(k));
        Self { c, l, look, patch: n(34, 26.0, 61), fine: n(300, 7.0, 62), bend: n(9, 90.0, 63) }
    }
    /// What lies at a place, given how the sand came down there and how thick it lies.
    fn dab(&self, s: &Spot, along: f32, thick: f32) -> Dab {
        let sand = self.look.touch(s, along);
        let (patch, fine) = (self.patch.rough(s.x, s.z, 2), self.fine.rough(s.x, s.z + s.high, 2));
        if let Some(bed) = &self.l.bed {
            let bank = bed.bank(s.x, s.z);
            if bank < 1.0 {
                // The bed is pale and dry, darker where the last water stood.
                let own = mix(
                    mix(self.look.hue.pale, rgb(226, 208, 176), 0.45),
                    self.look.hue.deep,
                    smooth(0.0, 0.5, patch),
                );
                return Dab { own, ..sand };
            }
        }
        let bare = match self.l.floor {
            Floor::Sand => sand,
            Floor::Gravel => {
                let own = mix(
                    dim(self.look.hue.deep, 0.80),
                    self.c.rock[0],
                    [0.3, 0.3, 0.26, 0.18, 0.10][self.l.layer],
                );
                Dab {
                    own: mix(own, dim(self.look.hue.pale, 0.86), smooth(-0.1, 0.5, patch + 0.5 * fine)),
                    west: s.west + 0.14 * fine,
                    east: s.east + 0.14 * fine,
                    ..sand
                }
            }
            Floor::Clay => {
                let own = mix(
                    mix(self.look.hue.pale, rgb(222, 206, 180), 0.55),
                    self.look.hue.deep,
                    smooth(0.0, 0.7, patch) * 0.7,
                );
                Dab { own, west: s.west + 0.03 * fine, east: s.east + 0.03 * fine, ..sand }
            }
            Floor::Salt => {
                let own = mix(rgb(222, 220, 214), rgb(184, 188, 192), smooth(0.0, 0.5, patch));
                Dab { own, west: s.west + 0.05 * fine, east: s.east + 0.05 * fine, ..sand }
            }
            Floor::Rock => self.rock(s, fine),
            Floor::Layers => self.layers(s, fine),
        };
        // The edge of the sand is torn.
        let t = smooth(0.4, 2.6, thick + 2.2 * patch + 1.2 * fine);
        Dab {
            own: mix(bare.own, sand.own, t),
            west: lerp(bare.west, sand.west, t),
            east: lerp(bare.east, sand.east, t),
            ..sand
        }
    }
    /// The bare rock of a mountain: its layers dip, frost broke it into ribs.
    fn rock(&self, s: &Spot, fine: f32) -> Dab {
        let band = self.bend.rough(s.x, (s.high + 7.0 * self.patch.at(s.x, 9.0)) * 5.0, 3);
        let own = mix(self.c.rock[0], self.c.rock[1], (0.5 + 0.8 * band + 0.3 * fine).clamp(0.0, 1.0));
        let on = |v: f32| (v * 1.08 - 0.04 + 0.22 * fine).clamp(0.0, 1.0);
        Dab { own, west: on(s.west), east: on(s.east), snow: 0.0, leaf: 0.0 }
    }
    /// Soft hills in coloured layers. Each layer runs level through all of them.
    fn layers(&self, s: &Spot, fine: f32) -> Dab {
        let thick = [7.0, 6.5, 7.0, 9.0, 6.0][self.l.layer];
        let t = (s.high + 3.0 * self.bend.rough(s.x, s.z, 2) + 0.8 * fine) / thick + 60.0;
        let hues = self.c.clays();
        let hue = |k: f32| hues[(super::base::hash(k as i32, 9, self.c.salt) * 5.0) as usize % 5];
        let own = mix(hue(t.floor()), hue(t.floor() + 1.0), smooth(0.72, 1.0, t.fract()));
        // Low down everything is covered with what the rain washed from above.
        let own = mix(own, rgb(190, 160, 134), 0.55 * smooth(9.0, 1.0, s.high));
        let on = |v: f32| (v * 1.05 + 0.06 * fine).clamp(0.0, 1.0);
        Dab { own, west: on(s.west), east: on(s.east), snow: 0.0, leaf: 0.0 }
    }
}

/// How the strip lies: sand on uneven ground, a river bed or a pool cut into it, a mound at the foot of each rock.
fn lie(c: &Common, l: &Lay) -> Heap {
    let seed = c.salt.wrapping_add(l.layer as u32 * 9);
    if let Some(r) = &l.range {
        let high = range(r);
        let drift = Noise::new(30, 60.0, seed);
        let mut thick = high.clone();
        thick.shape(|x, z, v| {
            if l.floor == Floor::Rock { 0.30 * (9.0 - v) + 5.0 * drift.rough(x, z, 2) } else { -9.0 }
        });
        let along = Field { v: (0..high.v.len()).map(|i| (i % high.w) as f32 * high.cell).collect(), ..high };
        let edge = high.map(|_| sand::FAR);
        return Heap { high, along, thick, edge };
    }
    let (roll, small, brim) = (
        Noise::new([7, 9, 11, 13, 13][l.layer], 110.0, seed),
        Noise::new(40, 34.0, seed.wrapping_add(1)),
        Noise::new(if l.layer < 3 { 15 } else { l.brim.0 }, 400.0, seed.wrapping_add(2)),
    );
    sand::heap(&l.crests, l.deep as usize, SQUEEZE[l.layer], [8.0, 7.0, 6.0, 8.0, 9.0][l.layer], |x, z| {
        let back = smooth(0.55, 1.0, z / l.deep);
        let lift = match l.layer {
            4 => l.lift * back + 14.0 * l.brim.1 * back * brim.rough(x, 0.0, 2),
            3 => back * l.lift * (0.4 + 1.6 * l.brim.1 * brim.rough(x, 0.0, 3)),
            _ => back * l.lift * (0.4 + 1.6 * brim.rough(x, 0.0, 3)),
        };
        let mut high = lift + l.swell * roll.rough(x, z, 2) + 0.18 * l.swell * small.at(x, z);
        if let Some(bed) = &l.bed {
            let bank = bed.bank(x, z);
            high = lerp(high - 7.0, high + 2.0 * smooth(16.0, 2.0, bank), smooth(-1.5, 2.5, bank));
        }
        if let Some(pool) = &l.pool {
            high = lerp(high, -2.0, smooth(-0.45, 0.02, pool.over(x, z)));
        }
        for r in l.rocks.iter().filter(|r| !matches!(r.form, Form::Mesa)) {
            let (dx, dz) = (apart(r.x, x) / (r.wide * 1.2 + 6.0), (z - r.z) / (8.0 + r.wide * 0.3));
            high += r.tall.min(40.0) * 0.12 * (-dx * dx - dz * dz).exp();
        }
        high
    })
}

pub fn paint(place: Place, layer: usize) -> Strip {
    let c = Common::new(place);
    let l = Lay::new(&c, layer);
    let skin = Skin::new(&c, &l);
    let view = View { foot: super::FOOT, rise: l.rise };
    let brush =
        Brush { step: 2.6, long: [3.2, 3.6, 4.2, 5.0, 5.0][layer], wide: 1.2, tones: 9.0, seed: c.salt };
    let mut stage = Stage::new(
        lie(&c, &l),
        view,
        if l.range.is_some() { 1.6 } else { [2.6, 2.4, 2.1, 1.9, 1.9][layer] },
        brush,
        |s, along, thick| skin.dab(s, along, thick),
    );
    stage.hone(&skin.look);
    crack(&c, &l, &mut stage);
    if let Some(pool) = &l.pool {
        stage.flood([rgb(116, 150, 170), rgb(150, 172, 180)], |x, z| pool.over(x, z));
    }
    stage.set(things(&c, &l));
    let tops: Vec<f32> = l.blown.iter().map(|(x, z, _)| stage.g.row(*x, *z)).collect();
    let mut strip = stage.c.strip();
    for ((x, _, tall), row) in l.blown.iter().zip(tops) {
        let reach = (tall * 1.15).clamp(30.0, 130.0);
        Breath {
            x: *x,
            row: row + 2.0,
            high: 5.0 + 0.06 * reach,
            drift: c.wind.0 * reach,
            wide: (0.0, 0.0),
            thick: 0.76,
            own: mix(skin.look.hue.pale, rgb(246, 226, 196), 0.4),
            seed: c.salt,
        }
        .veil(&mut strip);
    }
    strip
}

/// Cracks in clay, and the raised rims of plates of salt.
fn crack(c: &Common, l: &Lay, stage: &mut Stage) {
    if l.layer < 2 || !matches!(l.floor, Floor::Salt | Floor::Clay) {
        return;
    }
    let size = [0.0, 0.0, 13.0, 15.0, 17.0][l.layer];
    let salt = l.floor == Floor::Salt;
    let (torn, seed) = (Noise::new(80, 22.0, c.salt), c.salt.wrapping_add(300));
    // How much of a cell one row of the picture covers.
    let row = 0.5 / (l.rise * size);
    let patch = Noise::new(32, 36.0, c.salt.wrapping_add(301));
    stage.etch(|s, thick, d| {
        let few = if salt { -0.30 } else { 0.0 };
        let open = smooth(1.6, 0.2, thick) * smooth(few, few + 0.35, patch.rough(s.x, s.z, 2));
        if open < 0.05 {
            return;
        }
        let (edge, id) = cell(s.x + 3.0 * torn.at(s.x, s.z), s.z, size, seed);
        let on = open * smooth(row + if salt { 0.07 } else { 0.03 }, row * 0.5, edge);
        let lee = open * smooth(row * 2.6 + 0.10, row * 1.2, edge) * (1.0 - on);
        if salt {
            d.own = mix(d.own, rgb(240, 238, 232), on);
            (d.west, d.east) = (d.west + 0.14 * on - 0.10 * lee, d.east + 0.14 * on - 0.10 * lee);
        } else {
            d.own = mix(dim(d.own, 1.0 + 0.05 * (id - 0.5)), dim(d.own, 0.62), on * 0.8);
            (d.west, d.east) = (d.west - 0.10 * on + 0.06 * lee, d.east - 0.10 * on + 0.06 * lee);
        }
    });
}

/// Every rock and every plant of a strip.
fn things(c: &Common, l: &Lay) -> Vec<Thing> {
    let mut dice = c.dice(l.layer as u32 + 40);
    let mut all = Vec::new();
    for (k, r) in l.rocks.iter().enumerate() {
        let stone = match r.form {
            // The islands in the salt are old lava.
            Form::Crag => [rgb(84, 74, 70), rgb(128, 114, 104)],
            // What the rain spared is of the same layers as the hills round it.
            _ if c.horizon == Painted => [dim(c.clays()[2], 0.86), c.clays()[1]],
            _ => c.rock,
        };
        all.push(r.carve(stone, None, c.salt.wrapping_add((l.layer * 100 + k) as u32 * 7), &mut dice));
    }
    for (k, Growth(kind, x, z, tall)) in l.plants.iter().enumerate() {
        let (x, z) = (x.rem_euclid(W as f32), z.clamp(2.0, l.deep - 6.0));
        let wet = l.pool.as_ref().is_some_and(|p| p.over(x, z) > if *kind == Reed { 0.12 } else { -0.10 });
        if wet || l.bed.as_ref().is_some_and(|b| b.bank(x, z) < 3.0) {
            continue;
        }
        let s = kind.grow(*tall, c.wind.0, c.salt.wrapping_add((l.layer * 1000 + k) as u32));
        all.push(Thing { s, x, z, sunk: if *kind == Log { tall * 0.03 } else { 1.0 }, air: 0.0 });
    }
    all
}
