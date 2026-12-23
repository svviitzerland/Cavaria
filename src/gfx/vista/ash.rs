//! The ash fields: land after fire. Mountains that threw out ash, cooled lava, basalt, burnt woods, and the first green.
//! Dark ground under a pale sky: it lives from the light on its edges.

use super::base::{Field, Noise, Rgb, hash, lerp, mix, rgb, smooth};
use super::brush::{Brush, Dab};
use super::relief::{Range, Spot, View, Wear, apart, plant, range, wear};
use super::sand::{self, Crest, Heap, Hue, Look, SQUEEZE, Wind};
use super::stone::{self, Grain};
use super::thorn::Plant;
use super::tree::{Dice, Sprite};
use super::waste::{Breath, Form, Groves, Growth, Pool, Rock, Stage, Thing, cell, dim, peaks, round};
use super::{H, Place, Stand, Strip, W};
use Plant::{Burnt, Charred, Pole, Shoots, Willowherb};
use std::f32::consts::TAU;

/// What stands at the end of the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizon {
    /// One great mountain of ash with a slow plume.
    Cone,
    /// A burnt wood on soft hills, and the first green between the trunks.
    Burnt,
    /// The broken rim of a huge crater.
    Rim,
    /// A plain of ash with single crags.
    Plain,
    /// Walls and steps of basalt columns.
    Columns,
    /// Cooled lava, plate beside plate, a few cracks still hot.
    Lava,
    /// Stained ground that breathes steam.
    Vents,
    /// Ridges of black glass.
    Glass,
}

impl Horizon {
    const ALL: [Self; 8] = [
        Self::Cone,
        Self::Burnt,
        Self::Rim,
        Self::Plain,
        Self::Columns,
        Self::Lava,
        Self::Vents,
        Self::Glass,
    ];
    /// No two stretches of a world side by side have the same one, and over eight stretches each comes up once.
    pub fn of(place: Place) -> Self {
        let mut dice = Dice::new(Place { stretch: 0, ..place }.salt() ^ 0x0A5C_1DE5);
        let (first, step) = ((dice.roll() * 8.0) as i64, 1 + 2 * (dice.roll() * 4.0) as i64);
        Self::ALL[(first + i64::from(place.stretch) * step).rem_euclid(8) as usize]
    }
    /// Lands that run out level to the sky.
    fn flat(self) -> bool {
        matches!(self, Self::Rim | Self::Plain | Self::Columns | Self::Lava | Self::Glass)
    }
}

/// The ash of the play field, and the ashes of the far land: cool, warm, violet, brown.
const HERE: Hue = Hue { deep: rgb(56, 51, 57), pale: rgb(102, 94, 94) };
const HUES: [Hue; 4] = [
    Hue { deep: rgb(62, 62, 75), pale: rgb(142, 142, 153) },
    Hue { deep: rgb(80, 64, 50), pale: rgb(166, 141, 110) },
    Hue { deep: rgb(74, 56, 70), pale: rgb(152, 124, 134) },
    Hue { deep: rgb(68, 52, 42), pale: rgb(142, 113, 88) },
];
/// Lava from its darkest to its palest: blue black, brown black, grey.
const LAVAS: [[Rgb; 2]; 3] = [
    [rgb(34, 33, 39), rgb(98, 93, 99)],
    [rgb(42, 35, 33), rgb(116, 97, 84)],
    [rgb(50, 37, 34), rgb(126, 91, 76)],
];
/// Cinders that rusted in the heat, sulphur, and the first green.
const RUST: Rgb = rgb(134, 76, 56);
const SULPHUR: Rgb = rgb(190, 172, 88);
const GREEN: Rgb = rgb(98, 118, 56);
const MOSS: Rgb = rgb(116, 124, 62);
/// Rock that still glows. The last step of `paint` marks it.
const HOT: Rgb = rgb(226, 98, 38);
const EMBER: Rgb = rgb(172, 62, 32);

/// What all strips of a stretch have in common.
struct Common {
    horizon: Horizon,
    wind: Wind,
    hue: Hue,
    lava: [Rgb; 2],
    /// How much of the cinder is rusty, from 0 to 1, and how far the first green has come.
    rust: f32,
    green: f32,
    /// How much of the ash still lies: less than 0 and the wind has bared most of the black rock.
    cover: f32,
    salt: u32,
}
impl Common {
    fn new(place: Place) -> Self {
        let (salt, horizon) = (place.salt(), Horizon::of(place));
        let mut dice = Dice::new(salt);
        let mut one = |n: usize| (dice.roll() * n as f32) as usize % n;
        let (hue, lava, wind) = (HUES[one(HUES.len())], LAVAS[one(LAVAS.len())], one(2));
        let green = if horizon == Horizon::Burnt { dice.from(0.45, 1.0) } else { dice.from(0.0, 0.8) };
        Self {
            horizon,
            wind: Wind(if wind == 0 { 1.0 } else { -1.0 }),
            hue,
            lava,
            rust: dice.roll(),
            green,
            cover: dice.from(-1.5, 0.5),
            salt,
        }
    }
    fn dice(&self, part: u32) -> Dice {
        Dice::new(self.salt ^ part.wrapping_mul(0x9E37_79B9))
    }
    fn hue(&self, layer: usize) -> Hue {
        HERE.towards(self.hue, [1.0, 0.9, 0.78, 0.6, 0.4][layer])
    }
}

// ---------------- The plan of a strip ----------------

/// A mountain that ash and lava heaped up: where, how far back, how wide at its foot, how high, how wide its mouth is, and
/// on which side its rim is broken down.
struct Cone {
    x: f32,
    z: f32,
    wide: f32,
    high: f32,
    mouth: f32,
    gap: f32,
    /// The colour of its cinders, when it is a small one.
    tone: Option<Rgb>,
    /// Fire still stands in its mouth.
    hot: bool,
}
impl Cone {
    fn at(&self, x: f32, z: f32, gully: &Noise) -> f32 {
        let (dx, dz) = (apart(self.x, x), z - self.z);
        let (d, turn) = ((dx * dx + 1.3 * dz * dz).sqrt(), dz.atan2(dx));
        let r = d / self.wide;
        if r >= 1.0 {
            return 0.0;
        }
        // Steep under the mouth, long and gentle at the foot. Gullies run straight down.
        let mouth = self.mouth / self.wide;
        let rill = gully.rough((turn / TAU).rem_euclid(1.0) * W as f32, r * 60.0, 3);
        // The rim is low where the last fire broke through, so that one sees from afar that the mountain is open.
        let brim = 1.0
            - (0.13 + 0.20 * smooth(-0.5, 1.0, (turn - self.gap).cos()))
                * smooth(0.25, 0.95, (turn - 0.4 * self.gap).sin().abs())
                * smooth(mouth * 2.4, mouth * 0.9, r);
        let out = ((1.0 - r) / (1.0 - mouth)).min(1.0).powf(1.95) * brim;
        let out = out
            + 0.17
                * rill
                * smooth(mouth * 0.8, mouth * 2.5 + 0.1, r)
                * smooth(1.0, 0.55, r)
                * out.max(0.15).sqrt();
        let bowl = 0.20 * (1.0 - (r / mouth).powi(2)).max(0.0);
        self.high * (out + 0.03 * rill - bowl)
    }
}
/// A wall of rock, with or without columns: where, half its width, its height, and how high it stands from its west end to
/// its east end.
struct Wall {
    x: f32,
    z: f32,
    half: f32,
    tall: f32,
    line: [f32; 7],
    columns: f32,
    ledges: [f32; 2],
}
impl Wall {
    fn new(x: f32, z: f32, size: (f32, f32), low: f32, columns: f32, dice: &mut Dice) -> Self {
        let (mut line, mut high) = ([0.0; 7], dice.from(low, 1.0));
        let most = (dice.roll() * 7.0) as usize % 7;
        for (k, l) in line.iter_mut().enumerate() {
            // Often it goes on as high as before, then it falls or climbs by a step.
            high = if dice.roll() < 0.4 { high } else { dice.from(low, 0.92) };
            *l = if k == most { 1.0 } else { high };
        }
        // A high wall of basalt is more than one flow.
        let first = if columns > 0.0 && size.1 > 44.0 { dice.from(0.32, 0.58) * size.1 } else { 0.0 };
        let second =
            if first > 0.0 && dice.roll() < 0.4 { first + dice.from(0.20, 0.30) * size.1 } else { 0.0 };
        Self { x, z, half: size.0, tall: size.1, line, columns, ledges: [first, second] }
    }
    /// `vein` is the colour of single layers in it: all walls of a stretch have the same layers, or none.
    fn thing(&self, lava: [Rgb; 2], ash: Rgb, vein: Option<Rgb>, seed: u32) -> Thing {
        let size = smooth(30.0, 110.0, self.tall);
        let grain = Grain {
            dip: 0.02,
            round: lerp(5.0, 12.0, size),
            dust: Some(dim(ash, 1.08)),
            ..Grain::new(lava[0], lava[1], seed)
        };
        let g = if self.columns > 0.0 {
            Grain {
                pale: mix(lava[1], ash, 0.12),
                bed: 0.6,
                crack: lerp(1.6, 4.6, size),
                bay: (self.tall * 0.12, self.tall * 0.9),
                bands: 0.5,
                columns: self.columns,
                ledges: self.ledges,
                ..grain
            }
        } else {
            Grain {
                pale: mix(lava[1], ash, 0.25),
                bed: lerp(1.4, 3.0, size),
                thick: lerp(4.0, 10.0, size),
                crack: 2.4,
                apart: lerp(8.0, 22.0, size),
                bay: (self.tall * 0.17, self.tall * 0.62),
                bands: if vein.is_some() { 1.5 } else { 0.7 },
                vein,
                ..grain
            }
        };
        let line = |u: f32| {
            let v = ((u + 1.0) * 3.0).clamp(0.0, 5.999);
            let k = v as usize;
            // Basalt breaks off in steps, the rim of a crater climbs and falls.
            let step = if self.columns > 0.0 { smooth(0.40, 0.60, v.fract()) } else { v.fract() };
            lerp(self.line[k], self.line[k + 1], step)
        };
        Thing {
            s: stone::cliff(self.half, self.tall, &g, line),
            x: self.x.rem_euclid(W as f32),
            z: self.z,
            sunk: 4.0,
            air: 0.0,
        }
    }
}

/// What lies where the ash is thin.
#[derive(Clone, Copy, PartialEq)]
enum Floor {
    /// Cinders and gravel of lava.
    Cinder,
    /// Plates of cooled lava.
    Lava,
    /// Soft ground, stained by what comes out of it.
    Mud,
}
struct Lay {
    layer: usize,
    deep: f32,
    rise: f32,
    crests: Vec<Crest>,
    cones: Vec<Cone>,
    range: Option<Range>,
    swell: f32,
    lift: f32,
    /// How many shoulders the back of the two nearest strips has over its whole width, and how high they are.
    brim: (i32, f32),
    /// How much ash lies on the floor before any drift.
    cover: f32,
    floor: Floor,
    rocks: Vec<Rock>,
    walls: Vec<Wall>,
    /// Cracks that still glow: middle, how far back, half their length, how much they run away from us.
    hot: Vec<[f32; 4]>,
    plants: Vec<Growth>,
    /// A burnt wood: how tall its trunks are behind and in front, and how much of the land it leaves open.
    wood: Option<(f32, f32, f32)>,
    /// Where steam or thin smoke comes out: place, depth, how high it rises.
    vents: Vec<[f32; 3]>,
    pools: Vec<Pool>,
}

/// What grows low on burnt ground, and what stands on it near us.
const LOW: &[(Plant, f32, f32)] =
    &[(Shoots, 6.0, 13.0), (Shoots, 5.0, 10.0), (Willowherb, 12.0, 22.0), (Charred, 24.0, 52.0)];
const TRUNKS: &[(Plant, f32, f32)] = &[(Pole, 84.0, 128.0), (Burnt, 74.0, 112.0), (Pole, 60.0, 104.0)];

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
            cones: Vec::new(),
            range: None,
            swell: if flat { [1.5, 3.0, 5.0, 7.0, 9.0] } else { [5.0, 9.0, 12.0, 13.0, 9.0] }[layer],
            lift: if flat { [1.0, 2.0, 4.0, 8.0, 30.0] } else { [5.0, 9.0, 12.0, 14.0, 38.0] }[layer],
            brim: (own.from(5.0, 17.0) as i32, own.from(1.0, 3.6)),
            cover: 0.6,
            floor: Floor::Cinder,
            rocks: Vec::new(),
            walls: Vec::new(),
            hot: Vec::new(),
            plants: Vec::new(),
            wood: None,
            vents: Vec::new(),
            pools: Vec::new(),
        };
        match c.horizon {
            Horizon::Cone => l.cone(c, &mut dice),
            Horizon::Burnt => l.burnt(c, &mut dice),
            Horizon::Rim => l.rim(c, &mut dice),
            Horizon::Plain => l.plain(c, &mut dice),
            Horizon::Columns => l.columns(&mut dice),
            Horizon::Lava => l.lava(c, &mut dice),
            Horizon::Vents => l.breathing(c, &mut dice),
            Horizon::Glass => l.glassy(c, &mut dice),
        }
        l
    }
    /// Drifts of ash at uneven steps, some like dunes, most long and low.
    fn drifts(&mut self, c: &Common, dice: &mut Dice, high: (f32, f32), step: (f32, f32), back: (f32, f32)) {
        for (k, x) in round(dice, step).into_iter().enumerate() {
            let tall = if k == 0 { high.1 } else { dice.from(high.0, high.1 * 0.8) };
            let z = self.deep * dice.from(back.0, back.1);
            if dice.roll() < 0.5 {
                self.crests.extend(sand::star(
                    c.wind,
                    SQUEEZE[self.layer],
                    (x, z),
                    tall,
                    tall * dice.from(2.6, 4.0),
                    dice,
                ));
            } else {
                self.crests.extend(sand::wave(
                    c.wind,
                    SQUEEZE[self.layer],
                    (x, z),
                    tall * dice.from(9.0, 14.0),
                    tall,
                    self.deep * 0.10,
                    dice,
                ));
            }
        }
    }
    fn grow(&mut self, dice: &mut Dice, g: &Groves) {
        self.plants.extend(g.plant(dice));
    }
    /// Blocks of lava near a few places.
    fn boulders(&mut self, dice: &mut Dice, step: (f32, f32), wide: (f32, f32)) {
        for x in round(dice, step) {
            let (w, z) = (dice.from(wide.0, wide.1), self.deep - dice.from(14.0, 40.0));
            for (off, share) in [(0.0, 1.0), (0.66, 0.5), (-0.6, 0.36), (1.2, 0.24)] {
                if off == 0.0 || dice.roll() < 0.6 {
                    let (wide, tall) = (w * share, w * share * dice.from(0.45, 0.70));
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
    /// Ridges of black glass, a high one and what broke off it.
    fn glass(&mut self, dice: &mut Dice, step: (f32, f32), high: (f32, f32)) {
        for x in round(dice, step) {
            let (tall, z) = (dice.from(high.0, high.1), self.deep - dice.from(16.0, 44.0));
            let wide = tall * dice.from(0.7, 1.9);
            self.rocks.push(Rock { form: Form::Glass, x, z, tall, wide });
            for side in [-1.0, 1.0] {
                if dice.roll() < 0.7 {
                    let small = tall * dice.from(0.22, 0.55);
                    self.rocks.push(Rock {
                        form: Form::Glass,
                        x: x + side * wide * dice.from(0.9, 1.7),
                        z: z - dice.from(4.0, 20.0),
                        tall: small,
                        wide: small * dice.from(0.8, 2.0),
                    });
                }
            }
        }
    }
    /// Long ridges of it further off. The ash has buried them up to their edges.
    fn fins(&mut self, dice: &mut Dice, step: (f32, f32), high: (f32, f32)) {
        for x in round(dice, step) {
            let tall = dice.from(high.0, high.1);
            self.rocks.push(Rock {
                form: Form::Blades,
                x,
                z: self.deep * dice.from(0.50, 0.88),
                tall,
                wide: tall * dice.from(1.4, 3.6),
            });
        }
    }
    /// Thin smoke here and there: something is still burning under the ash.
    fn smoke(&mut self, dice: &mut Dice, step: (f32, f32), high: (f32, f32)) {
        for x in round(dice, step) {
            self.vents.push([x, self.deep * dice.from(0.72, 0.92), dice.from(high.0, high.1)]);
        }
    }
    /// The two nearest strips are much alike in most kinds: drifts, blocks of lava, a few black trunks, the first green.
    fn near(&mut self, c: &Common, dice: &mut Dice, trunks: f32) {
        let empty = 1.0 - trunks;
        if self.layer == 3 {
            self.drifts(c, dice, (10.0, 34.0), (380.0, 800.0), (0.50, 0.85));
            self.boulders(dice, (420.0, 900.0), (12.0, 34.0));
            self.glass(dice, (460.0, 1100.0), (15.0, 40.0));
            self.smoke(dice, (800.0, 1700.0), (60.0, 120.0));
            self.grow(
                dice,
                &Groves {
                    step: (170.0, 440.0),
                    back: (120.0, 192.0),
                    lead: &[(Pole, 28.0, 54.0), (Burnt, 26.0, 48.0)],
                    under: &[(Shoots, 4.0, 7.0), (Shoots, 4.0, 7.0), (Charred, 12.0, 26.0)],
                    empty,
                    many: 5,
                },
            );
        } else {
            self.drifts(c, dice, (12.0, 40.0), (520.0, 900.0), (0.78, 0.93));
            self.boulders(dice, (480.0, 1000.0), (22.0, 62.0));
            self.glass(dice, (560.0, 1200.0), (28.0, 72.0));
            self.grow(
                dice,
                &Groves {
                    step: (240.0, 500.0),
                    back: (222.0, 268.0),
                    lead: TRUNKS,
                    under: LOW,
                    empty,
                    many: 4,
                },
            );
        }
    }

    fn cone(&mut self, c: &Common, dice: &mut Dice) {
        match self.layer {
            0 => {
                // One leads. The others stand so far off that every view has one great mountain and no more.
                let from = dice.from(0.0, W as f32);
                for (k, share) in [1.0, dice.from(0.78, 0.96), dice.from(0.66, 0.90)].into_iter().enumerate()
                {
                    let (x, high) = (
                        from + (k as f32 + dice.from(-0.13, 0.13)) * W as f32 / 3.0,
                        dice.from(98.0, 128.0) * share,
                    );
                    let wide = high * dice.from(1.9, 2.8);
                    self.cones.push(Cone {
                        x,
                        z: dice.from(140.0, 160.0),
                        wide,
                        high,
                        mouth: high * dice.from(0.17, 0.34),
                        gap: dice.from(-1.2, 1.2),
                        tone: None,
                        hot: k == 0 || dice.roll() < 0.4,
                    });
                    // Younger, lower cones at its feet.
                    for _ in 0..dice.from(0.0, 3.0) as i32 {
                        let (off, w) = (
                            wide * dice.from(0.5, 1.1) * if dice.roll() < 0.5 { -1.0 } else { 1.0 },
                            dice.from(50.0, 120.0),
                        );
                        self.cones.push(Cone {
                            x: x + off,
                            z: dice.from(90.0, 150.0),
                            wide: w,
                            high: w * dice.from(0.26, 0.44),
                            mouth: w * 0.14,
                            gap: dice.from(-3.0, 0.0),
                            tone: Some(cinders(dice)),
                            hot: false,
                        });
                    }
                }
            }
            1 => self.drifts(c, dice, (14.0, 44.0), (300.0, 640.0), (0.45, 0.75)),
            2 => {
                self.cover = -0.4;
                self.drifts(c, dice, (8.0, 28.0), (300.0, 620.0), (0.45, 0.80));
                self.fins(dice, (560.0, 1200.0), (16.0, 36.0));
                self.wood = Some((8.0, 15.0, 0.22));
            }
            _ => self.near(c, dice, 0.62),
        }
    }
    fn burnt(&mut self, c: &Common, dice: &mut Dice) {
        self.cover = 2.2;
        let seed = c.salt.wrapping_add(self.layer as u32 * 20 + 5);
        let water = Wear { bite: 0.07, spring: 7.0, steep: 0.8 };
        match self.layer {
            0..3 => {
                let high = [dice.from(52.0, 88.0), dice.from(40.0, 66.0), dice.from(26.0, 46.0)][self.layer];
                let masses =
                    peaks(dice, [(170.0, 360.0), (150.0, 320.0), (150.0, 300.0)][self.layer], (0.35, 0.86));
                self.range =
                    Some(Range { masses, deep: self.deep as usize, ages: 36, water, high, round: 0.9, seed });
                self.wood = Some([(3.0, 4.6, -0.10), (4.4, 7.6, -0.06), (9.0, 19.0, 0.0)][self.layer]);
                if self.layer > 0 {
                    self.smoke(dice, (700.0, 1500.0), (50.0, 110.0));
                }
            }
            3 => {
                self.drifts(c, dice, (12.0, 40.0), (380.0, 760.0), (0.5, 0.85));
                self.wood = Some((26.0, 52.0, 0.05));
                self.grow(
                    dice,
                    &Groves {
                        step: (60.0, 170.0),
                        back: (60.0, 192.0),
                        lead: &[(Shoots, 6.0, 10.0), (Charred, 16.0, 34.0)],
                        under: &[(Shoots, 4.0, 8.0), (Willowherb, 6.0, 11.0)],
                        empty: 0.3,
                        many: 3,
                    },
                );
            }
            _ => {
                self.boulders(dice, (700.0, 1300.0), (20.0, 44.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (150.0, 330.0),
                        back: (216.0, 268.0),
                        lead: TRUNKS,
                        under: LOW,
                        empty: 0.16,
                        many: 6,
                    },
                );
                self.grow(
                    dice,
                    &Groves {
                        step: (50.0, 130.0),
                        back: (120.0, 266.0),
                        lead: &[(Shoots, 8.0, 15.0), (Willowherb, 13.0, 24.0)],
                        under: LOW,
                        empty: 0.4,
                        many: 4,
                    },
                );
            }
        }
    }
    fn rim(&mut self, c: &Common, dice: &mut Dice) {
        match self.layer {
            0 => {
                // The wall of the crater, broken through in a few places. One piece is the highest.
                let from = dice.from(0.0, W as f32);
                let (mut x, mut tall) = (0.0, dice.from(92.0, 124.0));
                while x < W as f32 - 200.0 {
                    let half = dice.from(150.0, 460.0).min((W as f32 - x) * 0.5);
                    self.walls.push(Wall::new(
                        from + x + half,
                        dice.from(150.0, 230.0),
                        (half, tall),
                        0.46,
                        0.0,
                        dice,
                    ));
                    x += half * 2.0 + dice.from(50.0, 220.0);
                    tall = dice.from(44.0, 90.0);
                }
                self.cones.push(Cone {
                    x: from - 60.0,
                    z: 250.0,
                    wide: 130.0,
                    high: dice.from(26.0, 46.0),
                    mouth: 14.0,
                    gap: -1.5,
                    tone: None,
                    hot: true,
                });
            }
            1 => {
                self.drifts(c, dice, (10.0, 30.0), (300.0, 640.0), (0.4, 0.8));
                // Water gathers in many craters.
                if dice.roll() < 0.6 {
                    let wide = dice.from(230.0, 420.0);
                    self.pools.push(Pool {
                        x: dice.from(0.0, W as f32),
                        z: dice.from(120.0, 150.0),
                        wide,
                        deep: dice.from(38.0, 54.0),
                    });
                    self.lift = 1.0;
                }
                for x in round(dice, (560.0, 1200.0)) {
                    self.walls.push(Wall::new(
                        x,
                        184.0,
                        (dice.from(50.0, 150.0), dice.from(22.0, 46.0)),
                        0.3,
                        0.0,
                        dice,
                    ));
                }
            }
            2 => {
                self.floor = if dice.roll() < 0.5 { Floor::Lava } else { Floor::Cinder };
                self.drifts(c, dice, (6.0, 20.0), (300.0, 620.0), (0.45, 0.80));
                self.boulders(dice, (260.0, 640.0), (8.0, 22.0));
                self.fins(dice, (640.0, 1300.0), (14.0, 32.0));
                self.smoke(dice, (900.0, 1800.0), (50.0, 100.0));
                self.wood = Some((8.0, 14.0, 0.34));
            }
            _ => self.near(c, dice, 0.50),
        }
    }
    fn plain(&mut self, c: &Common, dice: &mut Dice) {
        match self.layer {
            0 => {
                for (k, x) in round(dice, (260.0, 560.0)).into_iter().enumerate() {
                    let tall = if k == 0 { dice.from(98.0, 134.0) } else { dice.from(30.0, 96.0) };
                    self.rocks.push(Rock {
                        form: Form::Crag,
                        x,
                        z: self.deep * dice.from(0.3, 0.8),
                        tall,
                        wide: tall * dice.from(0.42, 0.95),
                    });
                }
            }
            1 => {
                self.drifts(c, dice, (8.0, 24.0), (320.0, 640.0), (0.4, 0.8));
                self.fins(dice, (520.0, 1100.0), (16.0, 42.0));
                for x in round(dice, (700.0, 1400.0)) {
                    let tall = dice.from(30.0, 66.0);
                    self.rocks.push(Rock {
                        form: Form::Crag,
                        x,
                        z: self.deep * dice.from(0.4, 0.8),
                        tall,
                        wide: tall * dice.from(0.5, 1.2),
                    });
                }
            }
            2 => {
                self.drifts(c, dice, (10.0, 30.0), (260.0, 560.0), (0.45, 0.80));
                self.fins(dice, (700.0, 1400.0), (14.0, 32.0));
                self.wood = Some((7.0, 13.0, 0.40));
                self.smoke(dice, (700.0, 1500.0), (50.0, 100.0));
            }
            _ => self.near(c, dice, 0.42),
        }
    }
    fn columns(&mut self, dice: &mut Dice) {
        match self.layer {
            0 => {
                for (k, x) in round(dice, (340.0, 720.0)).into_iter().enumerate() {
                    let tall = if k == 0 { dice.from(76.0, 108.0) } else { dice.from(40.0, 84.0) };
                    self.walls.push(Wall::new(
                        x,
                        self.deep * dice.from(0.3, 0.9),
                        (dice.from(120.0, 330.0), tall),
                        0.5,
                        5.0,
                        dice,
                    ));
                }
            }
            1 => {
                for (k, x) in round(dice, (420.0, 860.0)).into_iter().enumerate() {
                    let tall = if k == 0 { dice.from(76.0, 112.0) } else { dice.from(24.0, 62.0) };
                    self.walls.push(Wall::new(
                        x,
                        self.deep * dice.from(0.4, 0.8),
                        (dice.from(60.0, 170.0), tall),
                        0.34,
                        7.0,
                        dice,
                    ));
                }
            }
            2 => {
                for x in round(dice, (480.0, 1100.0)) {
                    self.walls.push(Wall::new(
                        x,
                        dice.from(110.0, 146.0),
                        (dice.from(24.0, 70.0), dice.from(18.0, 40.0)),
                        0.3,
                        7.0,
                        dice,
                    ));
                }
                self.boulders(dice, (260.0, 600.0), (8.0, 20.0));
                self.wood = Some((8.0, 14.0, 0.36));
            }
            3 => {
                for x in round(dice, (620.0, 1300.0)) {
                    self.walls.push(Wall::new(
                        x,
                        dice.from(160.0, 188.0),
                        (dice.from(34.0, 100.0), dice.from(28.0, 64.0)),
                        0.3,
                        9.0,
                        dice,
                    ));
                }
                self.boulders(dice, (300.0, 700.0), (12.0, 32.0));
                self.smoke(dice, (900.0, 1800.0), (60.0, 110.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (200.0, 480.0),
                        back: (120.0, 192.0),
                        lead: &[(Pole, 28.0, 50.0)],
                        under: &[(Shoots, 4.0, 8.0)],
                        empty: 0.5,
                        many: 3,
                    },
                );
            }
            _ => {
                for x in round(dice, (560.0, 1100.0)) {
                    self.walls.push(Wall::new(
                        x,
                        dice.from(232.0, 262.0),
                        (dice.from(60.0, 150.0), dice.from(34.0, 84.0)),
                        0.3,
                        13.0,
                        dice,
                    ));
                }
                self.boulders(dice, (420.0, 900.0), (20.0, 52.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (260.0, 560.0),
                        back: (222.0, 268.0),
                        lead: TRUNKS,
                        under: LOW,
                        empty: 0.52,
                        many: 3,
                    },
                );
            }
        }
    }
    fn lava(&mut self, c: &Common, dice: &mut Dice) {
        self.floor = Floor::Lava;
        self.cover = -0.8;
        // What stands near us: blocks, ridges of glass, or what is left of a wood.
        let near = c.dice(79).from(0.0, 3.0) as i32;
        if self.layer > 0 {
            for x in round(dice, (520.0, 1300.0)) {
                self.hot.push([
                    x,
                    self.deep * dice.from(0.45, 0.94),
                    dice.from(50.0, 170.0),
                    dice.swing() * 0.25,
                ]);
            }
        }
        match self.layer {
            0 => {
                // Fire mountains: cones of cinder, red, ochre and black, at uneven steps and in groups.
                for (k, x) in round(dice, (70.0, 330.0)).into_iter().enumerate() {
                    let wide = if k == 0 {
                        dice.from(180.0, 236.0)
                    } else {
                        lerp(56.0, 210.0, dice.roll().powf(1.5))
                    };
                    let (high, mouth) = (wide * dice.from(0.34, 0.47), wide * dice.from(0.12, 0.24));
                    // One behind the other they would look like one mountain with a hat on.
                    if self.cones.iter().any(|o| apart(o.x, x).abs() < 0.5 * (o.wide + wide)) {
                        continue;
                    }
                    self.cones.push(Cone {
                        x,
                        z: dice.from(60.0, 200.0),
                        wide,
                        high,
                        mouth,
                        gap: dice.from(-1.2, 1.2),
                        tone: Some(cinders(dice)),
                        hot: k == 0,
                    });
                }
            }
            1 => {
                self.swell = 11.0;
                self.boulders(dice, (160.0, 520.0), (8.0, 22.0));
                self.fins(dice, (360.0, 900.0), (14.0, 38.0));
            }
            2 => {
                self.swell = 11.0;
                self.boulders(dice, (200.0, 560.0), (10.0, 26.0));
                self.fins(dice, (420.0, 960.0), (14.0, 36.0));
                self.smoke(dice, (600.0, 1300.0), (50.0, 110.0));
            }
            3 => {
                self.drifts(c, dice, (6.0, 16.0), (460.0, 900.0), (0.4, 0.7));
                match near {
                    0 => self.boulders(dice, (260.0, 600.0), (18.0, 52.0)),
                    1 => self.glass(dice, (300.0, 700.0), (24.0, 66.0)),
                    _ => self.grow(
                        dice,
                        &Groves {
                            step: (150.0, 380.0),
                            back: (120.0, 192.0),
                            lead: &[(Pole, 34.0, 60.0), (Burnt, 28.0, 48.0)],
                            under: &[(Charred, 12.0, 26.0)],
                            empty: 0.3,
                            many: 5,
                        },
                    ),
                }
                self.glass(dice, (520.0, 1100.0), (16.0, 40.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (300.0, 700.0),
                        back: (120.0, 192.0),
                        lead: &[(Pole, 26.0, 46.0)],
                        under: &[(Shoots, 4.0, 8.0)],
                        empty: 0.5,
                        many: 2,
                    },
                );
            }
            _ => {
                match near {
                    0 => self.boulders(dice, (300.0, 680.0), (30.0, 86.0)),
                    1 => self.glass(dice, (400.0, 860.0), (44.0, 108.0)),
                    _ => self.grow(
                        dice,
                        &Groves {
                            step: (190.0, 430.0),
                            back: (222.0, 268.0),
                            lead: TRUNKS,
                            under: LOW,
                            empty: 0.3,
                            many: 5,
                        },
                    ),
                }
                self.glass(dice, (640.0, 1300.0), (28.0, 66.0));
                self.grow(
                    dice,
                    &Groves {
                        step: (300.0, 640.0),
                        back: (222.0, 268.0),
                        lead: TRUNKS,
                        under: LOW,
                        empty: 0.60,
                        many: 2,
                    },
                );
            }
        }
    }
    fn breathing(&mut self, c: &Common, dice: &mut Dice) {
        self.floor = Floor::Mud;
        self.cover = -0.5;
        let seed = c.salt.wrapping_add(self.layer as u32 * 20 + 6);
        let water = Wear { bite: 0.09, spring: 5.0, steep: 0.9 };
        match self.layer {
            0 | 1 => {
                let high = if self.layer == 0 { dice.from(50.0, 92.0) } else { dice.from(30.0, 56.0) };
                let masses = peaks(dice, (120.0, 300.0), (0.20, 0.84));
                self.range =
                    Some(Range { masses, deep: self.deep as usize, ages: 40, water, high, round: 0.6, seed });
                for x in round(dice, (170.0, 520.0)) {
                    self.vents.push([x, self.deep * dice.from(0.15, 0.55), dice.from(40.0, 104.0)]);
                }
            }
            2 => {
                self.swell = 6.0;
                for x in round(dice, (380.0, 800.0)) {
                    let wide = dice.from(50.0, 130.0);
                    self.pools.push(Pool { x, z: dice.from(96.0, 126.0), wide, deep: wide * 0.22 });
                    self.vents.push([x + dice.swing() * wide, 128.0, dice.from(50.0, 110.0)]);
                }
                self.wood = Some((8.0, 14.0, 0.40));
            }
            _ => {
                self.near(c, dice, 0.40);
                for x in round(dice, (520.0, 1100.0)) {
                    self.vents.push([x, self.deep * 0.88, dice.from(40.0, 80.0)]);
                }
            }
        }
    }
    /// Black glass is lava that cooled too fast to grow grains. It breaks into ridges with edges like blades.
    fn glassy(&mut self, c: &Common, dice: &mut Dice) {
        match self.layer {
            0 => {
                // One long range leads. Lower ones stand far off from it, with the open plain between them.
                for (k, x) in round(dice, (330.0, 700.0)).into_iter().enumerate() {
                    let (tall, long) = if k == 0 {
                        (dice.from(98.0, 130.0), dice.from(1.6, 2.5))
                    } else {
                        (dice.from(30.0, 80.0), dice.from(1.2, 3.0))
                    };
                    self.rocks.push(Rock {
                        form: Form::Blades,
                        x,
                        z: self.deep * dice.from(0.3, 0.8),
                        tall,
                        wide: tall * long,
                    });
                }
            }
            1 | 2 => {
                (self.floor, self.cover) = (Floor::Lava, 0.4);
                self.drifts(c, dice, (8.0, 26.0), (320.0, 640.0), (0.45, 0.80));
                self.fins(dice, (420.0, 900.0), (18.0, 46.0));
                for x in round(dice, (900.0, 1700.0)) {
                    self.hot.push([
                        x,
                        self.deep * dice.from(0.45, 0.94),
                        dice.from(50.0, 130.0),
                        dice.swing() * 0.25,
                    ]);
                }
                if self.layer == 2 {
                    self.smoke(dice, (800.0, 1600.0), (50.0, 110.0));
                    self.wood = Some((8.0, 14.0, 0.42));
                }
            }
            _ => {
                self.near(c, dice, 0.46);
                self.glass(dice, (460.0, 980.0), if self.layer == 3 { (22.0, 56.0) } else { (40.0, 100.0) });
            }
        }
    }
}

/// Cinders are red, ochre, brown or black, as the heat and the air left them.
fn cinders(dice: &mut Dice) -> Rgb {
    const TONES: [Rgb; 6] = [
        rgb(130, 68, 48),
        rgb(142, 90, 58),
        rgb(76, 60, 56),
        rgb(58, 52, 54),
        rgb(148, 112, 74),
        rgb(108, 62, 54),
    ];
    TONES[(dice.roll() * 6.0) as usize % 6]
}

// ---------------- How it is painted ----------------

pub fn stand(place: Place, layer: usize) -> Stand {
    // Dark rock drowns in the air sooner than snow: it gets less of it.
    let far = match Horizon::of(place) {
        Horizon::Glass => 0.20,
        h if h.flat() => 0.27,
        _ => 0.24,
    };
    Stand {
        pace: [0.02, 0.045, 0.10, 0.24, 0.48][layer],
        foot: [6.0, 26.0, 60.0, 112.0, 205.0][layer],
        haze: [far, 0.19, 0.14, 0.10, 0.06][layer],
    }
}

/// The colours of a strip.
struct Skin<'a> {
    c: &'a Common,
    l: &'a Lay,
    look: Look,
    patch: Noise,
    fine: Noise,
    streak: Noise,
    warm: Noise,
}
impl<'a> Skin<'a> {
    fn new(c: &'a Common, l: &'a Lay) -> Self {
        let k = l.layer;
        let seed = c.salt.wrapping_add(k as u32 * 40);
        let look = Look {
            hue: c.hue(k),
            wind: c.wind,
            ripple: [0.05, 0.06, 0.07, 0.09, 0.10][k],
            step: [9.0, 9.0, 9.0, 11.0, 13.0][k],
            shade: 0.02,
            seed,
        };
        let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, seed.wrapping_add(k));
        Self {
            c,
            l,
            look,
            patch: n(34, 26.0, 61),
            fine: n(300, 7.0, 62),
            streak: n(150, 40.0, 63),
            warm: n(13, 44.0, 64),
        }
    }
    /// What lies at a place, given how the ash came down there and how thick it lies.
    fn dab(&self, s: &Spot, along: f32, thick: f32) -> Dab {
        let ash = self.look.touch(s, along);
        let (patch, fine) = (self.patch.rough(s.x, s.z, 2), self.fine.rough(s.x, s.z + s.high, 2));
        if let Some(d) = self.flank(s, patch, fine) {
            return d;
        }
        let [dark, pale] = self.c.lava;
        let bare = match self.l.floor {
            Floor::Mud => return self.stains(s, ash, patch, fine),
            Floor::Cinder => {
                let own = mix(
                    mix(dark, pale, 0.5 + patch + 0.4 * fine),
                    RUST,
                    0.55 * self.c.rust * smooth(0.05, 0.4, self.warm.rough(s.x, s.z, 2)),
                );
                Dab { own, west: s.west + 0.18 * fine, east: s.east + 0.18 * fine, ..ash }
            }
            Floor::Lava => Dab {
                own: mix(dark, pale, 0.42 + 0.8 * patch),
                west: s.west + 0.12 * fine,
                east: s.east + 0.12 * fine,
                ..ash
            },
        };
        // Ash fills the hollows first; its edge is torn.
        let t =
            smooth(-0.4, 2.2, thick + self.l.cover + self.c.cover + 2.6 * patch + 1.4 * fine - 5.0 * s.open);
        let own = mix(bare.own, ash.own, t);
        // The first green comes where the rain gathers.
        let green = self.c.green
            * smooth(
                0.0,
                0.42,
                self.warm.rough(s.x + 700.0, s.z, 3) - 0.6 * s.open - 0.30 + 0.35 * self.c.green,
            )
            * smooth(-0.35, 0.25, fine + 0.6 * patch);
        Dab {
            own: mix(own, GREEN, 0.72 * green),
            west: lerp(bare.west, ash.west, t),
            east: lerp(bare.east, ash.east, t),
            ..ash
        }
    }
    /// The flank of a mountain: dark ribs of lava, pale ash in the gullies, rust and sulphur round the mouth.
    fn flank(&self, s: &Spot, patch: f32, fine: f32) -> Option<Dab> {
        let cone =
            self.l.cones.iter().filter(|c| apart(c.x, s.x).abs() < c.wide && s.high > 3.0).min_by(
                |a, b| (apart(a.x, s.x) / a.wide).abs().total_cmp(&(apart(b.x, s.x) / b.wide).abs()),
            )?;
        let (dx, up) = (apart(cone.x, s.x), (s.high / cone.high).clamp(0.0, 1.1));
        let turn = (dx / (s.z - cone.z).abs().max(6.0)).atan();
        let line = self.streak.rough(turn * 330.0 + 1000.0 + dx * 0.12, s.high * 0.22, 3)
            * smooth(500.0, 330.0, cone.wide)
            + 0.9 * patch * smooth(330.0, 500.0, cone.wide);
        let [dark, pale] = self.c.lava;
        let t = smooth(-0.35, 0.40, line - 2.2 * s.open + 0.35 * (up - 0.45) + 0.3 * fine);
        // Inside its mouth all is black with soot and lies in its own shade.
        let inside = smooth(1.05, 0.75, (dx * dx + 1.3 * (s.z - cone.z).powi(2)).sqrt() / cone.mouth);
        let burnt = |d: Dab| Dab {
            own: mix(d.own, rgb(46, 38, 38), 0.85 * inside),
            west: lerp(d.west, 0.30, 0.8 * inside),
            east: lerp(d.east, 0.30, 0.8 * inside),
            ..d
        };
        if let Some(tone) = cone.tone {
            // Loose cinder runs down in stripes. Ash of a later fire lies on one side.
            let own =
                mix(dim(tone, 0.72), dim(tone, 1.22), smooth(-0.4, 0.4, line + 0.4 * fine - 1.6 * s.open));
            let own = mix(own, mix(dark, pale, 0.4), 0.55 * smooth(0.30, 0.0, up + 0.3 * patch));
            let own = mix(
                own,
                self.look.hue.pale,
                0.50 * smooth(0.05, 0.45, patch + 0.3 * self.c.wind.0 * dx / cone.wide),
            );
            let on = |v: f32| (v * 1.10 - 0.05 + 0.10 * fine).clamp(0.0, 1.0);
            return Some(burnt(Dab { own, west: on(s.west), east: on(s.east), snow: 0.0, leaf: 0.0 }));
        }
        let own = mix(
            mix(dark, pale, 0.25 + patch),
            mix(self.look.hue.deep, self.look.hue.pale, 0.45 + 0.75 * up),
            t,
        );
        // Moss is the first to come back. It climbs the gullies from below.
        let moss = smooth(0.35, 0.85, self.c.green)
            * smooth(0.70, 0.25, up + 0.5 * patch)
            * smooth(-0.15, 0.25, line + 0.4 * fine);
        let own = mix(own, MOSS, 0.50 * moss);
        let red = (0.35 + 0.65 * self.c.rust) * smooth(0.62, 0.98, up + 0.25 * line);
        let own = mix(own, RUST, 0.72 * red);
        let own = mix(own, SULPHUR, 0.45 * smooth(0.92, 1.04, up + 0.20 * fine) * self.c.rust);
        let on = |v: f32| (v * 1.10 - 0.05 + 0.16 * fine).clamp(0.0, 1.0);
        Some(burnt(Dab { own, west: on(s.west), east: on(s.east), snow: 0.0, leaf: 0.0 }))
    }
    /// Soft ground where hot water and steam come out: white sinter, sulphur, rust, grey clay, in rings and tongues.
    fn stains(&self, s: &Spot, ash: Dab, patch: f32, fine: f32) -> Dab {
        let near = self
            .l
            .vents
            .iter()
            .map(|[x, z, _]| (apart(*x, s.x).powi(2) + ((s.z - z) * 1.6).powi(2)).sqrt())
            .fold(f32::MAX, f32::min);
        let spring =
            self.l.pools.iter().map(|p| 90.0 * (1.0 - p.over(s.x, s.z)).max(0.0)).fold(f32::MAX, f32::min);
        let heat = (52.0 / (near.min(spring) + 30.0)).min(1.4)
            + 0.70 * self.warm.rough(s.x, s.z + s.high, 3)
            + 0.35 * patch
            - 0.4 * s.open
            + 0.05
            + 0.13 * self.c.rust;
        let own = mix(
            mix(self.c.lava[0], self.c.lava[1], 0.7 + patch),
            ash.own,
            0.7 * smooth(-0.15, 0.55, 0.8 * patch + 0.6 * fine - 2.0 * s.open),
        );
        let own = mix(own, mix(RUST, rgb(170, 122, 84), 0.4 + fine), 0.70 * smooth(0.50, 0.70, heat));
        let own = mix(own, mix(SULPHUR, rgb(204, 188, 126), 0.4 + fine), 0.72 * smooth(0.76, 0.94, heat));
        let own = mix(own, rgb(206, 202, 190), 0.80 * smooth(1.02, 1.22, heat));
        Dab { own, west: s.west + 0.08 * fine, east: s.east + 0.08 * fine, ..ash }
    }
}

/// How the strip lies: mountains, or drifts of ash on uneven ground.
fn lie(c: &Common, l: &Lay) -> Heap {
    let seed = c.salt.wrapping_add(l.layer as u32 * 9);
    if let Some(r) = &l.range {
        let high = range(r);
        let thick = high.map(|_| 0.0);
        let along = Field { v: (0..high.v.len()).map(|i| (i % high.w) as f32 * high.cell).collect(), ..high };
        let edge = high.map(|_| sand::FAR);
        return Heap { high, along, thick, edge };
    }
    let (roll, small, brim) = (
        Noise::new([7, 9, 11, 13, 13][l.layer], 110.0, seed),
        Noise::new(40, 34.0, seed.wrapping_add(1)),
        Noise::new(if l.layer < 3 { 15 } else { l.brim.0 }, 400.0, seed.wrapping_add(2)),
    );
    let ground = |x: f32, z: f32| {
        let back = smooth(0.55, 1.0, z / l.deep);
        let lift = match l.layer {
            4 => l.lift * back + 14.0 * l.brim.1 * back * brim.rough(x, 0.0, 2),
            3 => back * l.lift * (0.4 + 1.6 * l.brim.1 * brim.rough(x, 0.0, 3)),
            _ => back * l.lift * (0.4 + 1.6 * brim.rough(x, 0.0, 3)),
        };
        let mut high = lift + l.swell * roll.rough(x, z, 2) + 0.18 * l.swell * small.at(x, z);
        for p in &l.pools {
            high = lerp(high, -2.0, smooth(-0.45, 0.02, p.over(x, z)));
        }
        high
    };
    if l.cones.is_empty() {
        return sand::heap(
            &l.crests,
            l.deep as usize,
            SQUEEZE[l.layer],
            [8.0, 7.0, 6.0, 8.0, 9.0][l.layer],
            ground,
        );
    }
    let gully = Noise::new(26, 46.0, seed.wrapping_add(3));
    let mut high = Field::new(4, l.deep as usize, |x, z| {
        l.cones.iter().map(|c| c.at(x, z, &gully)).fold(0.0, f32::max) + 0.5 * ground(x, z)
    });
    let still = high.map(|_| 0.0);
    // Loose cinder stands at a slope of about 0.6 and no steeper (a cell is 4 art pixels wide).
    wear(&mut high, &still, 7, Wear { bite: 0.035, spring: 4.0, steep: 2.5 });
    let high = high.finer();
    let along = Field { v: (0..high.v.len()).map(|i| (i % high.w) as f32 * high.cell).collect(), ..high };
    Heap { thick: high.map(|_| 0.0), edge: high.map(|_| sand::FAR), high, along }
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
        if l.range.is_some() { 1.7 } else { [2.2, 2.2, 2.0, 1.9, 1.9][layer] },
        brush,
        |s, along, thick| skin.dab(s, along, thick),
    );
    stage.hone(&skin.look);
    if l.floor == Floor::Lava && layer > 0 {
        plates(&c, &l, &mut stage);
    }
    for p in &l.pools {
        stage.flood([rgb(126, 168, 176), rgb(170, 190, 186)], |x, z| p.over(x, z));
    }
    embers(&c, &l, &mut stage);
    if let Some(wood) = l.wood {
        trunks(&c, &l, wood, &mut stage);
    }
    stage.set(things(&c, &l));
    let mut strip = stage.c.strip();
    // What glows gets a mark of its own: its cover is one step below full. The light of the hour does not reach it.
    for (c, f) in strip.color.iter_mut().zip(&mut strip.form) {
        if f[2] == 255 && f[3] == 255 {
            (c[3], f[2], f[3]) = (254, 0, 0);
        }
    }
    breathe(&c, &l, &stage, &mut strip);
    strip
}

/// Lets a place glow by itself, `k` from 0 to 1.
fn glow(d: &mut Dab, own: Rgb, k: f32) {
    *d = Dab {
        own: mix(dim(d.own, 0.5), own, k),
        west: d.west * 0.5,
        east: d.east * 0.5,
        snow: 1.0,
        leaf: 1.0,
    };
}

/// Cooled lava: a skin that lies in folds and is broken here and there into plates. A few cracks in it are still hot.
fn plates(c: &Common, l: &Lay, stage: &mut Stage) {
    let size = [0.0, 16.0, 24.0, 33.0, 42.0][l.layer];
    let (torn, seed) = (Noise::new(80, 22.0, c.salt), c.salt.wrapping_add(500 + l.layer as u32));
    let broken = Noise::new([1, 26, 20, 15, 13][l.layer], 46.0, seed.wrapping_add(1));
    let row = 0.5 / (l.rise * size);
    stage.etch(|s, thick, d| {
        let open = smooth(2.4, 0.4, thick + 2.0 * torn.rough(s.x + 300.0, s.z, 2));
        if open < 0.05 {
            return;
        }
        let (x, z) = (s.x + 0.35 * size * torn.at(s.x, s.z), s.z + 0.22 * size * torn.at(s.x + 500.0, s.z));
        let (edge, id) = cell(x, z, size, seed);
        let crack = open * smooth(row + 0.05, row * 0.5, edge);
        let gap = crack * smooth(-0.12, 0.22, broken.rough(s.x, s.z, 2));
        let brim = open * smooth(row * 3.0 + 0.16, row * 1.5 + 0.05, edge) * (1.0 - crack);
        // Folds: skin of the flow that was pushed together, in bows one behind the other.
        let fold = ((edge * 4.0 + id * 6.0 + 0.6 * torn.at(x * 2.0, z * 2.0)) * TAU).sin()
            * smooth(0.35, 0.65, id)
            * smooth(0.06, 0.26, edge)
            * open;
        let tilt = (id - 0.5) * 0.26 * open;
        d.own = mix(
            dim(d.own, 1.0 + 0.22 * (id * 7.0).fract() * open - 0.11 * open),
            rgb(34, 30, 32),
            0.72 * gap,
        );
        let shine = tilt + 0.10 * brim * gap.max(0.4) + 0.13 * fold;
        (d.west, d.east) =
            ((d.west + shine) * (1.0 - 0.5 * gap), (d.east - tilt * 2.0 + shine) * (1.0 - 0.5 * gap));
        let near = l.hot.iter().any(|[x0, z0, half, slope]| {
            let dx = apart(*x0, s.x);
            dx.abs() < *half
                && (s.z - z0 - slope * dx - 20.0 * torn.at(s.x * 0.5 + 100.0, *z0)).abs() < size * 0.40
        });
        if near && crack > 0.4 {
            glow(d, HOT, 1.0);
        } else if near && brim > 0.35 {
            // The rock beside it is only dull red.
            glow(d, EMBER, 0.45 * brim);
        }
    });
}

/// What still burns: fire in the mouth of a mountain, a thin stream down its flank, and the ground where smoke comes out.
fn embers(c: &Common, l: &Lay, stage: &mut Stage) {
    let sway = Noise::new(200, 9.0, c.salt.wrapping_add(88));
    for cone in l.cones.iter().filter(|m| m.hot) {
        let reach = cone.mouth * 1.1;
        for dx in -reach as i32..=reach as i32 {
            let (k, x) =
                (1.0 - (dx as f32 / reach).powi(2), (cone.x as i32 + dx).rem_euclid(W as i32) as usize);
            let top = (0..H).find(|r| stage.c.deep[r * W + x] < f32::MAX).unwrap_or(H);
            for down in 0..(1.0 + 4.0 * k) as usize {
                if top + down < H {
                    glow(&mut stage.c.dab[(top + down) * W + x], EMBER, k * (1.0 - down as f32 * 0.18));
                }
            }
        }
        // It ran out where the rim is broken down, and most of it has gone dark.
        let side = if cone.gap > 0.0 { 1.0 } else { -1.0 };
        let (step, many) = (0.5 * cone.wide / 500.0, 500);
        for k in 0..many {
            let down = k as f32 * step;
            let (x, z) = (
                cone.x + side * (cone.mouth * 0.3 + 0.35 * down) + 7.0 * sway.rough(down * 3.0, 1.0, 2),
                cone.z - cone.mouth * 0.8 - down,
            );
            let (x, z) = (x.rem_euclid(W as f32), z.max(1.0));
            let i = (stage.g.row(x, z).max(0.0) as usize).min(H - 1) * W + x as usize % W;
            let left = (1.0 - k as f32 / many as f32) * smooth(-0.45, 0.05, sway.at(down * 9.0, 40.0));
            if (stage.c.deep[i] - z).abs() < 8.0 && left > 0.15 {
                glow(&mut stage.c.dab[i], EMBER, left);
            }
        }
    }
    if l.floor == Floor::Mud {
        return;
    }
    for (n, [x, z, _]) in l.vents.iter().enumerate() {
        let (cx, row) = (x.rem_euclid(W as f32) as i32, stage.g.row(x.rem_euclid(W as f32), *z) as i32);
        for dy in -1..=2 {
            for dx in -5..=5 {
                let hot = hash(dx + 40 * dy, n as i32, c.salt);
                let i =
                    (row + dy).clamp(0, H as i32 - 1) as usize * W + (cx + dx).rem_euclid(W as i32) as usize;
                if hot > 0.55 + 0.08 * (dx.abs() + dy.abs()) as f32 && stage.c.deep[i] < f32::MAX {
                    glow(&mut stage.c.dab[i], HOT, hot * 0.9);
                }
            }
        }
    }
}

/// A burnt wood: black trunks without number, single ones where it was open.
fn trunks(c: &Common, l: &Lay, (small, large, open): (f32, f32, f32), stage: &mut Stage) {
    let seed = c.salt.wrapping_add(l.layer as u32 * 70 + 7);
    let wood = Noise::new(11, 70.0, seed);
    let stock: Vec<Vec<Sprite>> = (0..3)
        .map(|s| {
            (0..14)
                .map(|k| {
                    if k % 3 == 0 { Burnt } else { Pole }.grow(
                        lerp(small, large, s as f32 * 0.5) * lerp(0.6, 1.2, hash(k, s, seed)),
                        0.0,
                        seed + k as u32,
                    )
                })
                .collect()
        })
        .collect();
    let (dots, near) = (large < 8.0, stage.g.h.deep() * 0.86);
    let here = |x: f32, z: f32, _: f32| {
        wood.rough(x, z, 3) > open
            && !l.pools.iter().any(|p| p.over(x, z) > -0.1)
            && (l.layer != 3 || z > 60.0 && z < near + 40.0)
    };
    plant(
        &mut stage.c,
        &stage.g,
        (small * 0.66 + 1.0, large * 0.62),
        seed,
        here,
        |canvas, s, row, near, dice| {
            let air = 0.0;
            if dots {
                // So far away a trunk is one stroke of the brush.
                let tall = lerp(small, large, near) * lerp(0.6, 1.3, dice);
                let own = mix(rgb(44, 40, 42), rgb(96, 90, 88), dice * 7.0 % 1.0);
                for up in 0..tall as i32 {
                    let (r, x) = (row - up, s.x as usize % W);
                    if (0..H as i32).contains(&r) && canvas.deep[r as usize * W + x] >= s.z {
                        let light = 0.35 + 0.4 * dice;
                        canvas.set(
                            r as usize * W + x,
                            s.z,
                            Dab { own, west: light, east: light, snow: 0.0, leaf: 0.0 },
                        );
                    }
                }
                return;
            }
            let shelf = &stock[((near * 3.0) as usize).min(2)];
            canvas.place(&shelf[(dice * 14.0) as usize % 14], (s.x as i32, row + 1), s.z, (1.0, 1.0), air);
        },
    );
}

/// Smoke over the mouth of the great mountain, steam over cracks and springs.
fn breathe(c: &Common, l: &Lay, stage: &Stage, strip: &mut Strip) {
    let mut dice = c.dice(l.layer as u32 + 60);
    // Of the great mountains one or two still smoke.
    for (k, cone) in l.cones.iter().filter(|m| m.hot).enumerate() {
        // It comes out from behind the near side of the rim.
        let x = cone.x.rem_euclid(W as f32) as usize % W;
        let row = (0..H).find(|r| stage.c.deep[r * W + x] < cone.z).unwrap_or(H) as f32 + 2.0;
        let high = dice.from(72.0, 120.0);
        let (drift, wide) =
            (c.wind.0 * high * dice.from(0.6, 1.5), (cone.mouth * 0.45, high * dice.from(0.26, 0.40)));
        Breath {
            x: cone.x,
            row,
            high,
            drift,
            wide,
            thick: dice.from(0.62, 0.88),
            own: rgb(204, 196, 192),
            seed: c.salt.wrapping_add(k as u32),
        }
        .over(strip, &stage.c.deep, cone.z);
    }
    for (k, [x, z, high]) in l.vents.iter().enumerate() {
        let row = stage.g.row(x.rem_euclid(W as f32), *z) + 2.0;
        let drift = c.wind.0 * high * dice.from(0.2, 0.7);
        // Steam is white and full, smoke thin and grey.
        let (wide, thick, own) = if l.floor == Floor::Mud {
            ((dice.from(2.0, 5.0), high * dice.from(0.13, 0.24)), dice.from(0.50, 0.82), rgb(234, 236, 236))
        } else {
            ((1.6, high * dice.from(0.07, 0.13)), dice.from(0.34, 0.56), rgb(150, 144, 146))
        };
        Breath { x: *x, row, high: *high, drift, wide, thick, own, seed: c.salt.wrapping_add(k as u32 * 5) }
            .over(strip, &stage.c.deep, z - 5.0);
    }
}

/// Every rock and every plant of a strip.
fn things(c: &Common, l: &Lay) -> Vec<Thing> {
    let mut dice = c.dice(l.layer as u32 + 40);
    let seed = |k: usize| c.salt.wrapping_add((l.layer * 1000 + k) as u32);
    let mut all = Vec::new();
    for (k, r) in l.rocks.iter().enumerate() {
        all.push(r.carve(c.lava, Some(dim(c.hue(l.layer).pale, 1.08)), seed(k * 7), &mut dice));
    }
    for (k, w) in l.walls.iter().enumerate() {
        let vein =
            [Some(RUST), Some(mix(c.hue.pale, rgb(214, 200, 176), 0.5)), None][c.salt as usize / 13 % 3];
        all.push(w.thing(c.lava, c.hue.pale, vein, seed(k * 7 + 3)));
    }
    for (k, Growth(kind, x, z, tall)) in l.plants.iter().enumerate() {
        let green = matches!(kind, Shoots | Willowherb);
        // Where little has come back, most of the green is missing.
        if green && dice.roll() > 0.25 + 0.75 * c.green {
            continue;
        }
        let (x, z) = (x.rem_euclid(W as f32), z.clamp(2.0, l.deep - 6.0));
        all.push(Thing { s: kind.grow(*tall, c.wind.0, seed(k)), x, z, sunk: 1.0, air: 0.0 });
    }
    all
}
