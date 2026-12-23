//! The nearest strip of the heath: the slope right behind the play field at eye level, with cushions of heather, boulders, a tor,
//! wind-bent trees and dark pools, and what one sees of it from a tower or over a valley.

use super::base::{Field, Noise, lerp, smooth};
use super::brush::{Brush, Canvas};
use super::floor;
use super::moor::{Carpet, Coat, Turf, clouded};
use super::plants::Plant;
use super::relief::{Ground, Spot, View, apart, plant};
use super::tree::{Dice, Sprite};
use super::water::{self, Pool, Water};
use super::wild;
use super::{FOOT, W};

/// Things that stand together on the edge of the slope: which, where, how many over what width, how tall.
pub struct Stand {
    pub what: Plant,
    pub x: f32,
    pub wide: f32,
    pub many: i32,
    pub tall: (f32, f32),
}

pub struct Verge {
    /// How high its far end stands over its foot, and how much that rises and falls from west to east.
    pub crest: (f32, f32),
    pub stands: Vec<Stand>,
    /// Tors and boulders: where, how wide, how tall.
    pub tors: Vec<(f32, f32, f32)>,
    pub stones: Vec<(f32, f32)>,
    pub pools: Vec<Pool>,
    pub tracks: i32,
    /// Bushes strewn down the slope: which, and how many.
    pub bushes: Vec<(Plant, i32, (f32, f32))>,
    pub coat: Coat,
    pub seed: u32,
}

/// How far down the slope the land reaches, from front to back in art pixels.
const SLOPE: usize = 280;

/// Something that stands on the slope, with its place and half its width.
struct Thing {
    x: f32,
    z: f32,
    half: f32,
    sunk: i32,
    sprite: Sprite,
}

pub fn paint(v: &Verge) -> Canvas {
    let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, v.seed.wrapping_add(k));
    let (roll, small, crest) = (n(13, 90.0, 501), n(44, 34.0, 502), n(15, 400.0, 503));
    let shores = water::shores(SLOPE, &v.pools, &[], 0.55, v.seed.wrapping_add(4));
    let h = Field::new(4, SLOPE, |x, z| {
        let back = smooth(176.0, 268.0, z);
        let land = v.crest.0 * back
            + 9.0 * roll.rough(x, z, 2)
            + 2.6 * small.at(x, z)
            + v.crest.1 * back * crest.rough(x, 0.0, 2);
        // Around a pool the land lies level.
        let level = v
            .pools
            .iter()
            .find(|p| apart(p.x, x).abs() < p.wide * 1.7 && (p.z - z).abs() < p.deep * 2.2)
            .map(|p| v.crest.0 * smooth(176.0, 268.0, p.z));
        level.map_or(land, |l| lerp(land, l, smooth(-30.0, -4.0, shores.read(x, z))))
            - 1.5 * smooth(-3.0, 0.0, shores.read(x, z))
    });
    let g = Ground::new(h.finer(), View { foot: FOOT, rise: 0.52 }, 1.6, 22.0);
    let things = things(v);
    let shade = shade(&things);
    let mut carpet = Carpet::new(&v.coat, 420.0, (900.0, 9.0), v.tracks, g.h.deep(), v.seed);
    (carpet.under, carpet.still.much) = (0.55, 1.0);
    let light =
        |s: &Spot| lerp(0.55, 1.0, clouded(s.x, s.z, v.seed.wrapping_add(300))) * shade.read(s.x, s.z);
    let mut c = Canvas::new();
    let b = Brush { step: 2.6, long: 3.6, wide: 1.2, tones: 8.0, seed: v.seed };
    c.ground(&g, b, |s| (1.0, s.fall.0 * 0.3), |s| carpet.dab(s, shores.read(s.x, s.z), light(s)));
    let wet = water::flood(&mut c, &g, &shores, &Water::PEAT, 9.0);
    for t in &things {
        let at = (t.x as i32, g.row(t.x, t.z) as i32 + t.sunk);
        if shores.read(t.x, (t.z - 40.0).max(0.0)) > -20.0 {
            water::mirror(&mut c, &wet, &t.sprite, at, t.z, 0.65);
        }
        let s = g.spot(t.x, t.z);
        let on = |l: f32| 0.55 + 0.50 * l * light(&s);
        c.place(&t.sprite, at, t.z, (on(s.west), on(s.east)), 0.0);
    }
    // The heather closes over the feet of everything.
    let turf = Turf::new(&v.coat, (11.0, 34.0));
    plant(
        &mut c,
        &g,
        (7.0, 18.0),
        v.seed.wrapping_add(11),
        |x, z, _| shores.read(x, z) < -2.0,
        |c, s, row, near, dice| {
            let size = lerp(12.0, 30.0, near) * lerp(0.62, 1.2, dice * 13.0 % 1.0);
            turf.set(c, &carpet, s, (row + 1, shores.read(s.x, s.z), light(s)), size, dice);
        },
    );
    c
}

/// Everything that stands on the slope, from the back to the front.
fn things(v: &Verge) -> Vec<Thing> {
    let mut dice = Dice::new(v.seed.wrapping_add(77));
    let deep = SLOPE as f32;
    let mut all = Vec::new();
    for (i, s) in v.stands.iter().enumerate() {
        for k in 0..s.many {
            let at = if s.many == 1 { 0.0 } else { (k as f32 + dice.from(0.1, 0.9)) / s.many as f32 - 0.5 };
            let tall = dice.from(s.tall.0, s.tall.1);
            let green = (dice.from(-1.0, 1.0), dice.from(-1.0, 1.0));
            let sprite = s.what.grow(tall, v.coat.wind, green, v.seed.wrapping_add(i as u32 * 40 + k as u32));
            all.push(Thing {
                x: (s.x + at * s.wide).rem_euclid(W as f32),
                z: deep - dice.from(8.0, 30.0),
                half: s.what.wide(tall),
                sunk: 1,
                sprite,
            });
        }
    }
    for (what, many, tall) in &v.bushes {
        for k in 0..*many {
            let (x, z) = ((k as f32 + dice.roll()) / *many as f32 * W as f32, dice.from(30.0, 230.0));
            let tall = dice.from(tall.0, tall.1);
            let green = (dice.from(-1.0, 1.0), dice.from(-1.0, 1.0));
            let clear = v
                .pools
                .iter()
                .all(|p| (apart(p.x, x) / p.wide / 1.5).powi(2) + ((z - p.z) / p.deep / 1.6).powi(2) > 1.0);
            if dice.roll() < 0.7 && clear {
                all.push(Thing {
                    x,
                    z,
                    half: what.wide(tall),
                    sunk: 1,
                    sprite: what.grow(tall, v.coat.wind, green, v.seed.wrapping_add(3000 + k as u32)),
                });
            }
        }
    }
    for (x, wide, tall) in &v.tors {
        let x = x.rem_euclid(W as f32);
        all.push(Thing {
            x,
            z: deep - 26.0,
            half: wide * 0.55,
            sunk: 5,
            sprite: wild::tor(*wide, *tall, v.coat.rock, v.seed.wrapping_add(x as u32)),
        });
        for k in 0..9 {
            // Blocks that broke off it lie around, the larger ones close by.
            let (far, size) = (dice.from(0.45, 1.3), tall * dice.from(0.12, 0.34));
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let one = floor::rock(
                size * dice.from(1.3, 2.0),
                size,
                v.coat.rock,
                0.4,
                v.seed.wrapping_add(700 + k + x as u32),
            );
            all.push(Thing {
                x: (x + side * far * wide).rem_euclid(W as f32),
                z: deep - dice.from(14.0, 80.0),
                half: size,
                sunk: 3,
                sprite: one,
            });
        }
    }
    for (x, wide) in &v.stones {
        for (dx, share, back) in
            [(0.0, 1.0, 20.0), (0.70, 0.50, 26.0), (-0.62, 0.36, 40.0), (1.05, 0.24, 30.0)]
        {
            let size = wide * share;
            let one = floor::rock(
                size,
                size * dice.from(0.42, 0.62),
                v.coat.rock,
                0.42,
                v.seed.wrapping_add((x + dx * 90.0) as u32),
            );
            all.push(Thing {
                x: (x + dx * wide).rem_euclid(W as f32),
                z: deep - back,
                half: size * 0.5,
                sunk: 2,
                sprite: one,
            });
        }
    }
    all.sort_by(|a, b| b.z.total_cmp(&a.z));
    all
}

/// How much light is left on the ground beside the things that stand on it.
fn shade(all: &[Thing]) -> Field {
    Field::new(8, SLOPE, |x, z| {
        all.iter().fold(1.0, |left, t| {
            let (u, v) = (apart(t.x, x) / (t.half * 1.25 + 3.0), (z - t.z) / (t.half * 0.9 + 3.0));
            left * lerp(0.52, 1.0, smooth(0.25, 1.0, u * u + v * v))
        })
    })
}
