//! Paints open heath: heather in flower and out of flower, pale grass, fern, bare rock, paths of deer, water and scattered trees,
//! from the far hills to the slope right behind the play field.

use super::base::{Field, Noise, Rgb, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::fell::{self, Lay, Scarp};
use super::floor::{self, scale};
use super::relief::{Ground, Spot, View, apart, plant};
use super::strew::{self, Strewn};
use super::tree::Dice;
use super::water::{self, Pool, Stream, Water};
use super::wild::{self, Calm, Stock, Wall, skyline};
use super::{FOOT, H, W};

/// The colours of the heath in one stretch, and how much of the land each of them takes.
#[derive(Clone, Copy)]
pub struct Coat {
    pub flower: Rgb,
    /// Another kind of heather that grows among the first in beds of its own.
    pub other: Rgb,
    pub wood: Rgb,
    pub straw: Rgb,
    pub green: Rgb,
    pub fern: Rgb,
    pub rock: Rgb,
    /// How much of the heather is in flower, and how much of the land is grass or fern instead of heather (-1 to 1).
    pub bloom: f32,
    pub grass: f32,
    pub ferns: f32,
    /// From the west above 0, from the east below.
    pub wind: f32,
}

pub struct Moor {
    pub lay: Lay,
    pub deep: usize,
    pub rise: f32,
    /// How steep the light sees the land, and how wide its hollows are.
    pub relief: (f32, f32),
    pub scarps: Vec<Scarp>,
    pub pools: Vec<Pool>,
    pub streams: Vec<Stream>,
    pub water: Water,
    /// The low places of the ground lie under the sea.
    pub sea: bool,
    /// Tors on the skyline: where, how wide, how tall.
    pub tors: Vec<(f32, f32, f32)>,
    /// How many boulders lie about.
    pub stones: i32,
    pub strewn: Vec<Strewn>,
    /// Size of a cushion of heather at the back and in front. None are drawn where they are smaller than a pixel.
    pub cushion: (f32, f32),
    /// Rock shows above this height, and where the ground is steeper than this.
    pub bare: f32,
    pub crag: f32,
    pub tracks: i32,
    pub coat: Coat,
    pub mist: (f32, f32),
    pub seed: u32,
}

/// What covers the ground.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin {
    Heather,
    Grass,
    Fern,
    Rock,
    Track,
}

/// Knows what grows where. Patches are `size` art pixels wide.
pub struct Carpet<'a> {
    coat: &'a Coat,
    broad: Noise,
    big: Noise,
    mid: Noise,
    fine: Noise,
    bloom: Noise,
    beds: Noise,
    joints: Noise,
    bare: f32,
    crag: f32,
    /// How much light is left on the ground between the cushions of heather. 1 where none are drawn.
    pub under: f32,
    /// How much light single plants far away throw back: too small to be seen, they still stand in each other's shade.
    pub far: f32,
    pub still: Calm,
    /// Paths that deer have trodden: where they begin, their turn, and which way they go.
    tracks: Vec<(f32, f32, f32)>,
    deep: f32,
}
impl<'a> Carpet<'a> {
    pub fn new(
        coat: &'a Coat,
        size: f32,
        (bare, crag): (f32, f32),
        tracks: i32,
        deep: f32,
        seed: u32,
    ) -> Self {
        let n = |wide: f32, k: u32| {
            Noise::new((W as f32 / wide).max(3.0) as i32, wide * 0.8, seed.wrapping_add(k))
        };
        let mut dice = Dice::new(seed.wrapping_add(90));
        let from = dice.from(0.0, W as f32);
        let tracks = (0..tracks)
            .map(|k| {
                (
                    from + (k as f32 + dice.from(-0.3, 0.3)) * W as f32 / tracks as f32,
                    dice.from(0.0, 6.0),
                    if dice.roll() < 0.5 { 1.0 } else { -1.0 },
                )
            })
            .collect();
        let beds = Noise::new(40, 7.0, seed.wrapping_add(5));
        Self {
            coat,
            broad: n(520.0, 6),
            big: n(size, 1),
            mid: n(size * 0.30, 2),
            fine: n((size * 0.07).max(5.0), 3),
            bloom: n(size * 0.6, 4),
            beds,
            joints: Noise::new(170, 70.0, seed.wrapping_add(7)),
            bare,
            crag,
            under: 1.0,
            far: 1.0,
            still: Calm::new(size * 0.8, deep, 0.0, seed.wrapping_add(8)),
            tracks,
            deep,
        }
    }
    /// How much light is left on the ground at a place: between the cushions it is dark, a still patch is closed.
    fn below(&self, s: &Spot) -> f32 {
        lerp(self.under, 0.80, self.still.at(s.x, s.z))
    }
    /// How far a place is from the nearest path of deer, less than 0 on it.
    fn track(&self, x: f32, z: f32) -> f32 {
        let k = self.deep / 200.0;
        let one = |(from, turn, way): &(f32, f32, f32)| {
            let path = |z: f32| {
                from + way * z * 2.1
                    + k * (70.0 * (z / (31.0 * k) + turn).sin() + 26.0 * (z / (13.0 * k) + turn * 2.0).sin())
            };
            let slant = (path(z + 1.0) - path(z - 1.0)) * 0.5;
            apart(path(z), x).abs() / (1.0 + slant * slant).sqrt() - k * lerp(2.4, 0.9, z / self.deep)
        };
        self.tracks.iter().map(one).fold(f32::MAX, f32::min)
    }
    /// What grows at a place, `shore` art pixels from the water (below 0 on land). `stray` (-0.5 to 0.5) lets single plants grow
    /// over the edge of their bed.
    pub fn skin(&self, s: &Spot, shore: f32, stray: f32) -> Skin {
        let (big, mid) = (self.big.rough(s.x, s.z, 3), self.mid.rough(s.x, s.z, 2));
        let fine = self.fine.at(s.x, s.z);
        if s.steep - 1.1 * mid - 0.4 * fine > self.crag
            || s.high + 22.0 * mid + 26.0 * s.open + 9.0 * big > self.bare
        {
            return Skin::Rock;
        }
        if self.track(s.x, s.z) < 0.6 * fine {
            return Skin::Track;
        }
        // Heather keeps to dry backs, grass to the hollows and to where water seeps, fern to the slopes below.
        let dry = 0.8 * big
            + 0.9 * self.broad.at(s.x, s.z)
            + 0.40 * mid
            + 1.6 * s.open
            + 0.10 * fine
            + 0.30 * stray
            - 0.42 * self.coat.grass
            + 0.18
            - 0.4 * smooth(-13.0, -2.0, shore);
        if dry > 0.0 {
            Skin::Heather
        } else if self.mid.rough(s.x + 700.0, s.z + 90.0, 2)
            + 0.5 * self.coat.ferns
            + 0.3 * s.steep
            + 0.2 * stray
            > 0.34
        {
            Skin::Fern
        } else {
            Skin::Grass
        }
    }
    /// How much of the heather is in flower here, from 0 to 1.
    pub fn blooms(&self, s: &Spot) -> f32 {
        smooth(-0.34, 0.20, self.bloom.rough(s.x, s.z, 2) + 0.7 * (self.coat.bloom - 0.5) + 0.4 * s.open)
    }
    /// Which heather grows here: 2 the common one, 3 the other kind.
    fn kind(&self, s: &Spot, dice: f32) -> usize {
        let v = self.big.at(s.x + 500.0, s.z + 60.0)
            + 0.5 * self.mid.rough(s.x + 300.0, s.z, 2)
            + (dice * 53.0 % 1.0 - 0.5) * 0.2;
        if v > 0.12 { 3 } else { 2 }
    }
    /// The colour of a place. Between the cushions lies peat in the shade.
    pub fn own(&self, s: &Spot, skin: Skin, shore: f32) -> Rgb {
        let (c, fine, mid) = (self.coat, self.fine.rough(s.x, s.z, 2), self.mid.rough(s.x + 300.0, s.z, 2));
        let under = self.below(s);
        match skin {
            Skin::Heather => {
                let old = mix(c.wood, mix(c.wood, c.green, 0.6), smooth(0.0, 0.35, mid));
                let flower = mix(
                    c.flower,
                    c.other,
                    smooth(0.02, 0.22, self.big.at(s.x + 500.0, s.z + 60.0) + 0.5 * mid),
                );
                let own = mix(old, flower, (self.blooms(s) * (0.86 + 0.5 * fine)).clamp(0.0, 1.0));
                mix(scale(own, under), rgb(66, 50, 44), 1.1 * (1.0 - under) * (0.8 + fine).clamp(0.0, 1.0))
            }
            Skin::Grass => {
                let wet = smooth(-0.05, 0.55, mid - 1.6 * s.open) * 0.75;
                scale(
                    mix(c.straw, c.green, wet.max(smooth(-9.0, -1.0, shore) * 0.7)),
                    (0.5 + 0.5 * under) * (1.0 + 0.16 * fine),
                )
            }
            Skin::Fern => scale(c.fern, under * (1.0 + 0.24 * fine)),
            Skin::Track => scale(rgb(168, 148, 118), 1.0 + 0.15 * fine),
            Skin::Rock => {
                // Level beds, and upright joints that cut the face into buttresses. Every bed has weathered in its own way.
                let bed = self.beds.cells(24).rough(s.x, s.high + 16.0 * self.broad.at(s.x, 900.0), 2);
                let joint = smooth(0.11, 0.0, self.joints.at(s.x, s.high).abs())
                    + 0.6 * smooth(0.07, 0.0, self.beds.cells(12).at(s.x + 300.0, s.high * 0.8).abs());
                let face = 1.12 + 0.55 * self.joints.cells(85).at(s.x + 600.0, s.high * 0.4);
                scale(
                    mix(c.rock, rgb(128, 128, 108), smooth(0.1, 0.4, mid) * 0.4),
                    (face + 0.24 * bed + 0.14 * fine) * (1.0 - 0.50 * joint.min(1.0)),
                )
            }
        }
    }
    pub fn dab(&self, s: &Spot, shore: f32, light: f32) -> Dab {
        let fine = self.fine.rough(s.x + 77.0, s.z, 2);
        let skin = self.skin(s, shore, fine);
        let (rough, leaf) = match skin {
            Skin::Heather => (0.10, 0.35),
            Skin::Grass => (0.06, 0.8),
            Skin::Fern => (0.10, 0.7),
            Skin::Track => (0.03, 0.1),
            Skin::Rock => (0.16, 0.0),
        };
        // Heather swallows light, grass throws it back.
        let k = light * if skin == Skin::Heather { 0.92 } else { 1.02 };
        let on = |v: f32| (v * k + rough * fine).clamp(0.0, 1.0);
        Dab {
            own: scale(self.own(s, skin, shore), self.far),
            west: on(s.west),
            east: on(s.east),
            snow: 0.9,
            leaf,
        }
    }
}

/// Clouds hold back the light here and there: long shadows with room between them.
pub fn clouded(x: f32, z: f32, seed: u32) -> f32 {
    const COVER: Noise = Noise::new(5, 150.0, 0);
    let n = Noise { seed, ..COVER };
    lerp(0.42, 1.10, smooth(-0.20, 0.02, n.rough(x, z, 2)))
}

/// Small plants of the ground, in the colours of the stretch.
pub struct Turf {
    /// Heather out of flower, half in flower, in full flower, and the other kind.
    heather: [Stock; 4],
    blades: Stock,
    ferns: Stock,
}
impl Turf {
    pub fn new(coat: &Coat, (small, large): (f32, f32)) -> Self {
        let of = |flower: Rgb, much: f32| {
            Stock::new(small, large, 6, |wide, seed| {
                wild::heather(wide, mix(coat.wood, coat.green, 0.25), mix(coat.wood, flower, much), seed)
            })
        };
        Self {
            heather: [
                of(coat.flower, 0.12),
                of(coat.flower, 0.62),
                of(coat.flower, 1.0),
                of(coat.other, 1.0),
            ],
            blades: Stock::new(small * 0.8, large * 0.8, 6, |wide, seed| {
                wild::blades(wide, wide * 0.75, coat.wind, seed)
            }),
            ferns: Stock::new(small, large, 5, |wide, seed| floor::fern(wide, scale(coat.fern, 1.12), seed)),
        }
    }
    /// Sets the plant that fits the ground down on it.
    pub fn set(
        &self,
        c: &mut Canvas,
        carpet: &Carpet,
        s: &Spot,
        (row, shore, light): (i32, f32, f32),
        size: f32,
        dice: f32,
    ) {
        let skin = carpet.skin(s, shore, dice * 71.0 % 1.0 - 0.5);
        let at = (s.x as i32, row);
        let on = |v: f32| (0.26 + 0.98 * v * light).min(1.06);
        let (w, e) = (on(s.west), on(s.east));
        // In a still patch only a few plants stand out from the others.
        let calm = carpet.still.at(s.x, s.z) * if dice * 43.0 % 1.0 < 0.07 { 0.3 } else { 0.86 };
        let set = |of: &Stock, d: Dab| {
            let d = of.soft(d, calm);
            Dab { west: d.west * w, east: d.east * e, ..d }
        };
        match skin {
            Skin::Heather => {
                let b = carpet.blooms(s) + (dice * 31.0 % 1.0 - 0.5) * 0.3;
                let of = &self.heather[if b < 0.3 {
                    0
                } else if b < 0.62 {
                    1
                } else {
                    carpet.kind(s, dice)
                }];
                c.set_down(of.pick(size, dice), at, s.z, dice > 0.5, |d| set(of, d));
            }
            Skin::Fern => {
                c.set_down(self.ferns.pick(size, dice), at, s.z, dice > 0.4, |d| set(&self.ferns, d));
            }
            Skin::Grass if dice < 0.75 => {
                let own = scale(carpet.own(s, skin, shore), 1.0 / (0.5 + 0.5 * carpet.below(s)));
                c.set_down(self.blades.pick(size, dice), at, s.z, false, |d| {
                    let d = set(&self.blades, d);
                    Dab { own: std::array::from_fn(|i| own[i] * d.own[i]), ..d }
                });
            }
            _ => {}
        }
    }
}

pub fn paint(m: &Moor) -> Canvas {
    let mut shores = water::shores(m.deep, &m.pools, &m.streams, 0.55, m.seed.wrapping_add(3));
    let mut h = fell::raise(&m.lay, &m.scarps, m.deep, m.seed);
    if m.sea {
        // Everything that lies low is under water.
        shores = Field { v: h.v.iter().map(|v| ((2.0 - v) * 7.0).clamp(-60.0, 60.0)).collect(), ..shores };
        h.shape(|_, _, v| v.max(0.0));
    }
    let watered = m.sea || !(m.pools.is_empty() && m.streams.is_empty());
    if watered && !m.sea {
        // Water lies level, and the land leans down to it.
        h.shape(|x, z, v| lerp(v.max(2.0), 0.0, smooth(-44.0, -1.0, shores.read(x, z))));
    }
    if m.cushion.1 > 0.0 || m.rise > 0.25 {
        // Level land would end in a straight line. Real land rises and falls where one loses sight of it.
        let (broad, small, deep) = (
            Noise::new(14, 90.0, m.seed.wrapping_add(41)),
            Noise::new(46, 60.0, m.seed.wrapping_add(42)),
            m.deep as f32,
        );
        let size = lerp(4.0, 8.0, smooth(3.0, 9.0, m.cushion.1));
        h.shape(|x, z, v| {
            v + size
                * smooth(0.72, 0.98, z / deep)
                * (1.0 + 1.3 * broad.rough(x, 0.0, 2) + 0.7 * small.rough(x, 0.0, 2)).max(0.0)
        });
    }
    let g = Ground::new(h, View { foot: FOOT, rise: m.rise }, m.relief.0, m.relief.1);
    let mut carpet = Carpet::new(&m.coat, 300.0, (m.bare, m.crag), m.tracks, g.h.deep(), m.seed);
    carpet.under = if m.cushion.1 > 5.0 {
        0.62
    } else if m.cushion.1 > 0.0 {
        0.85
    } else {
        1.0
    };
    (carpet.far, carpet.still.much) = if m.cushion.1 > 0.0 { (1.0, 0.8) } else { (0.76, 0.0) };
    if m.cushion.1 < 5.0 {
        // Cushions of a dot or two would be nothing but noise.
        (carpet.still.much, carpet.still.least) = (carpet.still.much * 1.15, 0.75);
    }
    let light = |s: &Spot| clouded(s.x, s.z, m.seed.wrapping_add(300));
    let mut c = Canvas::new();
    let b = Brush { step: 2.8, long: 4.6, wide: 1.3, tones: 8.0, seed: m.seed };
    c.ground(
        &g,
        b,
        |s| if s.steep > m.crag * 0.8 { s.fall } else { (1.0, s.fall.0 * 0.6) },
        |s| carpet.dab(s, shores.read(s.x, s.z), light(s)),
    );
    let wet = if watered { water::flood(&mut c, &g, &shores, &m.water, 5.0) } else { Vec::new() };
    crags(&mut c, &g, m, &carpet, light);
    let mut dice = Dice::new(m.seed.wrapping_add(7));
    for (x, wide, tall) in &m.tors {
        outcrop(&mut c, &g, m, (*x, *wide, *tall), &mut dice);
    }
    if m.cushion.1 > 0.0 {
        let turf = Turf::new(&m.coat, m.cushion);
        plant(
            &mut c,
            &g,
            (m.cushion.0 * 0.80, m.cushion.1 * 0.72),
            m.seed.wrapping_add(11),
            |x, z, _| shores.read(x, z) < -1.5,
            |c, s, row, near, dice| {
                let size = lerp(m.cushion.0, m.cushion.1, near) * lerp(0.7, 1.35, dice * 13.0 % 1.0);
                turf.set(c, &carpet, s, (row, shores.read(s.x, s.z), light(s)), size, dice);
            },
        );
    }
    let deep = g.h.deep();
    let mut things = strew::grow(&m.strewn, deep, &shores, m.coat.wind, m.seed);
    things.extend(strew::boulders(m.stones, m.cushion, m.coat.rock, deep, &shores, m.seed));
    strew::set(&mut c, &g, things, &shores, &wet, |s| {
        (0.48 + 0.80 * s.west * light(s), 0.48 + 0.80 * s.east * light(s))
    });
    c.mist(g.view, m.mist.0, m.mist.1, m.seed.wrapping_add(71));
    c
}

/// Bare rock, art pixel by art pixel: strokes of the brush would smear its joints.
fn crags(c: &mut Canvas, g: &Ground, m: &Moor, carpet: &Carpet, light: impl Fn(&Spot) -> f32) {
    if m.scarps.is_empty() {
        return;
    }
    let wall = Wall::new(m.seed.wrapping_add(61));
    for i in 0..W * H {
        let (x, z) = ((i % W) as f32, c.deep[i]);
        if z == f32::MAX {
            continue;
        }
        let s = g.spot(x, z);
        if s.steep > m.crag * 0.4 && carpet.skin(&s, -60.0, 0.0) == Skin::Rock {
            // A wall looks at the sky in front of it, not at the one above: it stands brighter than its slope lets on.
            let on = |v: f32| (0.80 + 0.90 * v) * lerp(0.35, 1.0, light(&s));
            c.dab[i] = wall.dab(
                x,
                g.view.foot - z * g.view.rise - (i / W) as f32,
                (m.coat.rock, mix(m.coat.green, m.coat.wood, 0.5)),
                (on(s.west), on(s.east)),
            );
        }
    }
    let mut dice = Dice::new(m.seed.wrapping_add(9));
    for e in &m.scarps {
        for k in 0..(e.long * 0.22) as i32 {
            let far = dice.roll().powf(1.4);
            let (x, z) = e.below(dice.from(-0.02, 0.92), far, m.seed);
            let size = e.high * dice.from(0.02, 0.10) * (1.1 - 0.5 * far);
            if z > 1.0 && size > 1.0 && g.h.read(x, z) > 2.5 {
                let s = g.spot(x, z);
                let on = |v: f32| (0.40 + 0.80 * v) * light(&s);
                let one = floor::rock(
                    size * dice.from(1.2, 2.0),
                    size,
                    m.coat.rock,
                    0.3,
                    m.seed.wrapping_add(4000 + k as u32),
                );
                c.place(&one, (x as i32, g.row(x, z) as i32 + 1), z, (on(s.west), on(s.east)), 0.0);
            }
        }
    }
}

/// A tor on the skyline, and the blocks that broke off it down the slope.
fn outcrop(c: &mut Canvas, g: &Ground, m: &Moor, (x, wide, tall): (f32, f32, f32), dice: &mut Dice) {
    let (z, row) = skyline(g, x);
    let on =
        |s: &Spot, v: f32| (0.35 + 0.80 * v) * lerp(0.6, 1.0, clouded(s.x, s.z, m.seed.wrapping_add(300)));
    let s = g.spot(x.rem_euclid(W as f32), z);
    let rock = wild::tor(wide, tall, m.coat.rock, m.seed.wrapping_add(x as u32));
    c.place(
        &rock,
        (x as i32, row as i32 + 2 + (tall * 0.06) as i32),
        z,
        (on(&s, s.west), on(&s, s.east)),
        0.0,
    );
    for k in 0..(wide * 0.9) as i32 {
        let far = dice.roll().powf(1.6);
        let (x, z) = (
            (x + dice.swing() * wide * (0.6 + 1.2 * far)).rem_euclid(W as f32),
            (z - far * g.h.deep() * 0.42 - 1.0).max(1.0),
        );
        let size = tall * dice.from(0.08, 0.30) * (1.0 - 0.5 * far);
        if size > 1.0 {
            let s = g.spot(x, z);
            let one = floor::rock(
                size * dice.from(1.2, 2.0),
                size,
                m.coat.rock,
                0.3,
                m.seed.wrapping_add(900 + k as u32),
            );
            c.place(&one, (x as i32, g.row(x, z) as i32 + 1), z, (on(&s, s.west), on(&s, s.east)), 0.0);
        }
    }
}
