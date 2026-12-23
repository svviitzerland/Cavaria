//! Still and slow water of the open lands: where it stands, what it mirrors, and the mist that lies over it in banks.

use super::base::{Field, Noise, Rgb, lerp, mix, rgb, smooth};
use super::brush::{Canvas, Dab};
use super::relief::{Ground, Spot, View, plant};
use super::tree::Sprite;
use super::{H, W};

/// A pool: its middle, and how far it reaches to the sides and in depth.
#[derive(Clone, Copy)]
pub struct Pool {
    pub x: f32,
    pub z: f32,
    pub wide: f32,
    pub deep: f32,
}

/// Water that has found its way, from the back to the front: its places, and how wide it is there.
pub struct Stream(pub Vec<(f32, f32, f32)>);
impl Stream {
    /// A river in bends from `from` (x, z) to `to`. `loops` of them, each swinging `swing` art pixels in depth and to the sides, and
    /// `wide` at its beginning and its end.
    pub fn bends(
        from: (f32, f32),
        to: (f32, f32),
        loops: f32,
        swing: (f32, f32),
        wide: (f32, f32),
        turn: f32,
    ) -> Self {
        const STEPS: i32 = 420;
        let at = |k: i32| {
            let t = k as f32 / STEPS as f32;
            let a = t * loops * std::f32::consts::TAU + turn;
            // Its loops hang over: it swings back on itself between two bends.
            let still = smooth(0.0, 0.08, t) * smooth(1.0, 0.92, t);
            let x = lerp(from.0, to.0, t)
                + (swing.0 * (2.0 * a).sin() + 0.4 * swing.0 * (0.61 * a + 1.0).sin()) * still;
            let z = lerp(from.1, to.1, t) + swing.1 * (a.sin() + 0.35 * (1.7 * a).cos()) * still;
            (x, z, lerp(wide.0, wide.1, t))
        };
        Self((0..=STEPS).map(at).collect())
    }
}

/// Where water is on a stretch of ground: art pixels from the shore, more than 0 on the water.
pub fn shores(deep: usize, pools: &[Pool], streams: &[Stream], ragged: f32, seed: u32) -> Field {
    const REACH: f32 = 60.0;
    let shore = Noise::new(40, 30.0, seed);
    let mut f = Field::new(2, deep, |_, _| -REACH);
    let (w, cell) = (f.w as i32, f.cell);
    let mut near = |x: f32, z: f32, rx: f32, rz: f32, over: &dyn Fn(f32, f32) -> f32| {
        let (i0, i1) = (((x - rx) / cell).floor() as i32, ((x + rx) / cell).ceil() as i32);
        let (j0, j1) = (
            ((z - rz) / cell).floor().max(0.0) as i32,
            (((z + rz) / cell).ceil() as i32).min(f.d as i32 - 1),
        );
        for j in j0..=j1 {
            for i in i0..=i1 {
                let v = &mut f.v[(j * w + i.rem_euclid(w)) as usize];
                *v = v.max(over(i as f32 * cell - x, j as f32 * cell - z));
            }
        }
    };
    for p in pools {
        let size = p.wide.min(p.deep * 2.0);
        near(p.x, p.z, p.wide * 1.5 + 12.0, p.deep * 1.5 + 12.0, &|dx, dz| {
            let (x, z) = ((p.x + dx).rem_euclid(W as f32), p.z + dz);
            let far = ((dx / p.wide).powi(2) + (dz / p.deep).powi(2)).sqrt();
            (1.0 - far + ragged * shore.rough(x, z * 2.0, 3)) * size * 0.6
        });
    }
    for s in streams {
        for (x, z, half) in &s.0 {
            near(*x, *z, half + 26.0, half + 26.0, &|dx, dz| {
                let far = (dx * dx + (dz * 1.3).powi(2)).sqrt();
                half * (1.0 + 0.5 * shore.at(x.rem_euclid(W as f32), *z)) - far
            });
        }
    }
    f
}

/// How water looks: what it mirrors of the sky far away and close by, how dark it is where it mirrors land, and how much the wind
/// moves it.
#[derive(Clone, Copy)]
pub struct Water {
    pub sky: [Rgb; 2],
    pub dark: Rgb,
    pub wind: f32,
    /// White water where it meets the land.
    pub surf: f32,
}
/// The ripples on every water.
const RIPPLE: Noise = Noise::new(30, 2.6, 92);
impl Water {
    /// Bog water: brown and black under a pale sky.
    pub const PEAT: Self =
        Self { sky: [rgb(170, 186, 192), rgb(104, 128, 146)], dark: rgb(44, 46, 40), wind: 0.4, surf: 0.0 };
    /// The open sea on a windy day: blue and green, with surf at the foot of the rocks.
    pub const SEA: Self =
        Self { sky: [rgb(142, 172, 194), rgb(66, 106, 128)], dark: rgb(46, 72, 82), wind: 0.8, surf: 1.0 };

    /// A place on the water. `shore` is how far it is from the shore, `behind` how much land stands over the far shore there.
    fn at(&self, s: &Spot, near: f32, shore: f32, behind: f32) -> Dab {
        const BREEZE: Noise = Noise::new(9, 16.0, 93);
        let sky = mix(self.sky[0], self.sky[1], near);
        // The far shore stands on its head in it, broken by the ripples.
        let torn = 0.5 * RIPPLE.at(s.x * 2.0, s.z * 1.7);
        let land = smooth(1.0, 0.0, behind + 0.35 * torn);
        let stir = self.wind
            * smooth(0.10, 0.45, BREEZE.rough(s.x, s.z, 2))
            * smooth(-0.2, 0.3, RIPPLE.cells(42).at(s.x + 70.0, s.z));
        let own = mix(mix(sky, self.dark, 0.80 * land), mix(sky, [1.0; 3], 0.25), stir * 0.6);
        let own = mix(own, self.dark, 0.35 * smooth(2.5, 0.0, shore));
        let foam = self.surf * smooth(9.0, 1.0, shore + 5.0 * RIPPLE.cells(21).at(s.x + 30.0, s.z * 0.8));
        let own = mix(own, rgb(226, 234, 236), 0.9 * foam);
        let light = 0.60 + 0.05 * RIPPLE.at(s.x, s.z) + 0.08 * stir;
        Dab { own, west: light, east: light, snow: 0.0, leaf: 0.0 }
    }
}

/// Lets water stand on ground that is painted already, wherever `shores` says so. `bank` is how high the far shore stands over it (art
/// pixels). Tells which art pixels are water.
pub fn flood(c: &mut Canvas, g: &Ground, shores: &Field, water: &Water, bank: f32) -> Vec<bool> {
    let mut wet = vec![false; W * H];
    let deep = g.h.deep();
    for i in 0..W * H {
        let z = c.deep[i];
        if z == f32::MAX {
            continue;
        }
        let x = (i % W) as f32;
        let shore = shores.read(x, z);
        if shore <= 0.0 {
            continue;
        }
        // How far it is to the far shore, in rows on the picture against the height of what stands there.
        let up = bank / g.view.rise.max(0.05);
        // Each ripple shows it a little to the side of where it is.
        let aside = (x + 7.0 * RIPPLE.cells(39).at(x + 20.0, z * 2.3) + 5.0 * RIPPLE.at(500.0, z * 3.1))
            .rem_euclid(W as f32);
        let behind = (0..8)
            .map(|k| (k as f32 + 1.0) * up * 0.125)
            .find(|d| shores.read(aside, (z + d).min(deep)) <= 0.0)
            .unwrap_or(up * 1.4)
            / up;
        let s = Spot { x, z, high: 0.0, west: 0.6, east: 0.6, open: 0.0, steep: 0.0, fall: (0.0, 0.0) };
        c.set(i, z, water.at(&s, smooth(deep, 0.0, z), shore, behind));
        wet[i] = true;
    }
    wet
}

/// Open water runs on behind the end of a layer. There it breaks up into ripples with the water of the layer behind between them, or one would
/// see a line drawn across it, and every trunk behind it cut off.
pub fn run_on(c: &mut Canvas, wet: &mut [bool], g: &Ground, rows: f32) {
    let (deep, over) = (g.h.deep(), rows / g.view.rise);
    for i in 0..W * H {
        let t = (c.deep[i] - (deep - over)) / over;
        if !wet[i] || t <= 0.0 {
            continue;
        }
        let (x, row) = ((i % W) as f32, (i / W) as f32);
        let swell = RIPPLE.cells(74).at(x, row * 9.0) + 0.6 * RIPPLE.cells(210).at(x + 40.0, row * 9.0);
        if 0.5 + 0.7 * swell < t * 1.15 {
            (c.deep[i], wet[i]) = (f32::MAX, false);
        }
    }
}

/// Mirrors a sprite that stands at `at` in the water in front of it: darker, a little drawn out, and torn by the ripples.
pub fn mirror(c: &mut Canvas, wet: &[bool], s: &Sprite, at: (i32, i32), z: f32, much: f32) {
    const TORN: Noise = Noise::new(120, 2.2, 94);
    for (i, (near, d)) in s.px.iter().enumerate() {
        let (col, row) = (i as i32 % s.w, i as i32 / s.w);
        let up = s.foot.1 - row;
        if *near == f32::MIN || up < 0 {
            continue;
        }
        let to = at.1 + 1 + (up as f32 * 0.92) as i32;
        if to < 0 || to >= H as i32 {
            continue;
        }
        let x = at.0 + col - s.foot.0;
        let torn = TORN.at(x.rem_euclid(W as i32) as f32, to as f32);
        let x = x + (torn * (1.0 + up as f32 * 0.03)).round() as i32;
        let to = to as usize * W + x.rem_euclid(W as i32) as usize;
        if wet[to] && c.deep[to] <= z {
            let k = much * smooth(0.55, 0.20, torn.abs());
            let old = c.dab[to];
            c.dab[to] = Dab {
                own: mix(old.own, mix(d.own, rgb(40, 46, 42), 0.35), k),
                west: lerp(old.west, d.west * 0.8, k),
                east: lerp(old.east, d.east * 0.8, k),
                ..old
            };
        }
    }
}

/// Leaves of water lilies: flat on the still water in groups, some with a white flower. `much` of the water carries them (0 to 1), and one is
/// `small` behind and `large` in front.
pub fn lilies(
    c: &mut Canvas,
    wet: &mut [bool],
    g: &Ground,
    shores: &Field,
    (much, small, large): (f32, f32, f32),
    seed: u32,
) {
    if much <= 0.0 {
        return;
    }
    let group = Noise::new(19, 46.0, seed);
    let still = |x: f32, z: f32, _: f32| {
        (2.5..34.0).contains(&shores.read(x, z)) && group.rough(x, z, 2) + 0.8 * much > 0.62
    };
    plant(c, g, (small * 1.15, large * 1.15), seed.wrapping_add(1), still, |c, s, row, near, dice| {
        let half = lerp(small, large, near) * lerp(0.34, 0.60, dice * 13.0 % 1.0);
        let flat = (half * g.view.rise * 0.62).max(0.7);
        let own = mix(rgb(76, 98, 54), rgb(126, 138, 72), dice * 7.0 % 1.0);
        for dy in -(flat as i32)..=flat as i32 {
            for dx in -(half as i32)..=half as i32 {
                let (u, v) = (dx as f32 / (half + 0.3), dy as f32 / (flat + 0.3));
                let to = (row + dy).clamp(0, H as i32 - 1) as usize * W
                    + (s.x as i32 + dx).rem_euclid(W as i32) as usize;
                if u * u + v * v > 1.0 || !wet[to] {
                    continue;
                }
                // The rim that is turned to us stands up a little and is in the shade.
                let light = if v > 0.45 { 0.40 } else { 0.66 };
                c.dab[to] = Dab { own, west: light, east: light, snow: 0.5, leaf: 0.5 };
                wet[to] = false;
            }
        }
        if dice * 53.0 % 1.0 < 0.14 && half > 1.6 {
            let size = half * 0.34;
            for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1)] {
                let to = (row - 1 + dy).clamp(0, H as i32 - 1) as usize * W
                    + (s.x as i32 + (dx as f32 * size.max(1.0)) as i32).rem_euclid(W as i32) as usize;
                if c.deep[to] <= s.z + 6.0 {
                    let own = if dx == 0 && dy == 0 { rgb(214, 190, 96) } else { rgb(226, 224, 218) };
                    c.dab[to] = Dab { own, west: 0.72, east: 0.72, snow: 0.0, leaf: 0.0 };
                    wet[to] = false;
                }
            }
        }
    });
}

/// A bank of mist: how far back it lies, how high it reaches and how thick it is.
pub struct Bank(pub f32, pub f32, pub f32);

/// Mist that lies over wet land in banks, one behind the other. What stands before a bank keeps its colours, what stands in it or
/// behind it fades, so that each row of trees is paler than the one before it.
pub fn banks(c: &mut Canvas, v: View, all: &[Bank], seed: u32) {
    for (k, Bank(z, high, much)) in all.iter().enumerate() {
        let (drift, top) =
            (Noise::new(9, 60.0, seed + k as u32 * 3), Noise::new(21, 60.0, seed + k as u32 * 3 + 1));
        let line: Vec<(f32, f32)> = (0..W)
            .map(|x| x as f32)
            .map(|x| {
                (
                    much * smooth(-0.30, 0.25, drift.rough(x, 0.0, 2)),
                    high * (1.0 + 0.6 * top.rough(x, 0.0, 2)),
                )
            })
            .collect();
        let foot = v.foot - z * v.rise;
        for i in 0..W * H {
            let deep = c.deep[i];
            if deep < *z || deep == f32::MAX {
                continue;
            }
            let (thick, high) = line[i % W];
            let up = foot - (i / W) as f32;
            let m = thick
                * smooth(0.0, 22.0, deep - z)
                * if up > 0.0 { (-(up / high).powi(2)).exp() } else { 1.0 / (1.0 - up / 14.0) };
            fade(&mut c.dab[i], m);
        }
    }
}

/// A thin layer of mist that hangs in the air: how far back, how high above the ground its flat top lies, how deep it reaches down from
/// there and how dense it is.
pub struct Veil(pub f32, pub f32, pub f32, pub f32);

/// Long wisps of mist. On still mornings cold air lies in layers over wet land, each with an even top, and trees and hills look out above
/// them and below.
pub fn veils(c: &mut Canvas, v: View, all: &[Veil], seed: u32) {
    for (k, Veil(z, top, thick, much)) in all.iter().enumerate() {
        let (drift, edge) =
            (Noise::new(7, 60.0, seed + k as u32 * 5), Noise::new(33, 60.0, seed + k as u32 * 5 + 1));
        let foot = v.foot - z * v.rise;
        let line: Vec<(f32, f32)> = (0..W)
            .map(|x| x as f32)
            .map(|x| {
                (smooth(-0.12, 0.34, drift.rough(x, 0.0, 3)), top + 0.22 * thick * edge.rough(x, 0.0, 3))
            })
            .collect();
        // It thins out towards its ends, so nothing of it is seen far above or below its top.
        let rows =
            (foot - top - 6.0).max(0.0) as usize..((foot - top + 3.0 * thick).max(0.0) as usize).min(H);
        for i in rows.start * W..rows.end * W {
            let deep = c.deep[i];
            if deep < *z || deep == f32::MAX {
                continue;
            }
            let (k, top) = line[i % W];
            let under = top - (foot - (i / W) as f32);
            let m = much
                * k
                * smooth(0.0, 16.0, deep - z)
                * if under < 0.0 {
                    (under * 0.9).exp()
                } else {
                    (-(under / (thick * (0.25 + 0.75 * k))).powi(2)).exp()
                };
            fade(&mut c.dab[i], m);
        }
    }
}
/// Mist has taken `m` of what is seen here.
fn fade(d: &mut Dab, m: f32) {
    const MIST: Rgb = rgb(206, 218, 220);
    d.own = mix(d.own, MIST, m);
    d.west = lerp(d.west, 0.55, m);
    d.east = lerp(d.east, 0.55, m);
    d.snow *= 1.0 - m;
    d.leaf *= 1.0 - m;
}
