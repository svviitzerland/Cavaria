//! The nearest strip of the high peaks: a shoulder of rock and old snow right behind the play field, with crags, creeping
//! pines and a few trees that the wind has bent. Here and there it breaks off, and one looks down past it.

use super::W;
use super::base::{Field, Noise, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::crag::{Build, crag};
use super::firn::{Bands, Floor, NEEDLES, Old, Rock, bump, footing, rubble, shade, tarn, wreath};
use super::floor::{rock, tuft};
use super::relief::{Ground, Spot, View, apart};
use super::tree::{self, Dice, Sprite};
use super::vale::Lake;

/// How far down the slope the shoulder reaches: ground from front to back, in art pixels.
const SLOPE: usize = 280;

/// A place where the shoulder breaks off: its middle, half its width, how far it falls.
pub struct Gap(pub f32, pub f32, pub f32);
impl Gap {
    /// The ground is gone behind this depth.
    const FROM: f32 = 204.0;
    /// Nothing can stand where the ground is gone.
    pub fn takes(&self, x: f32, z: f32) -> bool {
        z > Self::FROM - 8.0 && apart(self.0, x).abs() < self.1 * 1.25
    }
}

pub struct Brink {
    pub rocks: Vec<Rock>,
    pub trees: Vec<Old>,
    /// Beds of creeping pine: middle, depth, half the width.
    pub creepers: Vec<(f32, f32, f32)>,
    pub gaps: Vec<Gap>,
    pub water: Vec<Lake>,
    pub build: Build,
    pub snow: f32,
    pub wind: f32,
    pub seed: u32,
}
impl Brink {
    fn noise(&self, across: i32, tall: f32, k: u32) -> Noise {
        Noise::new(across, tall, self.seed.wrapping_add(k))
    }
    /// The lay of the shoulder: humps and hollows, higher at its back, and gone where it breaks off.
    fn land(&self) -> Field {
        let (roll, small) = (self.noise(13, 90.0, 501), self.noise(40, 38.0, 502));
        let bands = Bands::new(SLOPE as f32, 21.0, self.seed);
        let crest = self.noise(15, 400.0, 503);
        let torn = self.noise(22, 400.0, 505);
        Field::new(4, SLOPE, |x, z| {
            let back = smooth(170.0, 268.0, z);
            let mut h = 34.0 * back
                + 14.0 * roll.rough(x, z, 2)
                + 4.0 * small.rough(x, z, 2)
                + bands.at(x, z)
                + 20.0 * back * crest.rough(x, 0.0, 2);
            for Gap(at, half, deep) in &self.gaps {
                let off = apart(*at, x).abs() / half + 0.24 * torn.rough(x, 0.0, 2);
                h -= deep * smooth(1.1, 0.5, off) * smooth(Gap::FROM, 264.0, z);
            }
            h + self.rocks.iter().map(|r| r.tall * 0.10 * bump(r, x, z)).fold(0.0, f32::max)
        })
    }
}

pub fn paint(e: &Brink) -> Canvas {
    let mut h = e.land();
    let water = |x: f32, z: f32| e.water.iter().map(|l| l.over(x, z)).fold(-1.0, f32::max);
    if let Some(l) = e.water.first() {
        // Every tarn lies level in its hollow.
        let level = h.read(l.x.rem_euclid(W as f32), l.z) - 5.0;
        h.shape(|x, z, v| lerp(v, level, smooth(-0.40, 0.0, water(x, z))));
    }
    let g = Ground::new(h.finer(), View { foot: super::FOOT, rise: 0.52 }, 1.5, 22.0);
    let floor = Floor::new(&g, e.build, e.snow, e.seed);
    let shade = shade(&e.rocks, &e.trees, SLOPE);
    let ground = |s: &Spot| match e.water.iter().find(|l| l.over(s.x, s.z) > 0.0) {
        Some(l) => tarn(l, s),
        None => floor.paint(s, (shade.0.read(s.x, s.z), shade.1.read(s.x, s.z))),
    };
    let mut c = Canvas::new();
    let b = Brush { step: 2.5, long: 3.8, wide: 1.2, tones: 8.0, seed: e.seed };
    c.ground(&g, b, |s| (1.0, s.fall.0 * 0.3), ground);
    let put = |c: &mut Canvas, s: &Sprite, x: f32, z: f32| {
        let (x, z) = (x.rem_euclid(W as f32), z.clamp(0.0, SLOPE as f32 - 4.0));
        c.place(s, (x as i32, g.row(x, z) as i32), z, (1.0, 1.0), 0.0);
    };
    rubble(&g, &floor, 1500, (3.0, 24.0), e.seed, |s, x, z| {
        if water(x, z) < -0.1 {
            put(&mut c, s, x, z);
        }
    });
    for r in &e.rocks {
        let row = footing(r, |x, z| g.row(x, z));
        c.place(
            &crag(r.wide, r.tall, &e.build, e.seed.wrapping_add(r.x as u32 * 3)),
            (r.x as i32, row as i32),
            r.z,
            (1.0, 1.0),
            0.0,
        );
    }
    for t in e.trees.iter().filter(|t| water(t.x.rem_euclid(W as f32), t.z) < -0.15) {
        put(&mut c, &t.sprite(e.wind, e.seed), t.x, t.z);
    }
    small(e, &g, &floor, |s, x, z| put(&mut c, s, x, z), ground);
    c
}

/// What lies and creeps between the crags: boulders, dwarf pines, tufts of old grass that look out of the snow.
fn small(
    e: &Brink,
    g: &Ground,
    floor: &Floor,
    mut put: impl FnMut(&Sprite, f32, f32),
    ground: impl Fn(&Spot) -> Dab,
) {
    let mut dice = Dice::new(e.seed.wrapping_add(99));
    let water =
        |x: f32, z: f32| e.water.iter().map(|l| l.over(x.rem_euclid(W as f32), z)).fold(-1.0, f32::max);
    let own = mix(e.build.own[0], e.build.own[1], 0.55);
    // Boulders have rolled down from the crags, large ones near them and small ones further on.
    for r in &e.rocks {
        for k in 0..(r.wide / 11.0) as i32 {
            let (x, z) = (r.x + dice.swing() * r.wide * 1.1, r.z - dice.from(2.0, 60.0));
            let wide = lerp(4.0, r.wide * 0.30, dice.roll().powi(2));
            if z > 2.0 && water(x, z) < -0.1 {
                put(
                    &rock(wide, wide * dice.from(0.5, 0.8), own, 0.10, r.x as u32 + k as u32 * 7).shaken(),
                    x,
                    z,
                );
            }
        }
    }
    for (k, (x, z, wide)) in e.creepers.iter().enumerate() {
        for j in 0..=(wide / 8.0) as i32 {
            let (dx, dz) = wreath(&mut dice, *wide);
            let (x, z) = (x + dx, z + dz);
            if water(x, z) < -0.1 {
                let green = NEEDLES.own(dice.from(-0.2, 0.7), dice.from(-0.2, 0.6));
                let s = tree::grow(
                    &tree::CREEPER,
                    Some(&green),
                    dice.from(9.0, 17.0),
                    e.seed.wrapping_add(k as u32 * 50 + j as u32),
                );
                put(&s.blown(e.wind * 5.0).shaken(), x, z);
            }
        }
    }
    // Old grass looks out of the snow where the wind has swept it thin.
    for k in 0..900 {
        let (x, z) = (dice.from(0.0, W as f32), dice.from(2.0, 272.0));
        let s = g.spot(x, z);
        if !(-0.10..0.10).contains(&floor.swept(&s)) || s.steep > 0.8 || water(x, z) > -0.12 {
            continue;
        }
        let straw =
            Dab { own: mix(rgb(138, 128, 96), rgb(112, 108, 82), dice.roll()), snow: 0.30, ..ground(&s) };
        put(&tuft(straw, dice.from(5.0, 11.0), dice.from(2.5, 5.0), k), x, z);
    }
}
