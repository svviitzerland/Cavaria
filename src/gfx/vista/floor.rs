//! What grows and lies on the ground of a wood: ferns, grass, boulders, fallen trunks.

use super::base::{Noise, Rgb, hash, lerp, mix, rgb, smooth, tones};
use super::brush::Dab;
use super::tree::{Bark, Dice, EAST, Sprite, V3, WEST, dot, limb, unit};
use std::f32::consts::{PI, TAU};

/// Light on a thing under the open sky that looks towards `n`, of which `open` is left by what stands around it.
pub fn lit(n: V3, open: f32) -> (f32, f32) {
    let side = |l: V3| 0.06 + 0.26 * open * (0.6 + 0.4 * n[1]) + 0.68 * open * dot(n, l).max(0.0);
    (side(WEST), side(EAST))
}

/// A fern: fronds that rise from one root and bow to the ground.
pub fn fern(wide: f32, own: Rgb, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let mut s = Sprite::new(wide * 0.62 + 2.0, wide * 0.72 + 2.0, 3.0);
    let n = dice.from(6.0, 10.0) as i32;
    for k in 0..n {
        let a = (k as f32 + dice.from(0.2, 0.8)) / n as f32 * TAU;
        let (x, z) = (a.cos(), a.sin());
        let long = wide * 0.5 * dice.from(0.75, 1.15);
        let high = wide * dice.from(0.34, 0.60);
        let (young, steps) = (dice.roll(), (long * 1.3).ceil() as i32 + 2);
        for j in 1..=steps {
            let q = j as f32 / steps as f32;
            // Leaflets stand in rows: every other step is a gap.
            let side = (1.0 - q).powf(0.6) * wide * 0.085 + 0.5;
            let y = high * (2.6 * q - 2.1 * q * q).max(-0.1);
            let p = [x * long * q, y, z * long * q * 0.7];
            let n = unit([x * 0.5 * (q - 0.3), 0.8, 0.4 + z * 0.3]);
            let (w, e) = lit(n, 0.30 + 0.70 * smooth(0.05, 0.6, q));
            let own = mix(scale(own, 0.80), mix(own, rgb(136, 148, 74), 0.4 * young), q);
            let d = Dab { own, west: tones(w, 6.0, 0.0), east: tones(e, 6.0, 0.0), snow: 0.4, leaf: 0.8 };
            let tall = if j % 2 == 0 { side } else { side * 0.45 };
            s.spray(p, (0.75, tall.max(0.55)), 0.15, d, k * 40 + j);
        }
    }
    s
}

pub fn scale(c: Rgb, k: f32) -> Rgb {
    c.map(|v| v * k)
}

/// A tuft of grass.
pub fn grass(wide: f32, tall: f32, own: Rgb, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let mut s = Sprite::new(wide * 0.5 + tall * 0.5 + 1.0, tall + 1.0, 2.0);
    for k in 0..(wide * 1.1).ceil() as i32 + 2 {
        let (x, z) = (dice.swing() * wide * 0.5, dice.from(-1.0, 1.0));
        let (high, bend) = (
            tall * dice.from(0.45, 1.0) * (1.0 - 0.5 * (x / wide).abs()),
            dice.swing() * 0.7 + x / wide * 0.6,
        );
        let shade = dice.from(0.75, 1.1);
        let mut last = i32::MIN;
        for j in 0..=(high * 1.5) as i32 {
            let q = j as f32 / (high * 1.5).max(1.0);
            let p = [x + bend * high * 0.55 * q * q, high * q, z];
            if (p[1] as i32) == last {
                continue;
            }
            last = p[1] as i32;
            let (w, e) = lit([bend * 0.3, 0.6, 0.7], 0.34 + 0.66 * q);
            let own = mix(scale(own, 0.86), mix(own, rgb(150, 148, 84), 0.5), q * dice.from(0.6, 1.0));
            s.spray(
                p,
                (0.62, 0.62),
                0.0,
                Dab {
                    own,
                    west: tones(w * shade, 6.0, 0.0),
                    east: tones(e * shade, 6.0, 0.0),
                    snow: 0.5,
                    leaf: 0.9,
                },
                k,
            );
        }
    }
    s
}

/// Short grass that grows out of ground which looks like `d`: a few blades, lighter towards their tips.
pub fn tuft(d: Dab, wide: f32, tall: f32, seed: i32) -> Sprite {
    let mut dice = Dice::new(seed as u32 + 40_000);
    let mut s = Sprite::new(wide * 0.5 + 2.0, tall + 1.0, 1.0);
    for k in 0..(wide * 0.8) as i32 {
        let (x, high, bend) = (
            (k as f32 + dice.roll()) / (wide * 0.8) * wide - wide * 0.5,
            tall * dice.from(0.5, 1.0),
            dice.swing() * 1.6,
        );
        for y in 0..=high as i32 {
            let q = y as f32 / high.max(1.0);
            let light = 0.05 + 0.15 * q;
            let blade = Dab {
                own: scale(d.own, 0.96 + 0.14 * q),
                west: tones(d.west + light, 8.0, 0.0),
                east: tones(d.east + light, 8.0, 0.0),
                ..d
            };
            s.spray([x + bend * q * q, y as f32, 0.0], (0.55, 0.55), 0.0, blade, k);
        }
    }
    s
}

/// A flower or two over ground which looks like `d`, each hardly more than a dot. They fade in autumn and lie under the
/// snow in winter.
pub fn blossom(d: Dab, own: Rgb, tall: f32, seed: i32) -> Sprite {
    let mut dice = Dice::new(seed as u32 + 60_000);
    let mut s = Sprite::new(6.0, tall + 2.0, 1.0);
    for k in 0..=seed % 2 {
        let (x, high) = (dice.swing() * 2.0, tall * dice.from(0.55, 1.0));
        for y in 0..high as i32 {
            s.spray(
                [x, y as f32, 0.0],
                (0.55, 0.55),
                0.0,
                Dab { west: d.west * 0.9, east: d.east * 0.9, ..d },
                k,
            );
        }
        let (light, wide) = (dice.from(0.08, 0.24), if dice.roll() < 0.4 { 1.0 } else { 0.6 });
        s.spray(
            [x, high, 0.5],
            (wide, 0.6),
            0.0,
            Dab { own, west: d.west + light, east: d.east + light, snow: 1.0, leaf: 0.9 },
            k,
        );
    }
    s
}

/// A boulder as frost breaks it, wide at its foot and sunk into the ground. No wall of it stands upright and nothing
/// lies on it like a roof: from afar it must never look built. `moss` is how much grows on it.
pub fn rock(wide: f32, tall: f32, own: Rgb, moss: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let (rx, ry) = (wide * 0.5, tall);
    let mut s = Sprite::new(rx * 1.3 + 1.0, ry * 1.15 + 1.0, 3.0);
    // The rock is what all these planes leave over: where each looks, and how far it is from the middle. They all
    // lean back, some more, some less, and its top is off its middle. The last ones wear the top down: two faces that
    // meet in a ridge would look like a roof from far away.
    let top = dice.from(-0.35, 0.35);
    let planes: Vec<(V3, f32)> = (0..16)
        .map(|k| {
            let (a, up, far) = if k < 9 {
                (PI * (k as f32 + dice.from(0.0, 1.0)) / 9.0, dice.from(0.32, 0.74), dice.from(0.74, 0.96))
            } else {
                (
                    PI * (k as f32 - 9.0 + dice.from(0.0, 1.0)) / 7.0,
                    dice.from(0.84, 0.98),
                    dice.from(0.60, 0.80),
                )
            };
            let q = (1.0 - up * up).sqrt();
            let n = unit([a.cos() * q, up, a.sin() * q + 0.10]);
            (n, far + n[0] * top * 0.5)
        })
        .collect();
    let (grow, layer) = (Noise::new(230, 6.0, seed), dice.from(-0.35, 0.35));
    for (i, x, y) in s.around([0.0, ry * 0.5, 0.0], rx * 1.3, ry * 0.7) {
        let (u, v) = (x / rx, (y + ry * 0.5) / ry);
        let mut hit = (f32::MAX, 0, f32::MAX);
        for (k, (n, d)) in planes.iter().enumerate() {
            let z = (d - n[0] * u - n[1] * v) / n[2];
            if z < hit.0 {
                hit = (z, k, hit.0);
            } else if z < hit.2 {
                hit.2 = z;
            }
        }
        if hit.0 < 0.0 {
            continue;
        }
        let n = planes[hit.1].0;
        // Each face has one tone, broken only by the layers of the stone and by a worn edge.
        let bed = hash(((y + x * layer) / 3.4).floor() as i32, hit.1 as i32, seed + 5) - 0.5;
        let worn = if hit.2 - hit.0 < 1.4 / rx { 0.07 } else { 0.0 };
        let foot = 0.45 + 0.55 * smooth(-0.05, 0.45, v);
        let (w, e) = lit([n[0], n[1] * 0.8, n[2] * 0.7], foot);
        let green = smooth(0.0, 0.08, moss - 0.50 + 0.15 * n[1] + 0.9 * grow.at(x + 600.0, y + 40.0)) * 0.8;
        let own = mix(scale(own, 1.0 + 0.12 * bed), rgb(84, 94, 54), green);
        let lift = 0.07 * bed + worn;
        s.put(
            i,
            hit.0.clamp(-1.0, 1.0) * rx,
            Dab {
                own,
                west: tones(w + lift, 8.0, 0.0),
                east: tones(e + lift, 8.0, 0.0),
                snow: 0.30 + 0.60 * n[1].max(0.0),
                leaf: 0.0,
            },
        );
    }
    s
}

/// A trunk that fell long ago: `long` from its torn root to its broken end, overgrown with moss.
pub fn fallen(long: f32, half: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let mut s = Sprite::new(long * 0.5 + half * 4.0, half * 5.5, half * 2.0 + 2.0);
    let side = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
    let (root, end) = ([-side * long * 0.5, half * 1.5, 0.0], [side * long * 0.5, half * 0.55, 0.0]);
    for k in 0..6 {
        let at =
            |t: f32| [lerp(root[0], end[0], t), lerp(root[1], end[1], t) - half * 0.4 * (t * 3.1).sin(), 0.0];
        let (a, b) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
        limb(
            &mut s,
            (at(a), half * lerp(1.15, 0.72, a)),
            (at(b), half * lerp(1.15, 0.72, b)),
            (a * long, 400.0),
            Bark::Oak,
            [1.0; 3],
            seed,
        );
    }
    // Roots torn out of the ground. No stubs of boughs: standing up in a row they look like posts.
    for _ in 0..9 {
        let a = dice.from(0.0, TAU);
        let far = half * dice.from(1.6, 3.4);
        let to = [
            root[0] - side * half * dice.from(0.2, 1.2),
            (root[1] + a.sin() * far).max(-half * 0.5),
            a.cos() * far * 0.6,
        ];
        limb(&mut s, (root, half * 0.6), (to, 0.5), (0.0, 400.0), Bark::Oak, [1.0; 3], seed + 3);
    }
    overgrow(&mut s, seed);
    s
}

/// Lets moss grow on everything that looks up.
fn overgrow(s: &mut Sprite, seed: u32) {
    let w = s.w as usize;
    for i in w..s.px.len() {
        let open = s.px[i - w].0 == f32::MIN || s.px[i - w].1.own[1] > s.px[i - w].1.own[0];
        let thick = hash((i % w) as i32 / 3, 1, seed);
        if s.px[i].0 > f32::MIN && open && thick > 0.25 && hash(i as i32, 2, seed) < 0.86 {
            let above = i >= 2 * w && s.px[i - 2 * w].0 > f32::MIN;
            s.px[i].1.own = if above { rgb(78, 92, 44) } else { rgb(104, 116, 54) };
        }
    }
}
