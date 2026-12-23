//! Clouds: heaps that boil up over a flat, shaded base, thin veils of ice high above, and the deck of a rain front.
//!
//! The last row of a cloud strip lies on the horizon. `form` holds the light from west and east as everywhere; its third
//! and fourth number are the cover and the light of the rain deck, which is drawn as far as it rains.

use super::base::{Field, Noise, Rgb, hash, lerp, mix, rgb, smooth, tones};
use super::tree::{Dice, EAST, V3, WEST, add, dot, mul, unit};
use super::{H, Strip, W};
use std::f32::consts::TAU;

/// White, but not so white that the light on it burns out, and a breath of the sky where the light does not reach.
const WHITE: Rgb = rgb(203, 204, 205);
const SHADE: Rgb = rgb(180, 191, 211);

/// One art pixel of a cloud: its cover, the light on it from the west and from the east.
type Drop = (f32, f32, f32);

/// How a heap has grown.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// One hump with a shoulder.
    Hump,
    /// Grown high on a warm day, billow upon billow.
    Tower,
    /// Long and low, many humps in a row.
    Bank,
}
use Shape::{Bank, Hump, Tower};

struct Heap {
    /// Middle of its base: column, and rows over the horizon.
    x: f32,
    y: f32,
    wide: f32,
    tall: f32,
    shape: Shape,
    seed: u32,
}

/// The front of a cloud: how far each art pixel bulges towards us, row by row from below.
struct Front {
    w: usize,
    z: Vec<f32>,
}
/// What is no cloud lies behind it.
const GONE: f32 = -6.0;
/// Rows kept under the base of a cloud, for its rags.
const UNDER: f32 = 9.0;

impl Front {
    fn at(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x >= self.w as i32 {
            GONE
        } else {
            self.z.get(y as usize * self.w + x as usize).copied().unwrap_or(GONE)
        }
    }
    /// The same front with everything finer than `r` smoothed away.
    fn soft(&self, r: i32) -> Self {
        let rows = (self.z.len() / self.w) as i32;
        let pass = |from: &Self, dx: i32, dy: i32| {
            let z = (0..rows).flat_map(|y| (0..self.w as i32).map(move |x| (x, y)));
            let mean = |(x, y): (i32, i32)| {
                (-r..=r).map(|k| from.at(x + k * dx, y + k * dy)).sum::<f32>() / (2 * r + 1) as f32
            };
            Self { w: self.w, z: z.map(mean).collect() }
        };
        pass(&pass(self, 1, 0), 0, 1)
    }
    /// How much of the light from `l` the cloud itself keeps from a place, looked for in steps of `far`.
    fn shade(&self, x: i32, y: i32, l: V3, far: f32) -> f32 {
        let flat = (l[0] * l[0] + l[1] * l[1]).sqrt();
        let from = self.at(x, y) + 1.0;
        let mut left = 1.0f32;
        for k in 1..=7 {
            let t = k as f32 * far;
            let over =
                self.at(x + (l[0] / flat * t) as i32, y + (l[1] / flat * t) as i32) - from - t * l[2] / flat;
            left = left.min(1.0 - 0.7 * smooth(0.0, 14.0, over));
        }
        left
    }
    /// Which way the front faces.
    fn face(&self, x: i32, y: i32) -> V3 {
        let slope = |a: f32, b: f32| ((a - b) * 0.5).clamp(-2.0, 2.0);
        unit([slope(self.at(x - 1, y), self.at(x + 1, y)), slope(self.at(x, y - 1), self.at(x, y + 1)), 1.0])
    }
}

impl Heap {
    /// The domes it is made of: where between its ends (-1 to 1), half as wide as what, how high.
    fn domes(&self, dice: &mut Dice) -> Vec<(f32, f32, f32)> {
        let side = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
        match self.shape {
            Hump => vec![
                (side * dice.from(0.05, 0.40), 0.62, 1.0),
                (-side * dice.from(0.1, 0.55), 0.50, dice.from(0.42, 0.80)),
                (0.0, 0.98, dice.from(0.24, 0.36)),
            ],
            Tower => {
                let top = side * dice.from(0.0, 0.30);
                // It narrows towards its top, step by step, on one side sooner than on the other.
                let next = (top - side * dice.from(0.26, 0.40), 0.36, dice.from(0.52, 0.76));
                vec![
                    (top, 0.30, 1.0),
                    next,
                    (top + side * dice.from(0.24, 0.40), 0.34, dice.from(0.36, 0.60)),
                    (0.0, 0.92, dice.from(0.26, 0.38)),
                ]
            }
            Bank => {
                let mut all = vec![(0.0, 1.0, dice.from(0.28, 0.44))];
                let mut at = dice.from(-0.86, -0.66);
                while at < 0.86 {
                    let half = dice.from(0.13, 0.34);
                    all.push((at, half, dice.from(0.45, 1.0)));
                    at += half * dice.from(0.9, 1.7);
                }
                all
            }
        }
    }
    /// Billows side by side over the base and upon each other, each reaching into the next, and smaller ones that boil out
    /// of them: where, and how large.
    fn billows(&self) -> Vec<(V3, f32)> {
        let mut dice = Dice::new(self.seed);
        let half = self.wide * 0.5;
        let domes = self.domes(&mut dice);
        let mut all: Vec<(V3, f32)> = Vec::new();
        let mut x = -half;
        while x < half {
            let round = if self.shape == Tower { 0.85 } else { 0.6 };
            let dome = |(at, wide, high): &(f32, f32, f32)| {
                high * (1.0 - ((x / half - at) / wide).powi(2)).max(0.0).powf(round)
            };
            let high = domes.iter().map(dome).fold(0.0, f32::max);
            if high < 0.12 {
                // It ends where its domes end. A thin rim all round would look like the brim of a hat.
                x += 3.0;
                continue;
            }
            let high = self.tall * high * dice.from(0.78, 1.06);
            let r = (high * 0.55).min(self.tall * 0.26 + 4.0).max(2.2);
            let mut y = high - r;
            loop {
                // They lean out to both sides, so that no wall of it stands upright.
                all.push((
                    [x + dice.swing() * r * 0.7, y, dice.swing() * r * 0.6],
                    r * dice.from(0.80, 1.05),
                ));
                y -= r * dice.from(0.8, 1.3);
                if y < 0.0 {
                    break;
                }
            }
            x += r * dice.from(0.65, 1.15);
        }
        for k in 0..all.len() {
            let (at, r) = all[k];
            for _ in 0..9 {
                let (a, up) = (dice.from(0.0, TAU), dice.from(-0.3, 1.0));
                let q = (1.0 - up * up).sqrt();
                let m = [a.cos() * q, up, (a.sin() * q).abs() * 0.8 - 0.1];
                if r > 5.0 {
                    all.push((add(at, mul(m, r * 0.86)), r * dice.from(0.26, 0.52)));
                }
            }
        }
        all
    }

    /// Lets the billows flow into one body and covers it with ever smaller ones.
    fn front(&self) -> Front {
        const MELT: f32 = 0.42;
        // Room for the billows that lean out over its ends.
        let (side, rows) =
            ((self.wide * 0.5 + self.tall * 0.6 + 16.0) as usize, (self.tall * 1.4 + 20.0) as usize);
        let w = side * 2 + 1;
        let warp = Noise::new(110, 18.0, self.seed);
        let bent = |i: usize| {
            let (x, y) = ((i % w) as f32 - side as f32, (i / w) as f32 - UNDER);
            let (u, v) = (x + self.x + W as f32, y + 90.0);
            (x + 5.0 * warp.rough(u, v, 3), y + 4.0 * warp.rough(u + 700.0, v, 3))
        };
        let place: Vec<(f32, f32)> = (0..w * rows).map(bent).collect();
        let mut sum = vec![0.0f32; w * rows];
        for (at, r) in self.billows() {
            let clip = |v: f32, end: usize| v.clamp(0.0, end as f32) as usize;
            let reach = r + 6.0;
            for y in clip(at[1] - reach + UNDER, rows)..clip(at[1] + reach + UNDER, rows) {
                for x in clip(at[0] - reach + side as f32, w)..clip(at[0] + reach + side as f32, w) {
                    let i = y * w + x;
                    let (dx, dy) = (place[i].0 - at[0], place[i].1 - at[1]);
                    let gap = r * r - dx * dx - dy * dy;
                    if gap > 0.0 {
                        sum[i] += ((at[2] + gap.sqrt()) * MELT).exp();
                    }
                }
            }
        }
        let small = |i: usize| {
            let z = sum[i].ln() / MELT;
            let (x, y) = place[i];
            z + 2.6 * bump(x, y, 11.0, self.seed + 5) * smooth(-2.0, 7.0, z)
        };
        Front { w, z: (0..w * rows).map(|i| if sum[i] > 0.0 { small(i) } else { GONE }).collect() }
    }
}

/// Round bumps side by side, as on a cauliflower: 1 on top of one, 0 where they meet.
fn bump(x: f32, y: f32, size: f32, seed: u32) -> f32 {
    let (u, v) = (x / size, y / size);
    let (i, j) = (u.floor() as i32, v.floor() as i32);
    let mut near = 1.0f32;
    for dj in -1..=1 {
        for di in -1..=1 {
            let (px, py) = (
                (i + di) as f32 + hash(i + di, j + dj, seed),
                (j + dj) as f32 + hash(i + di, j + dj, seed + 1),
            );
            near = near.min((px - u).powi(2) + (py - v).powi(2));
        }
    }
    1.0 - near
}

/// Paints one heap over what is there. What stands before it in the list lies behind it.
fn heap(out: &mut [Drop], h: &Heap) {
    let f = h.front();
    let (fine, broad) = (f.soft(1), f.soft(5));
    let tear = Noise::new(170, 10.0, h.seed + 3);
    let side = (f.w / 2) as f32;
    for i in (0..f.z.len()).filter(|i| broad.z[*i] > GONE + 0.2) {
        let (cx, cy) = ((i % f.w) as i32, (i / f.w) as i32);
        let (x, y) = (cx as f32 - side, cy as f32 - UNDER);
        let row = H as f32 - 1.0 - h.y - y;
        if !(0.0..H as f32).contains(&row) {
            continue;
        }
        let torn = tear.rough(x + h.x + W as f32, y + 90.0, 3);
        let high = y / h.tall;
        let cover = cover((f.z[i], broad.z[i]), y, high, torn);
        if cover <= 0.0 {
            continue;
        }
        // Large forms carry the light, small ones only ripple it: light wanders about inside a cloud.
        let (near, far) = (fine.face(cx, cy), broad.face(cx, cy));
        let ripple = ((fine.z[i] - broad.z[i]) / 6.0).clamp(-0.9, 0.9);
        // Its base lies in its own shade, as deep on a tower as on a low one.
        let low = smooth(-4.0, 26.0f32.min(h.tall * 0.62), y + 5.0 * torn);
        let lit = |l: V3| {
            let turned = (0.42 * dot(near, l) + 0.58 * dot(far, l)) * 0.5 + 0.5;
            let sun =
                turned.powf(1.5) * broad.shade(cx, cy, l, (h.tall / 11.0).max(4.0)) * lerp(0.18, 1.0, low);
            tones(lerp(0.28, 0.40, low) + 0.72 * sun + 0.17 * ripple * low, 9.0, 0.40)
        };
        let (west, east) = (lit(WEST), lit(EAST));
        let to = row as usize * W + (h.x + x).rem_euclid(W as f32) as usize;
        let under = out[to];
        let much = cover.max(1.0 - under.0);
        out[to] = (cover + under.0 * (1.0 - cover), lerp(under.1, west, much), lerp(under.2, east, much));
    }
}

/// How thick a cloud is at a place: firm where it boils up, thin and torn below and around it.
fn cover(z: (f32, f32), y: f32, high: f32, torn: f32) -> f32 {
    let firm = smooth(0.10, 0.45, high);
    let body = smooth(-2.0, lerp(7.0, 1.5, firm), z.0 + lerp(7.0, 2.0, firm) * torn);
    let wisp = 0.34 * smooth(-3.0, 1.5, z.1 + 5.0 * torn) * smooth(0.10, 0.45, torn + 0.15) * (1.0 - firm);
    let base = smooth(-3.0, 3.5, y + 5.0 * torn);
    tones(body.max(wisp) * base, 5.0, 0.35)
}

/// Veils of ice: long threads combed by the wind, in a few places of the sky only.
fn veils(salt: u32) -> Vec<Drop> {
    let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, salt.wrapping_add(k));
    let (place, comb, thread) = (n(5, 130.0, 11), n(9, 60.0, 12), n(19, 8.0, 13));
    // Some worlds have a sky full of them, some hardly any.
    let mut dice = Dice::new(salt.wrapping_add(14));
    let (rare, lean) = (dice.from(-0.18, 0.12), dice.from(-14.0, 14.0));
    let much =
        Field::new(8, H, |x, y| smooth(rare, rare + 0.44, place.rough(x, y, 2)) * smooth(300.0, 190.0, y));
    let bow = Field::new(8, H, |x, y| comb.rough(x, y * 0.6, 2));
    let one = |i: usize| {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        let much = much.read(x, y);
        if much <= 0.0 {
            return (0.0, 0.8, 0.8);
        }
        // The threads lean and bow.
        let v = y + 26.0 * bow.read(x, y) + lean * (x / W as f32 * TAU * 2.0).sin();
        let fine = 0.45 + 0.9 * thread.rough(x, v, 3) + 0.5 * bow.read(x, v);
        (tones((much * fine).clamp(0.0, 1.0) * 0.42, 12.0, 0.5), 0.8, 0.8)
    };
    (0..W * H).map(one).collect()
}

/// How the heaps of a strip are drawn: rows over the horizon, width, gaps between them, and how they have grown.
struct Flock {
    rows: (f32, f32),
    wide: (f32, f32),
    gap: (f32, f32),
    shapes: [Shape; 4],
}
/// Every world has a sky of its own: single heaps in fair weather, heaps that grow into towers, long banks one behind the
/// other, or a flock of small ones. Far ones lie low and small, near ones stand high and large, and one row more is seen
/// from a tower.
const FAR: [Flock; 4] = [
    Flock { rows: (82.0, 130.0), wide: (66.0, 165.0), gap: (24.0, 150.0), shapes: [Hump, Hump, Bank, Tower] },
    Flock {
        rows: (80.0, 104.0),
        wide: (70.0, 170.0),
        gap: (20.0, 190.0),
        shapes: [Tower, Hump, Tower, Hump],
    },
    Flock { rows: (80.0, 128.0), wide: (120.0, 330.0), gap: (30.0, 170.0), shapes: [Bank, Bank, Hump, Bank] },
    Flock { rows: (80.0, 124.0), wide: (50.0, 150.0), gap: (60.0, 260.0), shapes: [Hump, Bank, Hump, Hump] },
];
const NEAR: [Flock; 4] = [
    Flock { rows: (112.0, 150.0), wide: (96.0, 270.0), gap: (50.0, 250.0), shapes: [Hump, Hump, Hump, Bank] },
    Flock {
        rows: (112.0, 140.0),
        wide: (90.0, 230.0),
        gap: (90.0, 340.0),
        shapes: [Hump, Tower, Hump, Hump],
    },
    Flock {
        rows: (114.0, 152.0),
        wide: (170.0, 460.0),
        gap: (80.0, 320.0),
        shapes: [Bank, Hump, Bank, Bank],
    },
    Flock { rows: (110.0, 170.0), wide: (30.0, 118.0), gap: (6.0, 90.0), shapes: [Hump, Hump, Bank, Hump] },
];
const HIGH: Flock = Flock {
    rows: (220.0, 244.0),
    wide: (170.0, 300.0),
    gap: (150.0, 420.0),
    shapes: [Hump, Hump, Bank, Hump],
};

/// Heaps at uneven steps, great and small ones, with scraps that tore off the large.
fn heaps(flocks: &[&Flock], salt: u32) -> Vec<Drop> {
    let mut out = vec![(0.0, 0.5, 0.5); W * H];
    let mut dice = Dice::new(salt);
    // Crowded or wide.
    let room = dice.from(0.6, 1.6);
    for (f, k) in flocks.iter().zip(0u32..) {
        let from = dice.from(0.0, W as f32);
        let (mut x, mut seed) = (0.0, salt.wrapping_add(1000 * (k + 1)));
        while x < W as f32 - f.wide.0 {
            let shape = f.shapes[(dice.roll() * 4.0) as usize];
            // How high against its width, and no tower as wide as a bank.
            let (tall, most) = match shape {
                Hump => (dice.from(0.17, 0.27), 300.0),
                Tower => (dice.from(0.38, 0.62), 168.0),
                Bank => (dice.from(0.09, 0.15), 460.0),
            };
            let wide = lerp(f.wide.0, f.wide.1, dice.roll().powf(1.3)).min(W as f32 - x).min(most);
            let h = Heap {
                x: (from + x + wide * 0.5) % W as f32,
                y: dice.from(f.rows.0, f.rows.1),
                wide,
                tall: wide * tall,
                shape,
                seed,
            };
            heap(&mut out, &h);
            if wide > 100.0 && dice.roll() < 0.65 {
                let side = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
                let (w, t) = (wide * dice.from(0.10, 0.26), h.tall * dice.from(0.08, 0.20));
                heap(
                    &mut out,
                    &Heap {
                        x: h.x + side * wide * dice.from(0.54, 0.78),
                        y: h.y + h.tall * dice.from(0.05, 0.45),
                        wide: w,
                        tall: t,
                        shape: Hump,
                        seed: seed + 500,
                    },
                );
            }
            seed += 1;
            x += wide + dice.from(f.gap.0, f.gap.1) * room;
        }
    }
    out
}

/// The deck of a rain front, cover and light. It closes the sky above and hangs down in rags.
fn deck(salt: u32) -> (Field, Field) {
    let (swell, rag) =
        (Noise::new(9, 46.0, salt.wrapping_add(71)), Noise::new(37, 16.0, salt.wrapping_add(72)));
    let shape = |x: f32, y: f32| (swell.rough(x, y, 3), rag.rough(x, y, 3));
    let edge = |b: f32, r: f32| 92.0 + 34.0 * b + 16.0 * r;
    // Under it rain falls in slanting shafts.
    let shaft = Noise::new(21, 900.0, salt.wrapping_add(73));
    let falls = |x: f32, y: f32, under: f32| {
        0.55 * smooth(0.0, 0.45, shaft.rough(x + 0.30 * y, 1.0, 3)) * smooth(-10.0, 30.0, under)
    };
    let cover = Field::new(4, H, |x, y| {
        let (b, r) = shape(x, y);
        let under = edge(b, r) - (H as f32 - y);
        smooth(16.0, -16.0, under).max(falls(x, y, under))
    });
    let light = Field::new(4, H, |x, y| {
        let (b, r) = shape(x, y);
        let under = edge(b, r) - (H as f32 - y);
        lerp(0.36 + 0.24 * b + 0.16 * r - 0.08 * smooth(-60.0, 10.0, under), 0.50, smooth(-6.0, 24.0, under))
    });
    (cover, light)
}

pub fn paint(salt: u32, layer: usize) -> Strip {
    let sky = salt as usize / 11 % 4;
    let drops = match layer {
        0 => veils(salt),
        1 => heaps(&[&FAR[sky]], salt.wrapping_add(200)),
        _ => heaps(&[&NEAR[sky], &HIGH], salt.wrapping_add(400)),
    };
    let b = |v: f32| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    let front = (layer == 1).then(|| deck(salt));
    let rain = |i: usize| {
        front.as_ref().map_or([0; 2], |(cover, light)| {
            let (x, y) = ((i % W) as f32, (i / W) as f32);
            [b(tones(cover.read(x, y), 6.0, 0.35)), b(tones(light.read(x, y).clamp(0.05, 1.0), 12.0, 0.35))]
        })
    };
    let form = drops.iter().enumerate().map(|(i, d)| {
        let [cover, light] = rain(i);
        [b(d.1), b(d.2), cover, light]
    });
    let own = |d: &Drop| mix(SHADE, WHITE, smooth(0.30, 0.72, (d.1 + d.2) * 0.5)).map(b);
    let color = drops.iter().map(|d| (own(d), b(d.0))).map(|([r, g, w], cover)| [r, g, w, cover]);
    Strip { color: color.collect(), form: form.collect() }
}
