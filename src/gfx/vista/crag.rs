//! Rock that stands out of the snow: crags of tilted slabs as frost leaves them. Every block has flat faces, there are clefts
//! between the blocks, and snow lies on all that looks up.

use super::W;
use super::base::{Noise, Rgb, hash, lerp, mix, rgb, smooth, tones};
use super::brush::Dab;
use super::tree::{Dice, EAST, SKY, Sprite, V3, WEST, dot, long, unit};
use std::f32::consts::{PI, TAU};

/// How the rock of a stretch is built. The walls far away and the crags beside us are of one piece.
#[derive(Clone, Copy)]
pub struct Build {
    /// Its darkest and its palest layer.
    pub own: [Rgb; 2],
    /// Which way its layers dip (radians, down to the east when it is more than 0), and how thick they are.
    pub dip: f32,
    pub thick: f32,
    /// How much lichen grows on it. From afar one does not see it.
    pub moss: f32,
    /// How far its snowy ledges are apart, 0 where only its tops are white.
    pub ledge: f32,
}

/// A block between clefts: all that lies on the inner side of its planes (which way each looks, how far out it is).
struct Block {
    at: V3,
    planes: [(V3, f32); 8],
}
/// What one sees of a block at a place: how far it comes towards us, which way it looks there, and how near the next edge is.
#[derive(Clone, Copy)]
struct Hit {
    z: f32,
    n: V3,
    edge: f32,
    tone: f32,
    /// Which block it is.
    id: u32,
}
impl Block {
    /// A slab `half` as wide and `deep` as deep on each side, with its top `up` over its foot. It leans with the layers.
    fn new(at: V3, half: f32, deep: f32, up: f32, dip: f32, dice: &mut Dice) -> Self {
        let turn = dice.from(0.25, 0.85) * if dice.roll() < 0.5 { -1.0 } else { 1.0 };
        let (c, s) = (dip.cos(), dip.sin());
        // Turned round its own axis first, then tilted in the picture.
        let tilt = |n: V3| unit([n[0] * c + n[1] * s, n[1] * c - n[0] * s, n[2]]);
        let round = |a: f32, up: f32| tilt([a.cos(), up, a.sin()]);
        let mid = up * 0.5;
        // The faces of a block meet its foot, so each is measured from the middle of the block.
        let face = |n: V3, far: f32| (n, far + n[1] * mid);
        let lean = dice.from(-0.05, 0.12);
        Self {
            at,
            planes: [
                face(round(turn, lean), half),
                face(round(turn + PI, 0.04), half),
                face(round(turn + PI * 0.5, dice.from(0.02, 0.14)), deep),
                face(round(turn - PI * 0.5, 0.0), deep),
                (tilt([dice.from(-0.10, 0.10), 1.0, dice.from(0.22, 0.46)]), up * c),
                // Broken corners.
                face(round(turn + PI * dice.from(0.18, 0.32), 0.1), half.hypot(deep) * dice.from(0.72, 0.92)),
                face(round(turn + PI * dice.from(0.66, 0.84), 0.2), half.hypot(deep) * dice.from(0.72, 0.92)),
                (tilt(unit([dice.swing() * 0.9, 0.9, 0.6])), (up * c).mul_add(0.9, half * 0.32)),
            ],
        }
    }
    /// A needle `up` high: its sides lean in, and it ends in a point a little off its middle. `slant` is how far it leans
    /// over to the west on each pixel of its height.
    fn needle(at: V3, half: f32, up: f32, slant: f32, dice: &mut Dice) -> Self {
        let turn = dice.from(0.0, TAU);
        let lean = half / up * dice.from(0.60, 0.98);
        let slant = slant + 0.05 * dice.swing();
        let plane = |n: V3, far: f32| {
            let n = [n[0], n[1] + slant * n[0], n[2]];
            (unit(n), far / long(n))
        };
        let mut planes = [([0.0, 1.0, 0.0], up); 8];
        for (k, p) in planes.iter_mut().enumerate() {
            *p = if k < 5 {
                let a = turn + (k as f32 + dice.from(-0.26, 0.26)) * TAU / 5.0;
                plane([a.cos(), lean, a.sin()], half * dice.from(0.80, 1.12))
            } else {
                // Its point: three faces, none like the other.
                let (a, steep) = (turn + (k as f32 + dice.from(-0.3, 0.3)) * TAU / 3.0, dice.from(1.1, 3.0));
                plane([a.cos() * steep, 1.0, a.sin() * steep], up * dice.from(0.90, 1.04))
            };
        }
        Self { at, planes }
    }
    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let (x, y) = (x - self.at[0], y - self.at[1]);
        let (mut front, mut next, mut back, mut n) = (f32::MAX, f32::MAX, f32::MIN, [0.0; 3]);
        for (k, d) in &self.planes {
            let left = d - k[0] * x - k[1] * y;
            if k[2] > 0.02 {
                let z = left / k[2];
                if z < front {
                    (next, front, n) = (front, z, *k);
                } else if z < next {
                    next = z;
                }
            } else if k[2] < -0.02 {
                back = back.max(left / k[2]);
            } else if left < 0.0 {
                return None;
            }
        }
        (front > back).then(|| Hit {
            z: front + self.at[2],
            n,
            edge: next - front,
            tone: hash(self.at[0] as i32, self.at[1] as i32, 77),
            id: (self.at[0] * 5.0) as i32 as u32,
        })
    }
}

/// Slabs side by side, the high ones behind, and what broke off them in front.
fn blocks(wide: f32, tall: f32, b: &Build, dice: &mut Dice) -> Vec<Block> {
    let mut all = Vec::new();
    let top = dice.from(-0.25, 0.25) - 0.2 * b.dip.signum();
    let mut u = -1.0;
    while u < 1.0 {
        // Broad blocks and narrow ones in turn, or it would look like masonry.
        let half = (tall * 0.11 + 3.0) * dice.from(0.45, 1.75);
        // It rises to its top, steep on the side where the layers break off, gently where they dip.
        let d: f32 = u - top;
        let run = if d * b.dip > 0.0 { 1.0 + top.abs() } else { 0.62 };
        let high = tall * (1.0 - (d.abs() / run).min(1.0).powf(1.25)).max(0.10) * dice.from(0.70, 1.06);
        let deep = half * dice.from(0.7, 1.5);
        all.push(Block::new(
            [u * wide * 0.46, -14.0, dice.swing() * half - high * 0.10],
            half,
            deep,
            high + 14.0,
            b.dip * dice.from(0.8, 1.2),
            dice,
        ));
        u += half / wide * dice.from(1.7, 3.6);
    }
    let n = (wide / (tall * 0.20 + 5.0)).ceil().max(3.0) as i32;
    for _ in 0..n {
        let (x, up) = (dice.from(-0.54, 0.54) * wide, tall * dice.from(0.08, 0.26) + 2.0);
        let half = up * dice.from(0.6, 1.2);
        all.push(Block::new(
            [x, -10.0, tall * 0.16 + half * 0.6],
            half,
            half,
            up + 10.0,
            b.dip * dice.from(0.2, 1.4) + dice.swing() * 0.3,
            dice,
        ));
    }
    all
}

/// A crag `wide` and `tall` art pixels large.
pub fn crag(wide: f32, tall: f32, b: &Build, seed: u32) -> Sprite {
    let blocks = blocks(wide, tall, b, &mut Dice::new(seed));
    carve(&blocks, Sprite::new(wide * 0.72 + tall * 0.45, tall * 1.14 + 2.0, 6.0), b, seed)
}

/// How far the feet of needles reach into the ground they stand on: it falls away beside them.
const DOWN: f32 = 44.0;

/// A fin of needles: granite that split along upright joints. One leads, and from it the crest sinks in steps, quickly on one
/// side and slowly on the other, down to the wall that all of them stand on.
pub fn needles(wide: f32, tall: f32, b: &Build, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    // They all lean one way, as the layers do. Dead upright they would look like the towers of a town.
    let slant = dice.from(0.0, 0.08) * b.dip.signum();
    let mut all = Vec::new();
    let mut put = |dice: &mut Dice, x: f32, z: f32, half: f32, high: f32| {
        all.push(Block::needle([x, -DOWN, z], half, high + DOWN, slant, dice));
    };
    let (at, lead, quick) = (dice.from(-0.18, 0.18) * wide, tall * dice.from(0.21, 0.30), dice.roll() < 0.5);
    put(&mut dice, at, 0.0, lead, tall);
    for side in [-1.0, 1.0] {
        let (mut x, mut last, mut high) = (at, lead, tall);
        while (x - at).abs() < wide * 0.5 && high > 16.0 {
            high = (high * if (side > 0.0) == quick { dice.from(0.45, 0.85) } else { dice.from(0.56, 1.18) })
                .min(tall * 0.94);
            let half = high * dice.from(0.13, 0.30) + 3.0;
            x += side * (last * 0.70 + half * 0.75) * dice.from(0.70, 1.45);
            let z = dice.swing() * lead * 0.5;
            put(&mut dice, x, z, half * 1.25, high);
            // The rock behind them is one wall: the notches between them do not reach down to the ground.
            let (broad, up) = (half * dice.from(2.0, 2.9), high * dice.from(0.58, 0.84));
            put(&mut dice, x - side * half * 0.6, z - half * 1.4, broad, up);
            // A splinter leans against it.
            if dice.roll() < 0.55 {
                let (off, thin, up) = (
                    x - side * half * dice.from(0.7, 1.1),
                    half * dice.from(0.35, 0.6),
                    high * dice.from(0.66, 1.0),
                );
                put(&mut dice, off, z + half * 0.5, thin, up);
            }
            last = half;
        }
    }
    for _ in 0..5 {
        let (x, z) = (at + dice.swing() * wide * 0.42, lead * dice.from(0.2, 0.8));
        let (half, up) = (wide * dice.from(0.09, 0.17) + 8.0, tall * dice.from(0.18, 0.42));
        put(&mut dice, x, z, half, up);
    }
    // Its cracks stand nearly upright.
    let split = Build { dip: 1.35 * b.dip.signum(), thick: 8.0, moss: 0.0, ledge: 23.0, ..*b };
    carve(&all, Sprite::new(wide * 0.62 + tall * 0.45, tall * 1.06 + 2.0, DOWN - 2.0), &split, seed)
}

/// Sets down what one sees of the blocks, with the light on each face and the shade they throw on each other.
fn carve(blocks: &[Block], mut s: Sprite, b: &Build, seed: u32) -> Sprite {
    let ((w, h), foot) = ((s.w, s.h), s.foot);
    let jag = Noise::new(420, 5.0, seed);
    let place = |i: i32| ((i % w - foot.0) as f32, (foot.1 - i / w) as f32);
    let body: Vec<Option<Hit>> = (0..w * h)
        .map(|i| {
            let (x, y) = place(i);
            // No edge of it runs dead straight.
            let (x, y) = (x + 1.1 * jag.at(x + 900.0, y), y + 1.1 * jag.at(x + 1500.0, y));
            blocks.iter().filter_map(|b| b.hit(x, y)).max_by(|a, b| a.z.total_cmp(&b.z))
        })
        .collect();
    let z = |x: i32, y: i32| {
        if (0..w).contains(&x) && (0..h).contains(&y) {
            body[(y * w + x) as usize].map_or(f32::MIN, |h| h.z)
        } else {
            f32::MIN
        }
    };
    let grain = Grain::new(b, seed);
    for (i, hit) in body.iter().enumerate() {
        let Some(hit) = hit else { continue };
        let (x, y) = place(i as i32);
        let (c, r) = (i as i32 % w, i as i32 / w);
        // What stands towards the light keeps it off.
        let past = |l: V3| {
            [1.5f32, 3.0, 5.0, 8.0, 12.0, 18.0].into_iter().fold(1.0f32, |left, k| {
                let over = z(c + (l[0] * k).round() as i32, r - (l[1] * k).round() as i32) - hit.z - l[2] * k;
                left.min(1.0 - smooth(0.0, 2.5, over))
            })
        };
        s.put(i, hit.z, grain.paint(hit, (x, y), [past(WEST), past(EAST), past(SKY)]));
    }
    s
}

/// The skin of the rock: its layers, its cracks and the lichen on it.
struct Grain<'a> {
    b: &'a Build,
    fine: Noise,
    stain: Noise,
    seed: u32,
}
impl<'a> Grain<'a> {
    const fn new(b: &'a Build, seed: u32) -> Self {
        Self { b, fine: Noise::new(460, 5.0, seed ^ 3), stain: Noise::new(110, 16.0, seed ^ 5), seed }
    }
    /// Far away it is painted white at once: on what is not too steep, and on broken ledges that slant across the faces. None
    /// of them goes all the way round.
    fn white(&self, hit: &Hit, x: f32, y: f32) -> f32 {
        let lie = (y + 0.4 * x * self.b.dip.signum() + 9.0 * self.stain.at(x + 700.0, y)) / self.b.ledge
            + hash(hit.id as i32, 4, self.seed);
        let shelf = lie - lie.floor()
            < 0.75 * (self.stain.rough(x + 200.0, lie.floor() * 61.0 + 30.0 * hit.tone, 2) - 0.14);
        let drift = 0.60 * self.stain.rough(x + 1200.0, y * 1.4, 3);
        smooth(0.50, 0.58, hit.n[1] + drift).max(f32::from(u8::from(shelf)))
    }
    fn paint(&self, hit: &Hit, (x, y): (f32, f32), [west, east, sky]: [f32; 3]) -> Dab {
        let at = (x + 600.0).rem_euclid(W as f32);
        let fine = self.fine.rough(at, y + 40.0, 2);
        // The layers run through the whole crag, whatever block they are in.
        let lie = (y * self.b.dip.cos() + x * self.b.dip.sin()) / self.b.thick + 0.5 * self.stain.at(at, y);
        let (bed, into) = (hash(lie.floor() as i32, 1, self.seed), lie - lie.floor());
        let gap = if into < 0.8 / self.b.thick
            && hash(lie.floor() as i32, 2, self.seed.wrapping_add(hit.id)) < 0.34
            && hit.n[1] < 0.6
        {
            0.66
        } else {
            1.0
        };
        let own = mix(
            self.b.own[0],
            self.b.own[1],
            (0.20 + 0.50 * bed + 0.25 * hit.tone + 0.35 * fine).clamp(0.0, 1.0),
        );
        let own = mix(
            own,
            rgb(142, 134, 88),
            0.55 * self.b.moss * smooth(0.16, 0.42, self.stain.rough(at + 300.0, y, 2)),
        );
        let worn = gap * (1.0 + if hit.edge < 1.2 { 0.16 } else { 0.0 } + 0.14 * fine + 0.12 * (bed - 0.5));
        let foot = lerp(0.72, 1.0, smooth(0.0, 9.0, y));
        let on = |l: V3, past: f32| {
            let v = 0.05
                + 0.27 * (0.35 + 0.65 * sky) * (0.6 + 0.4 * hit.n[1])
                + 0.76 * dot(hit.n, l).max(0.0) * past;
            tones((v * worn * foot).clamp(0.0, 1.0), 9.0, 0.0)
        };
        let (lies, own) = if self.b.ledge > 0.0 {
            let lies = self.white(hit, at, y);
            (lies, mix(own, rgb(208, 214, 224), lies))
        } else {
            (smooth(0.54, 0.66, hit.n[1] + 0.10 * fine), own)
        };
        Dab { own, west: on(WEST, west), east: on(EAST, east), snow: lies.max(0.25), leaf: 0.0 }
    }
}
