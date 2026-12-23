//! The middle ground of the high peaks: old snow over humps of rock and rubble, a cold lake, a few crags and trees, or a sea of
//! clouds with nothing but the highest rocks standing out of it.

use super::W;
use super::base::{Field, Noise, Rgb, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::crag::{Build, crag};
use super::relief::{Ground, Hill, Spot, View, apart, hills, pools};
use super::tree::{self, Dice, Leaf, Sprite};
use super::vale::Lake;
use std::f32::consts::TAU;

/// A crag that stands out of the ground: where, how far back, how wide and how high.
#[derive(Clone, Copy)]
pub struct Rock {
    pub x: f32,
    pub z: f32,
    pub wide: f32,
    pub tall: f32,
}
/// A tree at the edge of what trees can bear.
#[derive(Clone, Copy)]
pub struct Old {
    pub x: f32,
    pub z: f32,
    pub tall: f32,
    /// A dead one, bleached by the sun.
    pub dead: bool,
}
impl Old {
    /// The wind has bent it to the side it blows to.
    pub fn sprite(&self, wind: f32, seed: u32) -> Sprite {
        let s = seed.wrapping_add((self.x * 3.0) as u32);
        let tree = if self.dead {
            tree::grow(&tree::DEAD, None, self.tall, s)
        } else {
            tree::grow(&tree::ARVE, Some(&NEEDLES.own(0.5 - (s % 5) as f32 * 0.25, 0.3)), self.tall, s)
        };
        tree.blown(wind * self.tall * (0.22 + 0.05 * (s % 4) as f32)).shaken()
    }
}
/// Dark needles, blue against the snow.
pub const NEEDLES: Leaf = Leaf {
    deep: rgb(38, 56, 50),
    own: rgb(60, 82, 66),
    young: rgb(96, 112, 78),
    wide: 3.0,
    tall: 2.0,
    ragged: 0.6,
    turn: 0.0,
};

pub struct Firn {
    pub hills: Vec<Hill>,
    pub deep: usize,
    pub rise: f32,
    pub unrest: f32,
    /// How high its bands of rock are.
    pub step: f32,
    pub rocks: Vec<Rock>,
    pub trees: Vec<Old>,
    pub water: Vec<Lake>,
    /// Clouds fill the land up to this height.
    pub clouds: Option<f32>,
    pub build: Build,
    /// How much of the ground lies under snow.
    pub snow: f32,
    /// Which way the wind blows most, and how hard.
    pub wind: f32,
    pub mist: (f32, f32),
    pub seed: u32,
}

/// Ground between the crags: snow where it is gentle, rock where it is steep, rubble in between.
pub struct Floor {
    build: Build,
    ragged: Noise,
    grain: Noise,
    drift: Noise,
    /// What is steeper than this stands bare.
    hold: f32,
    seed: u32,
}
impl Floor {
    pub fn new(g: &Ground, build: Build, snow: f32, seed: u32) -> Self {
        let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, seed.wrapping_add(k));
        let mut f = Self {
            build,
            ragged: n(40, 44.0, 201),
            grain: n(230, 7.0, 202),
            drift: n(70, 5.0, 203),
            hold: 0.0,
            seed,
        };
        // The same share of it is white whatever the dice made of the land.
        let mut all: Vec<f32> = Vec::new();
        for z in (2..g.h.d - 2).step_by(4) {
            all.extend(
                (0..g.h.w).step_by(8).map(|x| f.bare(&g.spot(x as f32 * g.h.cell, z as f32 * g.h.cell))),
            );
        }
        all.sort_by(f32::total_cmp);
        f.hold = all.get((all.len() as f32 * snow) as usize).copied().unwrap_or(9.0);
        f
    }
    fn bare(&self, s: &Spot) -> f32 {
        s.steep * 0.9 + 1.1 * s.open + 0.30 * self.ragged.rough(s.x, s.z, 3)
    }
    /// More than 0 where the wind has swept the snow away.
    pub fn swept(&self, s: &Spot) -> f32 {
        self.bare(s) - self.hold
    }
    /// `left` is what crags and trees leave of the light from the west and from the east.
    pub fn paint(&self, s: &Spot, left: (f32, f32)) -> Dab {
        let fine = self.grain.rough(s.x, s.z + s.high, 2);
        let bare = self.bare(s) + 0.16 * fine - self.hold;
        let cloud = lerp(0.80, 1.06, pools(s.x, s.z, self.seed.wrapping_add(300)));
        let on = |own: Rgb, gain: f32, rough: f32, snow: f32| {
            let f = |v: f32, left: f32| {
                ((0.50 + (v - 0.50) * gain + rough * fine) * cloud * left).clamp(0.0, 1.0)
            };
            Dab { own, west: f(s.west, left.0), east: f(s.east, left.1), snow, leaf: 0.0 }
        };
        let [dark, pale] = self.build.own;
        if bare < 0.0 {
            // The wind draws long low ripples into the snow.
            let ripple = 0.07 * smooth(0.10, 0.40, self.drift.rough(s.x, s.z, 2));
            let d = on(rgb(206, 212, 222), 0.95, 0.03, 1.0);
            return Dab { west: (d.west + ripple).min(1.0), east: (d.east + ripple).min(1.0), ..d };
        }
        if s.steep < 0.75 {
            // Rubble: gravel in patches, no single stones.
            let own = mix(dark, pale, (0.42 + 0.9 * fine).clamp(0.0, 1.0));
            return on(own, 1.0, 0.22, 0.30 + 0.12 * smooth(0.12, 0.0, bare));
        }
        let own = mix(
            dark,
            pale,
            (0.35 + 0.55 * self.ragged.at(s.x * 3.0, s.high * 2.0) + 0.5 * fine).clamp(0.0, 1.0),
        );
        on(own, 1.25, 0.20, 0.25)
    }
}

/// Bands of rock that step out of a slope, one behind the other, here high and there lost in the snow.
pub struct Bands {
    deep: f32,
    high: f32,
    fold: Noise,
    lost: Noise,
}
impl Bands {
    const MANY: i32 = 5;
    pub const fn new(deep: f32, high: f32, seed: u32) -> Self {
        Self {
            deep,
            high,
            fold: Noise::new(8, 70.0, seed.wrapping_add(504)),
            lost: Noise::new(8, 50.0, seed.wrapping_add(506)),
        }
    }
    /// How much higher the ground is for the bands around a place: upright in front, gentle behind, so that they never add up.
    pub fn at(&self, x: f32, z: f32) -> f32 {
        let one = |k: i32| {
            let row = k as f32 * 83.0;
            let at = self.deep * ((k as f32 + 0.6) / Self::MANY as f32 + 0.20 * self.fold.rough(x, row, 3));
            self.high
                * smooth(0.02, 0.52, self.lost.rough(x, row, 3))
                * smooth(at - 2.0, at + 5.0, z)
                * smooth(at + self.high * 6.0, at + 6.0, z)
        };
        (0..Self::MANY).map(one).fold(0.0, f32::max)
    }
}

/// Rubble lies wherever the ground is bare, many small stones and a few large ones.
pub fn rubble(
    g: &Ground,
    floor: &Floor,
    many: i32,
    wide: (f32, f32),
    seed: u32,
    mut put: impl FnMut(&Sprite, f32, f32),
) {
    let mut dice = Dice::new(seed.wrapping_add(123));
    for k in 0..many {
        let (x, z) = (dice.from(0.0, W as f32), dice.from(1.0, g.h.deep() - 4.0));
        let bare = floor.swept(&g.spot(x, z));
        if bare > -0.03 {
            let near = 1.0 - 0.4 * z / g.h.deep();
            let size =
                lerp(wide.0, wide.1, dice.roll().powi(3)) * near * lerp(0.6, 1.0, smooth(-0.03, 0.12, bare));
            let own = mix(floor.build.own[0], floor.build.own[1], dice.from(0.2, 0.8));
            put(&super::floor::rock(size, size * dice.from(0.45, 0.80), own, 0.08, k as u32).shaken(), x, z);
        }
    }
}

/// Billows of a sea of clouds seen from above, small at its far end and large in front.
fn billows(deep: f32, seed: u32) -> impl Fn(f32, f32) -> f32 {
    let mut dice = Dice::new(seed.wrapping_add(61));
    let mut all: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut z = 0.0;
    while z < deep {
        let size = lerp(64.0, 20.0, (z / deep).powf(0.7));
        let mut x = 0.0;
        while x < W as f32 {
            let r = size * dice.from(0.6, 1.35);
            all.push((x + dice.swing() * 10.0, z + dice.swing() * size * 0.4, r, r * dice.from(0.26, 0.56)));
            x += r * dice.from(0.7, 1.4);
        }
        z += size * 0.42;
    }
    let puff = Noise::new(64, 24.0, seed.wrapping_add(62));
    move |x, z| {
        let (x, z) =
            ((x + 9.0 * puff.rough(x, z, 2)).rem_euclid(W as f32), z + 5.0 * puff.rough(x + 500.0, z, 2));
        let one = |&(cx, cz, r, high): &(f32, f32, f32, f32)| {
            let (dx, dz) = (apart(cx, x) / r, (z - cz) / (r * 0.8));
            high * (1.0 - dx * dx - dz * dz).max(0.0).sqrt()
        };
        all.iter().filter(|b| (b.1 - z).abs() < b.2).map(one).fold(0.0, f32::max) + 3.0 * puff.rough(x, z, 3)
    }
}

/// A cloud seen from above: white where the light falls on it, blue in the hollows between its billows.
fn cloud(s: &Spot, seed: u32) -> Dab {
    let dim = lerp(0.90, 1.04, pools(s.x, s.z, seed.wrapping_add(310)));
    // Where it rolls down in front is no hollow.
    let open = s.open.min(0.0) * smooth(0.0, 64.0, s.z);
    let f = |v: f32| ((0.58 + (v - 0.5) * 1.05 + 0.6 * open) * dim).clamp(0.0, 1.0);
    Dab {
        own: mix(rgb(198, 207, 222), rgb(170, 188, 214), smooth(0.05, -0.25, open)),
        west: f(s.west),
        east: f(s.east),
        snow: 0.0,
        leaf: 0.0,
    }
}

pub fn paint(m: &Firn) -> Canvas {
    let mut h = hills(&m.hills, m.deep, m.unrest, m.seed);
    let water = |x: f32, z: f32| m.water.iter().map(|l| l.over(x, z)).fold(-1.0, f32::max);
    if !m.water.is_empty() {
        h.shape(|x, z, high| lerp(high, 1.0, smooth(-0.35, 0.0, water(x, z))));
    }
    let bands = Bands::new(m.deep as f32, m.step, m.seed);
    // Snow lies in a bank against every crag.
    h.shape(|x, z, v| {
        v + bands.at(x, z) + m.rocks.iter().map(|r| r.tall * 0.12 * bump(r, x, z)).fold(0.0, f32::max)
    });
    let sea = m.clouds.map(|level| {
        let puff = billows(m.deep as f32, m.seed);
        // It rolls down towards us, or its front would stand there like a wall.
        Field::new(4, m.deep, |x, z| level * smooth(0.0, 58.0, z) + puff(x, z) * smooth(0.0, 26.0, z)).finer()
    });
    let under = |x: f32, z: f32, high: f32| sea.as_ref().map_or(-1.0, |sea| sea.read(x, z) - high);
    let land = h.clone();
    if sea.is_some() {
        h.shape(|x, z, v| v + under(x, z, v).max(0.0));
    }
    let g = Ground::new(h, View { foot: super::FOOT, rise: m.rise }, 1.5, 24.0);
    let floor = Floor::new(&g, m.build, m.snow, m.seed);
    let shade = shade(&m.rocks, &m.trees, m.deep);
    let mut c = Canvas::new();
    let b = Brush { step: 2.8, long: 5.0, wide: 1.3, tones: 8.0, seed: m.seed };
    c.ground(
        &g,
        b,
        |s| (1.0, s.fall.0 * 0.5),
        |s| {
            if let Some(l) = m.water.iter().find(|l| l.over(s.x, s.z) > 0.0) {
                return tarn(l, s);
            }
            if under(s.x, s.z, land.read(s.x, s.z)) > 0.0 {
                cloud(s, m.seed)
            } else {
                floor.paint(s, (shade.0.read(s.x, s.z), shade.1.read(s.x, s.z)))
            }
        },
    );
    if m.clouds.is_none() {
        rubble(&g, &floor, 700, (2.5, 13.0), m.seed, |s, x, z| {
            c.place(s, (x as i32, g.row(x, z) as i32), z, (1.0, 1.0), 0.0);
        });
    }
    // What stands in the clouds has its foot down there.
    let row = |x: f32, z: f32| super::FOOT - z * m.rise - land.read(x.rem_euclid(W as f32), z);
    for r in &m.rocks {
        c.place(
            &crag(r.wide, r.tall, &m.build, m.seed.wrapping_add(r.x as u32)),
            (r.x as i32, footing(r, row) as i32),
            r.z,
            (1.0, 1.0),
            0.0,
        );
    }
    for t in &m.trees {
        c.place(&t.sprite(m.wind, m.seed), (t.x as i32, row(t.x, t.z) as i32), t.z, (1.0, 1.0), 0.0);
    }
    c.mist(g.view, m.mist.0, m.mist.1, m.seed.wrapping_add(71));
    c
}
/// The row on which a crag stands: the ground may fall away beside it, and none of it may hang in the air.
pub fn footing(r: &Rock, row: impl Fn(f32, f32) -> f32) -> f32 {
    [-0.36, 0.0, 0.36]
        .into_iter()
        .map(|k| row((r.x + k * r.wide).rem_euclid(W as f32), r.z))
        .fold(0.0, f32::max)
}
/// 1 at the foot of a crag, 0 away from it.
pub fn bump(r: &Rock, x: f32, z: f32) -> f32 {
    let (dx, dz) = (apart(r.x, x) / (r.wide * 0.75), (z - r.z) / (r.wide * 0.55));
    (1.0 - dx * dx - dz * dz).max(0.0)
}

/// Still, cold water: dark in its depth, ice along its shore.
pub fn tarn(l: &Lake, s: &Spot) -> Dab {
    const RIPPLE: Noise = Noise::new(36, 3.0, 92);
    let in_it = l.over(s.x, s.z) + 0.05 * RIPPLE.cells(90).at(s.x, s.z);
    let own = mix(rgb(118, 158, 176), rgb(60, 98, 126), smooth(0.05, 0.50, in_it));
    let own = mix(own, rgb(150, 182, 200), 0.6 * smooth(0.20, 0.42, RIPPLE.rough(s.x, s.z, 2)));
    let ice = smooth(0.12, 0.05, in_it);
    let light = 0.60 + 0.08 * RIPPLE.at(s.x, s.z);
    Dab { own: mix(own, rgb(196, 210, 220), ice), west: light, east: light, snow: 0.0, leaf: 0.0 }
}

/// How much light from the west and from the east is left on the snow beside crags and trees.
pub fn shade(rocks: &[Rock], trees: &[Old], deep: usize) -> (Field, Field) {
    let one = |east: bool| {
        let side = if east { -1.0 } else { 1.0 };
        Field::new(4, deep, |x, z| {
            let mut left = 1.0f32;
            let mut cast = |at: (f32, f32), wide: f32, long: f32, dark: f32| {
                let (dx, dz) = (apart(at.0, x) * side, z - at.1);
                if dx > -wide && dx < long + wide && dz.abs() < long + wide {
                    // It begins under the thing and runs away from the light, a little to the back.
                    let along = (dx / long.max(1.0)).clamp(0.0, 1.0);
                    let half = wide * lerp(1.0, 0.45, along);
                    let off = ((dx - long * along) / half).powi(2)
                        + ((dz - long * 0.35 * along) / (half * 0.7)).powi(2);
                    left = left.min(1.0 - dark * smooth(1.25, 0.55, off));
                }
            };
            for r in rocks {
                cast((r.x, r.z), r.wide * 0.52, r.tall * 0.75, 0.55);
            }
            for t in trees.iter().filter(|t| !t.dead) {
                cast((t.x, t.z), t.tall * 0.20, t.tall * 0.55, 0.42);
            }
            left
        })
    };
    (one(false), one(true))
}

/// Which way a wreath of dwarf pines grows round its middle.
pub fn wreath(dice: &mut Dice, wide: f32) -> (f32, f32) {
    let (a, far) = (dice.from(0.0, TAU), dice.roll().sqrt() * wide);
    (a.cos() * far, a.sin() * far * 0.45)
}
