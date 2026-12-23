//! The two middle strips: hills and slopes with woods, meadows and a lake.

use super::W;
use super::base::{Noise, hash, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::relief::{Ground, Hill, Spot, View, apart, hills, plant, pools};
use super::woods::{Mix, Tint, Tree};

/// A stretch of country with woods and meadows, seen from across a valley.
pub struct Vale {
    pub hills: Vec<Hill>,
    pub lakes: Vec<Lake>,
    pub deep: usize,
    pub rise: f32,
    pub unrest: f32,
    /// How tall trees are at the back and in front, and how much of the land they leave open.
    pub trees: (f32, f32),
    pub open: f32,
    pub kinds: Mix,
    pub tint: Tint,
    pub mist: (f32, f32),
    pub seed: u32,
}

/// Still water in a hollow: its middle, and how far it reaches.
pub struct Lake {
    pub x: f32,
    pub z: f32,
    pub wide: f32,
    pub deep: f32,
}
impl Lake {
    /// 0 on the shore, more on the water, less on land.
    pub fn over(&self, x: f32, z: f32) -> f32 {
        const SHORE: Noise = Noise::new(22, 26.0, 91);
        let (u, v) = (apart(self.x, x) / self.wide, (z - self.z) / self.deep);
        1.0 - u * u - v * v + 0.7 * SHORE.rough(x, z, 2)
    }
    /// It mirrors the sky, and along the far shore the wood behind it, which wears what the land wears and turns with the year.
    fn water(&self, s: &Spot, tint: Tint) -> Dab {
        const RIPPLE: Noise = Noise::new(36, 3.0, 92);
        let reach = 15.0 + 9.0 * RIPPLE.at(s.x * 3.0, 1.0) + 3.0 * RIPPLE.at(s.x, s.z);
        let wood = 0.85 * smooth(0.30, -0.02, self.over(s.x, s.z + reach));
        let own = mix(rgb(156, 180, 196), tint.on(rgb(52, 72, 58)), wood);
        let light = 0.66 + 0.10 * RIPPLE.at(s.x, s.z);
        Dab { own, west: light, east: light, snow: 0.9 * wood, leaf: 0.8 * wood }
    }
}

pub fn paint(v: &Vale) -> Canvas {
    let mut h = hills(&v.hills, v.deep, v.unrest, v.seed);
    let water = |x: f32, z: f32| v.lakes.iter().map(|l| l.over(x, z)).fold(-1.0, f32::max);
    if !v.lakes.is_empty() {
        h.shape(|x, z, high| lerp(high, 1.0, smooth(-0.35, 0.0, water(x, z))));
    }
    let g = Ground::new(h, View { foot: super::FOOT, rise: v.rise }, 1.6, 26.0);
    let mut c = Canvas::new();
    let (wood, dry) =
        (Noise::new(10, 80.0, v.seed.wrapping_add(31)), Noise::new(24, 40.0, v.seed.wrapping_add(33)));
    let wooded = |x: f32, z: f32| {
        if water(x, z) > -0.08 { -1.0 } else { wood.rough(x.rem_euclid(W as f32), z, 3) - v.open }
    };
    // Clouds hold back the light here and there, and a wood throws its shade on the meadow beside it.
    let light = |s: &Spot, l: f32, side: f32| {
        let edge = wooded(s.x + side * v.trees.1 * 0.5, s.z).max(wooded(s.x, s.z));
        l * pools(s.x, s.z, v.seed.wrapping_add(300)) * lerp(1.0, 0.52, smooth(-0.06, 0.03, edge))
    };
    let b = Brush { step: 3.2, long: 6.0, wide: 1.4, tones: 7.0, seed: v.seed };
    c.ground(
        &g,
        b,
        |s| (1.0, s.fall.0 * 0.4),
        |s| {
            if let Some(lake) = v.lakes.iter().find(|l| l.over(s.x, s.z) > 0.0) {
                return lake.water(s, v.tint);
            }
            let own = v.tint.on(mix(
                rgb(108, 126, 64),
                rgb(146, 144, 84),
                smooth(-0.15, 0.45, dry.rough(s.x, s.z, 2)),
            ));
            // Reeds stand along the shore.
            let own = mix(own, v.tint.on(rgb(166, 154, 100)), 0.8 * smooth(-0.17, -0.05, water(s.x, s.z)));
            Dab { own, west: light(s, s.west, -1.0), east: light(s, s.east, 1.0), snow: 0.9, leaf: 0.8 }
        },
    );
    let kind = Noise::new(9, 70.0, v.seed.wrapping_add(37));
    let mut n = 0;
    let (lo, hi) = v.trees;
    plant(
        &mut c,
        &g,
        (lo * 0.50, hi * 0.52),
        v.seed.wrapping_add(41),
        |x, z, _| {
            wooded(x, z) > 0.0
                || water(x, z) < -0.08 && hash((x * 7.0) as i32, (z * 7.0) as i32, v.seed) < 0.045
        },
        |c, s, row, near, dice| {
            n += 1;
            let k = kind.rough(s.x, s.z, 2) + (dice - 0.5) * 0.34;
            let tall = lerp(lo, hi, near) * lerp(0.74, 1.18, dice * 7.0 % 1.0);
            let (warm, dark) = (dice * 13.0 % 1.0 * 2.0 - 1.0, dice * 29.0 % 1.0 * 2.0 - 1.0);
            let one = Tree {
                kind: v.kinds.pick(0.5 + 1.1 * k),
                x: s.x,
                z: s.z,
                tall,
                air: 0.0,
                seed: v.seed.wrapping_mul(1000).wrapping_add(n),
            };
            let on = |l: f32| (0.30 + 0.95 * l * pools(s.x, s.z, v.seed.wrapping_add(300))).min(1.05);
            c.place(
                &one.sprite(v.tint, warm, dark),
                (s.x as i32, row + 1),
                s.z,
                (on(s.west), on(s.east)),
                0.0,
            );
        },
    );
    c.mist(g.view, v.mist.0, v.mist.1, v.seed.wrapping_add(71));
    c
}
