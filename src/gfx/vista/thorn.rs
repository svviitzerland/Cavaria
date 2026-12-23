//! What grows in dry and in burnt land: palms, thorn trees, cactus, dry bushes, the first green after a fire. And what is
//! left of old woods: black trunks, and trunks turned to stone.

use super::W;
use super::base::{Noise, Rgb, hash, lerp, mix, rgb, smooth, tones};
use super::brush::Dab;
use super::floor;
use super::tree::{self, Bark, Dice, EAST, Habit, Leaf, Sprite, V3, WEST, between, dot, limb, unit};
use std::f32::consts::{PI, TAU};

/// Light on a small thing under the open sky that looks towards `n`.
fn lit(n: V3, open: f32) -> (f32, f32) {
    let side =
        |l: V3| tones(0.06 + 0.26 * open * (0.6 + 0.4 * n[1]) + 0.68 * open * dot(n, l).max(0.0), 7.0, 0.0);
    (side(WEST), side(EAST))
}

const ACACIA_LEAF: Leaf = Leaf {
    deep: rgb(62, 70, 38),
    own: rgb(90, 98, 50),
    young: rgb(128, 128, 70),
    wide: 2.8,
    tall: 1.8,
    ragged: 0.6,
    turn: 0.0,
};
const THORN_LEAF: Leaf = Leaf {
    deep: rgb(94, 90, 60),
    own: rgb(124, 116, 76),
    young: rgb(158, 146, 98),
    wide: 2.2,
    tall: 1.8,
    ragged: 0.8,
    turn: 0.0,
};
const SALT_LEAF: Leaf = Leaf {
    deep: rgb(94, 102, 84),
    own: rgb(126, 134, 108),
    young: rgb(160, 164, 134),
    wide: 2.4,
    tall: 2.0,
    ragged: 0.7,
    turn: 0.0,
};

/// An umbrella thorn: a few crooked stems that fork low and carry one flat roof of small leaves.
const ACACIA: Habit = Habit {
    stem: (0.58, 0.72),
    wide: (0.42, 0.62),
    waist: 0.62,
    point: 0.42,
    boughs: (9.0, 14.0),
    bough: 0.34,
    clumps: 7.0,
    clump: 0.042,
    flat: 0.46,
    leader: 0.62,
    crook: 1.5,
    lean: 0.22,
    trunk: 0.024,
    bark: Bark::Oak,
    thick: 0.60,
};
/// A thorn tree of the river beds, rounder and denser.
const CAMELTHORN: Habit = Habit {
    stem: (0.30, 0.46),
    wide: (0.36, 0.52),
    waist: 0.56,
    point: 0.48,
    bough: 0.40,
    clump: 0.052,
    flat: 0.60,
    trunk: 0.032,
    ..ACACIA
};
/// A dry bush: many thin stems, few leaves.
const THORN: Habit = Habit {
    stem: (0.04, 0.14),
    wide: (0.50, 0.85),
    waist: 0.58,
    point: 0.5,
    boughs: (6.0, 10.0),
    bough: 0.36,
    clumps: 5.0,
    clump: 0.060,
    flat: 0.80,
    leader: 0.3,
    crook: 1.4,
    lean: 0.2,
    trunk: 0.022,
    bark: Bark::Dead,
    thick: 0.35,
};
/// What fire leaves of a leaf tree: the trunk and the stumps of its boughs.
const BURNT: Habit = Habit {
    stem: (0.34, 0.52),
    wide: (0.16, 0.30),
    boughs: (3.0, 7.0),
    clumps: 1.3,
    leader: 0.95,
    crook: 1.2,
    lean: 0.12,
    trunk: 0.028,
    ..tree::DEAD
};

/// What stands in dry or in burnt land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plant {
    Acacia,
    Camelthorn,
    Palm,
    Cactus,
    /// A dry thorn bush, and a grey one that bears salt.
    Thorn,
    Saltbush,
    /// Dry grass in tufts, and reeds by the water.
    Straw,
    Reed,
    /// A dead tree, bleached by the sun.
    Bleached,
    /// Black trunks of leaf trees and of firs.
    Burnt,
    Pole,
    /// A burnt trunk on the ground.
    Charred,
    /// Trunks of stone, upright and fallen.
    Stump,
    Log,
    /// The first green after a fire: grass and fern, and willowherb in flower.
    Shoots,
    Willowherb,
}
use Plant::{
    Acacia, Bleached, Burnt, Cactus, Camelthorn, Charred, Log, Palm, Pole, Reed, Saltbush, Shoots, Straw,
    Stump, Thorn, Willowherb,
};

impl Plant {
    /// Grows it `tall` art pixels high (long, when it lies). `wind` is where it leans.
    pub fn grow(self, tall: f32, wind: f32, seed: u32) -> Sprite {
        let mut dice = Dice::new(seed.wrapping_add(5));
        let (warm, dark) = (dice.from(-1.0, 1.0), dice.from(-1.0, 1.0));
        match self {
            Acacia => tree::grow(&ACACIA, Some(&ACACIA_LEAF.own(warm, dark)), tall, seed),
            Camelthorn => tree::grow(&CAMELTHORN, Some(&ACACIA_LEAF.own(warm, dark)), tall, seed),
            Palm => palm(tall, wind * 0.4 + dice.swing() * 0.8, seed),
            Cactus => cactus(tall, seed),
            Thorn => tree::grow(&THORN, Some(&THORN_LEAF.own(warm, dark)), tall, seed),
            Saltbush => tree::grow(&tree::BUSH, Some(&SALT_LEAF.own(warm, dark)), tall, seed),
            Straw => floor::grass(
                tall * dice.from(0.7, 1.4),
                tall,
                mix(rgb(186, 158, 98), rgb(150, 134, 84), dice.roll()),
                seed,
            ),
            Reed => floor::grass(
                tall * dice.from(0.5, 0.9),
                tall,
                mix(rgb(104, 118, 62), rgb(146, 138, 78), dice.roll()),
                seed,
            ),
            Bleached => tree::grow(&tree::DEAD, None, tall, seed),
            Burnt => burnt(tree::grow(&BURNT, None, tall, seed)),
            Pole => burnt(pole(tall, seed)),
            Charred => burnt(floor::fallen(tall, tall * 0.055, seed)),
            Stump => stump(tall, seed),
            Log => log(tall, seed),
            Shoots if dice.roll() < 0.4 => floor::fern(tall * 1.2, rgb(96, 128, 52), seed),
            Shoots => floor::grass(
                tall * dice.from(0.8, 1.5),
                tall,
                mix(rgb(104, 134, 54), rgb(140, 152, 70), dice.roll()),
                seed,
            ),
            Willowherb => willowherb(tall, seed),
        }
    }
}

// ---------------- Palms ----------------

/// A date palm: a bent trunk with rough rings, a crown of fronds that rise and bow, old ones hanging under it.
fn palm(tall: f32, lean: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let far = tall * dice.from(0.34, 0.42);
    let (bend, high) = (lean * tall * 0.42, tall * 0.80);
    let mut s = Sprite::new(bend.abs() + far + 4.0, tall * 1.08 + 3.0, 4.0);
    let at = |t: f32| [bend * t.powf(1.6), high * t, 0.0];
    let thick = |t: f32| (tall * lerp(0.021, 0.014, t) + 0.3) * (1.0 + 0.6 * (-t * 14.0).exp());
    for k in 0..10 {
        let (a, b) = (k as f32 / 10.0, (k + 1) as f32 / 10.0);
        limb(
            &mut s,
            (at(a), thick(a)),
            (at(b), thick(b)),
            (a * high, tall),
            Bark::Fir,
            [1.0, 1.0, 0.9],
            seed,
        );
    }
    let top = at(1.0);
    let small = smooth(60.0, 14.0, tall);
    let n = lerp(dice.from(19.0, 25.0), 9.0, small) as i32;
    let turn = dice.from(0.0, TAU);
    for k in 0..n {
        // Young fronds stand up in the middle, the older they are the lower they hang.
        let age = k as f32 / (n - 1) as f32;
        let a = turn + k as f32 * 2.4;
        let up = lerp(1.35, -0.35, age.powf(0.8)) + dice.swing() * 0.2;
        let dir = [a.cos() * up.cos(), up.sin(), a.sin() * up.cos()];
        let old = age > 0.86;
        let own = if old {
            mix(rgb(142, 118, 78), rgb(116, 96, 66), dice.roll())
        } else {
            mix(rgb(82, 100, 54), rgb(116, 122, 66), dice.roll())
        };
        frond(
            &mut s,
            top,
            dir,
            far * dice.from(0.8, 1.1) * if old { 0.72 } else { 1.0 },
            lerp(0.42, 0.62, age),
            own,
            k,
        );
    }
    // Dates hang in clusters under the crown.
    for _ in 0..if tall > 40.0 { dice.from(1.0, 4.0) as i32 } else { 0 } {
        let p = [top[0] + dice.swing() * tall * 0.05, top[1] - tall * dice.from(0.03, 0.07), 6.0];
        let (w, e) = lit([p[0] - top[0], 0.4, 1.0], 0.8);
        s.spray(
            p,
            (tall * 0.016 + 0.4, tall * 0.026 + 0.6),
            0.6,
            Dab { own: rgb(168, 112, 56), west: w, east: e, snow: 0.0, leaf: 0.0 },
            7,
        );
    }
    s
}

/// One frond: a rib that gives way to its own weight, with narrow leaves on both sides that hang from it.
fn frond(s: &mut Sprite, from: V3, dir: V3, far: f32, sag: f32, own: Rgb, k: i32) {
    let steps = (far * 1.1).ceil() as i32;
    let across = unit([-dir[2], 0.0, dir[0]]);
    for j in 1..=steps {
        let q = j as f32 / steps as f32;
        let p = [
            from[0] + dir[0] * far * q,
            from[1] + dir[1] * far * q - sag * far * q * q,
            from[2] + dir[2] * far * q,
        ];
        let long = far * 0.24 * (PI * (0.10 + 0.86 * q)).sin().powf(0.7);
        let open = 0.35 + 0.65 * smooth(0.02, 0.4, q);
        for side in [-1.0, 1.0] {
            let bits = (long * 1.2).ceil() as i32;
            for i in 0..=bits {
                let t = i as f32 / bits.max(1) as f32;
                let l = long * t;
                let leaf = [
                    p[0] + across[0] * l * side * 0.8 + dir[0] * l * 0.5,
                    p[1] - l * (0.45 + 0.35 * t) + 0.4,
                    p[2] + across[2] * l * side * 0.8 + dir[2] * l * 0.5,
                ];
                let (w, e) = lit(
                    unit([across[0] * side * 0.9 - 0.2 * dir[0], 0.75, 0.35 + across[2] * side * 0.4]),
                    open * lerp(1.0, 0.72, t),
                );
                let shade = if (j + i32::from(side > 0.0)) % 2 == 0 { 0.66 } else { 1.0 };
                let own = mix(own, rgb(150, 144, 86), 0.4 * q * t);
                s.spray(
                    leaf,
                    (0.58, 0.58),
                    0.0,
                    Dab { own, west: w * shade, east: e * shade, snow: 0.3, leaf: 0.0 },
                    k * 97 + j,
                );
            }
        }
    }
}

// ---------------- Cactus ----------------

/// A tall cactus with ribs, and arms that go out and then up.
fn cactus(tall: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let r = tall * dice.from(0.050, 0.066) + 0.5;
    let mut s = Sprite::new(tall * 0.34 + r + 2.0, tall + 2.0, 3.0);
    let own = mix(rgb(82, 104, 66), rgb(110, 122, 78), dice.roll());
    let sway = dice.swing() * tall * 0.03;
    ribbed(&mut s, [0.0, 0.0, 0.0], [sway, tall - r, 0.0], (r * 0.86, r), own);
    let mut side = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
    for _ in 0..(dice.from(0.4, 4.4) * smooth(12.0, 40.0, tall)) as i32 {
        let (y, out, up) =
            (tall * dice.from(0.28, 0.62), r * dice.from(2.3, 3.6), tall * dice.from(0.10, 0.34));
        let (q, z) = (r * dice.from(0.58, 0.76), dice.from(-1.0, 1.0) * r * 2.0);
        let elbow = [side * out + sway * 0.5, y + r * 0.7, z];
        ribbed(&mut s, [sway * 0.5, y, 0.0], elbow, (q * 0.9, q), own);
        ribbed(
            &mut s,
            elbow,
            [elbow[0] + side * dice.from(0.0, 2.0), (y + r + up).min(tall * 0.94), z],
            (q, q * 0.92),
            own,
        );
        side = -side;
    }
    s
}
/// A round stretch of cactus with rounded ends and ribs along it.
fn ribbed(s: &mut Sprite, a: V3, b: V3, (ra, rb): (f32, f32), own: Rgb) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let flat = (dx * dx + dy * dy).max(1e-3);
    let mid = between(a, b, 0.5);
    let r = ra.max(rb);
    for (i, px, py) in s.around(mid, dx.abs() * 0.5 + r + 1.0, dy.abs() * 0.5 + r + 1.0) {
        let (x, y) = (px + mid[0] - a[0], py + mid[1] - a[1]);
        let t = ((x * dx + y * dy) / flat).clamp(0.0, 1.0);
        let r = lerp(ra, rb, t);
        let (ox, oy) = ((x - dx * t) / r, (y - dy * t) / r);
        let d = ox * ox + oy * oy;
        if d > 1.0 {
            continue;
        }
        let round = (1.0 - d).sqrt();
        let u = (x * dy - y * dx) / flat.sqrt() / r;
        let rib = (u.clamp(-1.0, 1.0).asin() / PI * 8.0 + 0.5).rem_euclid(1.0);
        let dent = if r > 1.8 && rib < 0.30 { 0.66 } else { 1.0 };
        let (w, e) = lit([ox, oy.max(0.0) * 0.8 + 0.1, round], 0.95);
        let own = mix(own, rgb(140, 142, 100), if rib > 0.86 { 0.5 } else { 0.0 });
        s.put(
            i,
            lerp(a[2], b[2], t) + r * round,
            Dab { own, west: w * dent, east: e * dent, snow: 0.2 + 0.5 * oy.max(0.0), leaf: 0.0 },
        );
    }
}

// ---------------- After the fire ----------------

/// Turns wood to charcoal: black, with a grey shine of ash where the light falls on it.
fn burnt(mut s: Sprite) -> Sprite {
    for (i, (near, d)) in s.px.iter_mut().enumerate() {
        if *near > f32::MIN {
            let own = d.own[0] * 0.5 + d.own[1] * 0.5;
            let plate = hash(i as i32 % 7, i as i32 / 11, 3);
            d.own = mix(rgb(44, 40, 41), rgb(104, 98, 96), (own - 0.28) * 1.1 * plate + 0.10);
            (d.west, d.east) = ((d.west * 1.25).min(1.0), (d.east * 1.25).min(1.0));
        }
    }
    s
}

/// A fir after the fire: a straight pole with the stubs of its branches, often broken off.
fn pole(tall: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let lean = dice.swing() * 0.10 * tall;
    let mut s = Sprite::new(tall * 0.16 + lean.abs() + 3.0, tall + 3.0, 4.0);
    let at = |t: f32| [lean * t * t.sqrt(), tall * t, 0.0];
    let broken = if dice.roll() < 0.4 { dice.from(0.55, 0.85) } else { 1.0 };
    let thick = |t: f32| (tall * 0.019 + 0.35) * (1.0 - 0.86 * t) * (1.0 + 0.7 * (-t * 16.0).exp());
    for k in 0..10 {
        let (a, b) = (k as f32 / 10.0 * broken, (k + 1) as f32 / 10.0 * broken);
        limb(&mut s, (at(a), thick(a)), (at(b), thick(b)), (a * tall, tall), Bark::Dead, [1.0; 3], seed);
    }
    for _ in 0..(tall * 0.20).clamp(4.0, 20.0) as i32 {
        let t = dice.from(0.22, 0.98) * broken;
        let (a, long) = (dice.from(0.0, TAU), tall * 0.13 * (1.08 - t) * dice.from(0.3, 1.1) + 1.0);
        let from = at(t);
        let to = [from[0] + a.cos() * long, from[1] - long * dice.from(0.05, 0.6), a.sin() * long];
        limb(&mut s, (from, thick(t) * 0.5), (to, 0.3), (0.0, tall), Bark::Dead, [1.0; 3], seed);
    }
    s
}

/// Willowherb, the first flower after a fire: a stalk with narrow leaves and a long red head.
fn willowherb(tall: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let mut s = Sprite::new(tall * 0.9 + 3.0, tall + 2.0, 2.0);
    for k in 0..dice.from(2.0, 6.0) as i32 {
        let (x, high, bend) = (dice.swing() * tall * 0.55, tall * dice.from(0.6, 1.0), dice.swing() * 0.12);
        for y in 0..=high as i32 {
            let q = y as f32 / high;
            let p = [x + bend * high * q * q, y as f32, dice.roll()];
            let (w, e) = lit([bend, 0.5, 0.8], 0.5 + 0.5 * q);
            let bloom = q > 0.52;
            let half = if bloom {
                1.3 * (1.06 - q) * 2.0 + 0.3
            } else if y % 2 == 0 {
                1.9 * (1.0 - q) + 0.8
            } else {
                0.5
            };
            let own = if bloom {
                mix(rgb(150, 72, 104), rgb(182, 112, 142), dice.roll())
            } else {
                mix(rgb(86, 106, 52), rgb(120, 92, 62), q)
            };
            s.spray(p, (half, 0.55), 0.3, Dab { own, west: w, east: e, snow: 0.2, leaf: 0.0 }, k * 50 + y);
        }
    }
    s
}

// ---------------- Wood turned to stone ----------------

/// The colours of wood that became stone: rust, ochre, violet grey, and white quartz.
const AGATE: [Rgb; 5] =
    [rgb(142, 78, 56), rgb(170, 122, 74), rgb(116, 92, 92), rgb(186, 164, 140), rgb(104, 72, 60)];

/// A cut through such a trunk with its rings.
fn face(s: &mut Sprite, at: V3, (rx, ry): (f32, f32), look: V3, seed: u32) {
    let (w, e) = lit(unit(look), 0.95);
    for (i, x, y) in s.around(at, rx + 0.5, ry + 0.5) {
        let d = ((x / rx).powi(2) + (y / ry).powi(2)).sqrt();
        if d <= 1.0 {
            let ring = AGATE[(hash((d * 5.0) as i32, 3, seed) * 5.0) as usize % 5];
            let own = if d > 0.86 { rgb(112, 80, 64) } else { mix(ring, rgb(196, 172, 146), 0.25) };
            s.put(i, at[2] + 40.0, Dab { own, west: w, east: e, snow: 0.4, leaf: 0.0 });
        }
    }
}
/// The foot of a stone tree, still upright, broken off uneven.
fn stump(tall: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let r = tall * dice.from(0.17, 0.32);
    let mut s = Sprite::new(r * 2.4 + tall * 0.2 + 2.0, tall + r, 4.0);
    let (lean, slant) = (dice.swing() * tall * 0.3, dice.swing() * 0.8);
    for k in 0..5 {
        let (a, b) = (k as f32 / 5.0, (k + 1) as f32 / 5.0);
        let thick = |t: f32| r * (1.0 + 0.9 * (-t * 6.0).exp() - 0.14 * t);
        limb(
            &mut s,
            ([lean * a, tall * a, 0.0], thick(a)),
            ([lean * b, tall * b, 0.0], thick(b)),
            (a * tall, 400.0),
            Bark::Dead,
            [1.0; 3],
            seed,
        );
    }
    // The storm took the rest: what is left ends in splinters.
    let (w, foot) = (s.w, s.foot);
    for i in 0..s.px.len() as i32 {
        let (x, y) = ((i % w - foot.0) as f32, (foot.1 - i / w) as f32);
        if y > tall * 0.80
            + slant * (x - lean)
            + tall * 0.24 * (hash((x / 2.6).floor() as i32, 1, seed) - 0.5)
        {
            s.px[i as usize].0 = f32::MIN;
        }
    }
    colour(&mut s, (0.30, 0.03), seed);
    s
}
/// A trunk of stone on the ground, broken into blocks as if somebody had sawn it.
fn log(long: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let r = long * dice.from(0.055, 0.085) + 0.8;
    let mut s = Sprite::new(long * 0.62, r * 3.4, r + 2.0);
    let side = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
    let mut x = -long * 0.5;
    while x < long * 0.5 {
        let part = r * dice.from(1.2, 4.6);
        let (tilt, up) = (dice.swing() * r * 0.35, r * dice.from(0.72, 0.95));
        let (thick, z) = (r * lerp(1.1, 0.72, x / long + 0.5), dice.swing() * r * 0.6);
        let (a, b) = ([x * side, up - tilt, z], [(x + part) * side, up + tilt, z]);
        limb(&mut s, (a, thick), (b, thick * 0.96), (x + long, 400.0), Bark::Dead, [1.0; 3], seed);
        // Its western or eastern end shows the rings.
        let end = if side > 0.0 { b } else { a };
        face(
            &mut s,
            [end[0].max(b[0].min(a[0])), end[1], z],
            (thick * 0.36, thick * 0.96),
            [0.8, 0.2, 0.6],
            seed + x as i32 as u32,
        );
        x += part + r * dice.from(0.25, 1.5);
    }
    colour(&mut s, (0.03, 0.34), seed);
    s
}
/// Gives wood the colours of stone, in veins along the trunk: `grain` is how fast they change to the side and upwards.
fn colour(s: &mut Sprite, grain: (f32, f32), seed: u32) {
    let vein = Noise::new(W as i32, 1.0, seed);
    let w = s.w;
    for (i, (near, d)) in s.px.iter_mut().enumerate() {
        if *near > f32::MIN && *near < 30.0 {
            let (x, y) = ((i as i32 % w) as f32 * grain.0, (i as i32 / w) as f32 * grain.1);
            let t = (vein.at(x + 40.3, y + 3.1) * 0.9 + 0.5).clamp(0.0, 0.99) * 4.0;
            let own = mix(AGATE[t as usize], AGATE[t as usize + 1], t.fract());
            let l = (d.own[0] + d.own[1] + d.own[2]) / 3.0;
            d.own = mix(rgb(132, 104, 84), own, 0.55).map(|v| v * (0.42 + 0.95 * l));
        }
    }
}
