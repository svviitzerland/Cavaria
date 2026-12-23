//! Trees, bushes and boulders strewn over open and wet land, and woods far away.

use super::W;
use super::base::{Field, Noise, Rgb, hash, lerp};
use super::brush::{Canvas, Dab};
use super::floor::{self, scale};
use super::plants::Plant;
use super::relief::{Ground, Spot, plant};
use super::tree::{Dice, Sprite};
use super::water;
use super::wild::Stock;
use std::rc::Rc;

/// Plants strewn over the land: which, how far apart at the back and in front, how tall there, and how much of the land they take (0 none
/// but for a few groves, 1 all of it).
pub struct Strewn {
    pub what: Plant,
    pub gap: (f32, f32),
    pub tall: (f32, f32),
    pub share: f32,
    /// Between which distances from the shore they stand (art pixels, below 0 on land).
    pub shore: (f32, f32),
}

/// One thing in a place of its own.
#[derive(Clone, Copy)]
pub struct Placed {
    pub what: Plant,
    pub x: f32,
    pub z: f32,
    pub tall: f32,
}

/// A thing that is ready to be set down: where, how far it is sunk into the ground, and what it looks like.
pub struct Thing {
    pub x: f32,
    pub z: f32,
    pub sunk: i32,
    pub sprite: Rc<Sprite>,
}

/// Trees that are small on the picture: a few dozen are grown once and set down many times. Those nearer by are all different.
struct Nursery {
    all: Vec<Rc<Sprite>>,
    tall: (f32, f32),
}
impl Nursery {
    const SIZES: usize = 6;
    const SHAPES: usize = 9;
    /// Taller than this, one would know a tree again.
    const LARGE: f32 = 40.0;
    fn new(s: &Strewn, wind: f32, seed: u32) -> Option<Self> {
        let tall = (s.tall.0 * 0.62, s.tall.1 * 1.15);
        let one = |k: usize| {
            let green = |n: i32| hash(k as i32, n, seed) * 2.0 - 1.0;
            s.what
                .grow(
                    lerp(tall.0, tall.1, (k / Self::SHAPES) as f32 / (Self::SIZES - 1) as f32),
                    wind,
                    (green(1), green(2)),
                    seed.wrapping_add(k as u32),
                )
                .into()
        };
        (tall.1 < Self::LARGE).then(|| Self { all: (0..Self::SIZES * Self::SHAPES).map(one).collect(), tall })
    }
    fn pick(&self, tall: f32, dice: f32) -> Rc<Sprite> {
        let size =
            ((tall - self.tall.0) / (self.tall.1 - self.tall.0) * (Self::SIZES - 1) as f32).round() as usize;
        self.all
            [size.min(Self::SIZES - 1) * Self::SHAPES + (dice * Self::SHAPES as f32) as usize % Self::SHAPES]
            .clone()
    }
}

/// Grows what is strewn over a land `deep` art pixels deep, bent by the `wind`.
pub fn grow(all: &[Strewn], deep: f32, shores: &Field, wind: f32, seed: u32) -> Vec<Thing> {
    let mut things = Vec::new();
    for (k, t) in all.iter().enumerate() {
        let salt = seed.wrapping_add(400 + 17 * k as u32);
        let grove = Noise::new(13, 90.0, salt);
        let nursery = Nursery::new(t, wind, salt.wrapping_mul(31));
        let (mut z, mut line) = (deep, 0);
        while z > 0.0 {
            let dx = lerp(t.gap.1, t.gap.0, z / deep);
            for i in 0..(W as f32 / dx) as i32 {
                let d = |k: u32| hash(i, line, salt + k);
                let (x, z) =
                    ((i as f32 + d(0)) * dx % W as f32, (z - d(1) * dx * 0.6).clamp(1.0, deep - 2.0));
                let shore = shores.read(x, z);
                if grove.rough(x, z, 2) + 0.5 * (d(2) - 0.5) + t.share < 0.42
                    || shore < t.shore.0
                    || shore > t.shore.1
                {
                    continue;
                }
                let tall = lerp(t.tall.1, t.tall.0, z / deep) * lerp(0.62, 1.15, d(3));
                let sprite = nursery.as_ref().map_or_else(
                    || {
                        t.what
                            .grow(
                                tall,
                                wind,
                                (d(4) * 2.0 - 1.0, d(5) * 2.0 - 1.0),
                                salt.wrapping_mul(31).wrapping_add((line * 700 + i) as u32),
                            )
                            .into()
                    },
                    |n| n.pick(tall, d(4)),
                );
                things.push(Thing { x, z, sunk: (tall * 0.03) as i32, sprite });
            }
            z -= dx * 0.6;
            line += 1;
        }
    }
    things
}

/// Boulders on dry ground: how many, and how large behind and in front.
pub fn boulders(many: i32, size: (f32, f32), rock: Rgb, deep: f32, shores: &Field, seed: u32) -> Vec<Thing> {
    let mut dice = Dice::new(seed.wrapping_add(8));
    let mut things = Vec::new();
    for k in 0..many {
        let (x, z) = (dice.from(0.0, W as f32), dice.from(2.0, deep - 4.0));
        let size = lerp(size.1, size.0, z / deep).max(2.0) * dice.from(0.4, 1.6);
        if shores.read(x, z) < 2.0 {
            things.push(Thing {
                x,
                z,
                sunk: 1,
                sprite: floor::rock(
                    size * dice.from(1.2, 2.0),
                    size,
                    rock,
                    0.4,
                    seed.wrapping_add(2000 + k as u32),
                )
                .into(),
            });
        }
    }
    things
}

/// Sets things down from the back to the front. Where water lies before them they stand on their heads in it.
pub fn set(
    c: &mut Canvas,
    g: &Ground,
    mut things: Vec<Thing>,
    shores: &Field,
    wet: &[bool],
    on: impl Fn(&Spot) -> (f32, f32),
) {
    things.sort_by(|a, b| b.z.total_cmp(&a.z));
    for t in &things {
        let at = (t.x as i32, g.row(t.x, t.z) as i32 + t.sunk);
        if !wet.is_empty() && shores.read(t.x, (t.z - 30.0).max(0.0)) > -30.0 {
            water::mirror(c, wet, &t.sprite, at, t.z, 0.62);
        }
        c.place(&t.sprite, at, t.z, on(&g.spot(t.x, t.z)), 0.0);
    }
}

/// Woods so far away that one tree looks like the next.
pub struct Woods {
    pub what: Plant,
    pub tall: (f32, f32),
    /// How much of the dry land they cover, 0 to 1.
    pub share: f32,
}
impl Woods {
    /// None stand higher than `bare`.
    pub fn paint(
        &self,
        c: &mut Canvas,
        g: &Ground,
        shores: &Field,
        bare: f32,
        light: impl Fn(&Spot) -> f32,
        seed: u32,
    ) {
        let (small, large) = (self.tall.0 * 0.7, self.tall.1 * 1.2);
        let trees = Stock::new(small, large, 7, |tall, k| {
            self.what.grow(
                tall,
                0.0,
                (hash(k as i32, 1, seed) - 0.5, hash(k as i32, 2, seed) - 0.5),
                seed.wrapping_add(k),
            )
        });
        let (grove, kind) = (Noise::new(11, 80.0, seed), Noise::new(29, 40.0, seed + 1));
        plant(
            c,
            g,
            (self.tall.0 * 0.44, self.tall.1 * 0.44),
            seed.wrapping_add(2),
            |x, z, _| {
                shores.read(x, z) < -3.0
                    && grove.rough(x, z, 3) < lerp(-0.5, 0.5, self.share).min((bare - g.h.read(x, z)) / 40.0)
            },
            |c, s, row, near, dice| {
                let size = lerp(self.tall.0, self.tall.1, near) * lerp(0.7, 1.2, dice * 13.0 % 1.0);
                let tone = lerp(
                    0.80,
                    1.16,
                    (0.5 + 0.7 * kind.rough(s.x, s.z, 2) + 0.4 * (dice * 7.0 % 1.0 - 0.5)).clamp(0.0, 1.0),
                );
                let on = |v: f32| (0.36 + 0.92 * v) * light(s);
                let (w, e) = (on(s.west), on(s.east));
                c.set_down(trees.pick(size, dice), (s.x as i32, row), s.z, dice > 0.5, |d| Dab {
                    own: scale(d.own, tone),
                    west: d.west * w,
                    east: d.east * e,
                    ..d
                });
            },
        );
    }
}
