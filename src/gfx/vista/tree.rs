//! Trees, each one grown by itself: boughs reach out from the trunk to where there is light, carry clumps of leaves, and
//! the light finds its way through the leaves. No two are alike.

use super::base::{Rgb, hash, lerp, mix, rgb, smooth, tones};
use super::brush::{Behind, Dab, Falls};
use super::relief::LAMP;
use std::f32::consts::{PI, TAU};

/// A place in a tree: right, up, towards us.
pub type V3 = [f32; 3];

pub fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn mul(a: V3, k: f32) -> V3 {
    a.map(|v| v * k)
}
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn long(a: V3) -> f32 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3) -> V3 {
    mul(a, 1.0 / long(a).max(1e-5))
}
pub fn between(a: V3, b: V3, t: f32) -> V3 {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}

/// Where the light comes from: the west, the east, the open sky.
pub const WEST: V3 = [-LAMP[0], LAMP[1], LAMP[2]];
pub const EAST: V3 = LAMP;
pub const SKY: V3 = [0.0, 0.88, 0.475];

/// A row of dice that always fall the same way.
pub struct Dice {
    seed: u32,
    n: i32,
}
impl Dice {
    pub fn new(seed: u32) -> Self {
        Self { seed: seed.wrapping_mul(7919).wrapping_add(13), n: 0 }
    }
    pub fn roll(&mut self) -> f32 {
        self.n += 1;
        hash(self.n, 17, self.seed)
    }
    pub fn from(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.roll())
    }
    /// From -1 to 1, most often near 0.
    pub fn swing(&mut self) -> f32 {
        self.roll() + self.roll() - 1.0
    }
}

// ---------------- A sprite with depth ----------------

/// One thing by itself, with the depth of each art pixel, so that its parts hide one another as they should.
#[derive(Clone)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    /// Column and row of its foot.
    pub foot: (i32, i32),
    pub px: Vec<(f32, Dab)>,
}
impl Sprite {
    /// Room for a thing that reaches `side` to the left and right of its foot, `up` over it and `down` under it.
    pub fn new(side: f32, up: f32, down: f32) -> Self {
        let (side, up, down) = (side.ceil() as i32 + 1, up.ceil() as i32 + 1, down.ceil() as i32 + 1);
        let (w, h) = (side * 2 + 1, up + down + 1);
        Self { w, h, foot: (side, up), px: vec![(f32::MIN, Dab::default()); (w * h) as usize] }
    }
    /// The art pixels around a place, as column, row and offset from it.
    pub fn around(&self, at: V3, rx: f32, ry: f32) -> impl Iterator<Item = (usize, f32, f32)> + use<> {
        let (cx, cy) = (self.foot.0 as f32 + 0.5 + at[0], self.foot.1 as f32 + 0.5 - at[1]);
        let (x0, x1) = (((cx - rx).floor() as i32).max(0), ((cx + rx).ceil() as i32).min(self.w - 1));
        let (y0, y1) = (((cy - ry).floor() as i32).max(0), ((cy + ry).ceil() as i32).min(self.h - 1));
        let w = self.w;
        (y0..=y1).flat_map(move |y| {
            (x0..=x1).map(move |x| ((y * w + x) as usize, x as f32 + 0.5 - cx, cy - y as f32 - 0.5))
        })
    }
    /// Neighbours leave `left` of the light (from west, from east) to its lower boughs. Its top stands in the sun.
    pub fn crowded(mut self, left: (f32, f32)) -> Self {
        let (w, high) = (self.w as usize, self.foot.1.max(1) as f32);
        for (i, (_, d)) in self.px.iter_mut().enumerate() {
            let free = smooth(0.35, 0.90, 1.0 - (i / w) as f32 / high);
            d.west *= lerp(left.0, 1.0, free);
            d.east *= lerp(left.1, 1.0, free);
        }
        self
    }
    /// The wind bends it: its top stands `by` art pixels further to the east, its foot stays where it is.
    pub fn blown(self, by: f32) -> Self {
        let far = by.abs().ceil() as i32;
        let mut s = Self {
            w: self.w + 2 * far,
            h: self.h,
            foot: (self.foot.0 + far, self.foot.1),
            px: vec![(f32::MIN, Dab::default()); ((self.w + 2 * far) * self.h) as usize],
        };
        for y in 0..self.h {
            let up = ((self.foot.1 - y) as f32 / self.foot.1.max(1) as f32).max(0.0);
            let to = far + (by * up.powf(1.6)).round() as i32;
            let (from, at) = ((y * self.w) as usize, (y * s.w + to) as usize);
            s.px[at..at + self.w as usize].copy_from_slice(&self.px[from..from + self.w as usize]);
        }
        s
    }
    /// In the wind only the upper side of its boughs keeps snow.
    pub fn shaken(mut self) -> Self {
        for (_, d) in &mut self.px {
            d.snow *= 0.62;
        }
        self
    }
    pub fn put(&mut self, i: usize, z: f32, d: Dab) {
        if z > self.px[i].0 {
            self.px[i] = (z, d);
        }
    }

    /// A line of wood one art pixel wide that only a bare tree shows (see `kept`). Fine twigs end before they run into
    /// others: one more would only make a lump. Says whether it got to its end.
    fn twig(&mut self, (a, b): (V3, V3), behind: Behind, own: Rgb, light: f32) -> bool {
        let n = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil().max(1.0);
        let mut last = [(i32::MIN, i32::MIN); 2];
        for k in 0..=n as i32 {
            let p = between(a, b, k as f32 / n);
            let x = (self.foot.0 as f32 + 0.5 + p[0]).floor() as i32;
            let y = (self.foot.1 as f32 + 0.5 - p[1]).floor() as i32;
            if !(0..self.w).contains(&x) || !(0..self.h).contains(&y) {
                return false;
            }
            let near = |(dx, dy): (i32, i32)| {
                let (x, y) = (x + dx, y + dy);
                (0..self.w).contains(&x)
                    && (0..self.h).contains(&y)
                    && !last.contains(&(x, y))
                    && self.px[(y * self.w + x) as usize].0 > f32::MIN
            };
            let round = [(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];
            if behind == Behind::Twig && k > 1 && round.into_iter().filter(|at| near(*at)).count() > 1 {
                return false;
            }
            let d = Dab { own, west: light, east: light, snow: 0.2, leaf: 0.0 };
            self.put((y * self.w + x) as usize, p[2], Dab { leaf: Falls::of(d, behind).mark(), ..d });
            last = [(x, y), last[0]];
        }
        true
    }
    /// Every leaf of it, and every gap between them, takes on what the same tree shows there without leaves.
    fn kept(mut self, bare: &Self) -> Self {
        for ((near, d), (there, wood)) in self.px.iter_mut().zip(&bare.px) {
            let mark = Falls::read(d.leaf);
            if *there > f32::MIN && (mark.is_some() || *near == f32::MIN) {
                let seen = Falls::read(wood.leaf).unwrap_or_else(|| Falls::of(*wood, Behind::Wood));
                d.leaf = Falls { red: mark.is_some_and(|m| m.red), ..seen }.mark();
            }
        }
        self
    }

    /// One spray of leaves: a small ragged patch in one tone, its edge towards the light a little brighter.
    pub fn spray(&mut self, p: V3, size: (f32, f32), ragged: f32, d: Dab, k: i32) {
        for (i, dx, dy) in self.around(p, size.0 + 0.5, size.1 + 0.5) {
            let (u, v) = (dx / size.0, dy / size.1);
            if u * u + v * v + hash(i as i32, k, 91) * ragged > 1.0 {
                continue;
            }
            let mut d = d;
            if size.0 > 1.4 {
                let (up, side) = (0.09 * v, 0.07 * u);
                d.west = (d.west + up - side).clamp(0.02, 1.0);
                d.east = (d.east + up + side).clamp(0.02, 1.0);
            }
            self.put(i, p[2], d);
        }
    }
}

// ---------------- Leaves ----------------

/// A clump of leaves at the end of a twig, and the middle of the bough it belongs to.
#[derive(Clone, Copy)]
pub struct Clump {
    pub at: V3,
    pub r: f32,
    pub bough: V3,
}

/// All leaves of a tree or a bush.
pub struct Leaves {
    pub clumps: Vec<Clump>,
    /// Middle of the crown, half its width and half its height.
    pub mid: V3,
    pub half: (f32, f32),
    /// How flat the clumps are, 1 for a ball.
    pub flat: f32,
    /// How much light one clump keeps back.
    pub thick: f32,
}

/// How leaves look: their colours from old and shaded to young and sunny, the size of one spray of them, how ragged it is,
/// how far it hangs, how readily they take snow and turn with the year.
#[derive(Clone, Copy)]
pub struct Leaf {
    pub deep: Rgb,
    pub own: Rgb,
    pub young: Rgb,
    pub wide: f32,
    pub tall: f32,
    pub ragged: f32,
    pub turn: f32,
}

/// `Leaf::turn` of leaves that have the colours of autumn all year. They fall like the others and do not turn any further.
pub const RED: f32 = 0.99;

impl Leaf {
    fn falls(&self) -> bool {
        self.turn >= RED
    }
    /// What the year does to it, for `Dab::leaf`.
    fn mark(&self) -> f32 {
        if self.falls() { Falls { red: self.turn < 1.0, ..Falls::default() }.mark() } else { self.turn }
    }
}

/// Light that finds its way to a place: from the west, from the east, from the open sky.
pub type Beams = [f32; 3];

impl Leaves {
    /// The share of light from `l` that finds its way to `p`, past every clump but `own`.
    fn through(&self, p: V3, l: V3, thick: f32, own: usize) -> f32 {
        let q = 1.0 / self.flat;
        let l = [l[0], l[1] * q, l[2]];
        let ll = dot(l, l);
        let mut way = 0.0;
        for (i, c) in self.clumps.iter().enumerate() {
            let d = [c.at[0] - p[0], (c.at[1] - p[1]) * q, c.at[2] - p[2]];
            let b = dot(d, l);
            let k = b * b - ll * (dot(d, d) - c.r * c.r);
            if k > 0.0 && i != own {
                let s = k.sqrt();
                if b + s > 0.0 {
                    way += (b + s - (b - s).max(0.0)) / (ll * c.r);
                }
            }
        }
        (-way * thick).exp()
    }
    /// The light at a place among the leaves.
    pub fn beams(&self, p: V3, own: usize) -> Beams {
        [
            self.through(p, WEST, self.thick, own),
            self.through(p, EAST, self.thick, own),
            self.through(p, SKY, self.thick * 0.55, own),
        ]
    }

    /// Paints the sprays of leaves on every clump.
    pub fn paint(&self, s: &mut Sprite, leaf: &Leaf, beams: &[Beams], seed: u32) {
        let mut dice = Dice::new(seed);
        let lean = (self.half.0.max(1.0), self.half.1.max(1.0));
        // Near by one sees single sprays, far away only the body of the crown.
        let near = smooth(1.7, 3.4, leaf.wide);
        let (body, spread) = (lerp(0.95, 0.40, near), lerp(0.30, 0.55, near));
        for (k, c) in self.clumps.iter().enumerate() {
            let n = (c.r * c.r * self.flat.sqrt() * 9.0 / (leaf.wide * leaf.tall)).ceil().max(3.0) as i32;
            for _ in 0..n {
                // A place on the side of the clump that we see, more of them above than below.
                let (a, y) = (dice.from(0.0, TAU), dice.from(-0.75, 1.0));
                let q = (1.0 - y * y).sqrt();
                let m = [a.cos() * q, y, a.sin() * q];
                if m[2] < -0.45 {
                    continue;
                }
                let out = c.r * dice.from(0.72, 1.12);
                let p = add(c.at, [m[0] * out, m[1] * out * self.flat, m[2] * out]);
                let hull = [
                    (p[0] - self.mid[0]) / lean.0,
                    (p[1] - self.mid[1]) / lean.1,
                    (p[2] - self.mid[2]) / lean.0,
                ];
                let bough = unit(sub(p, c.bough));
                let face = unit(std::array::from_fn(|i| hull[i] * body + bough[i] * 0.45 + m[i] * spread));
                // What the clump itself keeps back on its far side.
                let past = |l: V3, thick: f32| (-2.0 * thick * (-dot(m, l)).max(0.0)).exp();
                let sky = beams[k][2] * past(SKY, self.thick * 0.55);
                let side = |l: V3, beam: f32| {
                    0.06 + 0.24 * sky
                        + 0.76 * (dot(face, l) * 0.76 + 0.24).max(0.0) * beam * past(l, self.thick)
                };
                let (w, e) = (side(WEST, beams[k][0]), side(EAST, beams[k][1]));
                let shift = (dice.roll() - 0.5) * lerp(0.03, 0.10, near);
                // Young leaves stand outside and high, old ones in the shade.
                let age = 0.5 * (hull[1] + 1.0) * 0.5
                    + 0.5 * long(hull).min(1.0)
                    + (dice.roll() - 0.5) * lerp(0.12, 0.5, near);
                let own = if age < 0.5 {
                    mix(leaf.deep, leaf.own, age * 2.0)
                } else {
                    mix(leaf.own, leaf.young, age * 2.0 - 1.0)
                };
                let d = Dab {
                    own,
                    west: tones(w + shift, 7.0, 0.0),
                    east: tones(e + shift, 7.0, 0.0),
                    snow: 0.35 + 0.6 * m[1].max(0.0),
                    leaf: leaf.mark(),
                };
                let size = dice.from(0.75, 1.3);
                s.spray(p, (leaf.wide * 0.5 * size, leaf.tall * 0.5 * size), leaf.ragged, d, k as i32);
            }
        }
    }
}

// ---------------- Wood ----------------

/// A joint of the wood: where it is, which joint it grows from, how far it is from the ground along the wood, and how
/// much it has to carry.
#[derive(Clone, Copy)]
struct Joint {
    at: V3,
    from: usize,
    way: f32,
    load: f32,
    /// The clump it grows to.
    to: usize,
}

/// Trunk, boughs and twigs. Joint 0 is the foot of the trunk.
pub struct Wood {
    joints: Vec<Joint>,
    trunk: usize,
}

/// How bark looks.
#[derive(Clone, Copy, PartialEq)]
pub enum Bark {
    /// Deep cracks along the trunk.
    Oak,
    /// Smooth and grey.
    Beech,
    /// White with dark scars.
    Birch,
    /// Plates, red higher up.
    Pine,
    /// Grey and scaly.
    Fir,
    /// Bleached wood without bark.
    Dead,
}

impl Wood {
    /// A trunk through the given places.
    fn new(trunk: &[V3]) -> Self {
        let mut joints = vec![Joint { at: trunk[0], from: 0, way: 0.0, load: 0.0, to: usize::MAX }];
        for (k, p) in trunk.iter().enumerate().skip(1) {
            joints.push(Joint {
                at: *p,
                from: k - 1,
                way: joints[k - 1].way + long(sub(*p, trunk[k - 1])),
                load: 0.0,
                to: usize::MAX,
            });
        }
        Self { trunk: joints.len(), joints }
    }
    /// Grows a bough to `to` from wherever the way is shortest, and lets it carry `load`.
    fn reach(&mut self, (goal, c): (usize, &Clump), crook: f32, low: usize, dice: &mut Dice) {
        let (to, load) = (c.at, c.r * c.r);
        let cost = |j: &Joint| {
            let d = sub(to, j.at);
            // Boughs seldom grow downwards or straight back.
            long(d) + 0.35 * j.way + (-d[1]).max(0.0) * 1.6
        };
        let best = (low..self.joints.len())
            .min_by(|a, b| cost(&self.joints[*a]).total_cmp(&cost(&self.joints[*b])))
            .unwrap_or(0);
        let start = self.joints[best].at;
        let d = sub(to, start);
        let far = long(d);
        let steps = (far / 6.0).ceil().clamp(1.0, 6.0) as i32;
        let mut from = best;
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            // First outwards, then up to the light.
            let rise = d[1] * (t * t * 0.5 + t * 0.5) - (t * (1.0 - t)) * far * 0.10;
            let shake = if k == steps { 0.0 } else { crook * far * 0.12 };
            let at = [
                start[0] + d[0] * t + dice.swing() * shake,
                start[1] + rise + dice.swing() * shake,
                start[2] + d[2] * t + dice.swing() * shake,
            ];
            let way = self.joints[from].way + long(sub(at, self.joints[from].at));
            self.joints.push(Joint { at, from, way, load: 0.0, to: goal });
            from = self.joints.len() - 1;
        }
        let mut j = from;
        while j != 0 {
            self.joints[j].load += load;
            j = self.joints[j].from;
        }
        self.joints[0].load += load;
    }
    /// Half the thickness of the wood just below a joint: as much wood as all it carries needs.
    fn half(&self, j: usize, base: f32) -> f32 {
        let all = self.joints[0].load.max(1e-3);
        base * (self.joints[j].load / all).powf(0.46)
    }

    /// Paints the wood. `base` is half the thickness of the trunk, `leaves` throw their shade on it.
    fn paint(&self, s: &mut Sprite, base: f32, bark: Bark, leaves: &Leaves, beams: &[Beams], seed: u32) {
        let tall = self.joints.iter().map(|j| j.at[1]).fold(1.0, f32::max);
        for k in 1..self.joints.len() {
            let (a, b) = (self.joints[self.joints[k].from], self.joints[k]);
            let on_trunk = k < self.trunk;
            let mut ra = self.half(self.joints[k].from, base).min(if on_trunk {
                f32::MAX
            } else {
                self.half(k, base) * 1.25
            });
            let mut rb = self.half(k, base);
            if on_trunk {
                // The foot of the trunk spreads.
                let foot = |y: f32| 1.0 + 0.75 * (-y / (base * 2.4)).exp();
                (ra, rb) = (ra * foot(a.at[1]), rb * foot(b.at[1]));
            }
            if rb < 0.24 {
                continue;
            }
            // A bough is about as light as the leaves it carries.
            let light = if on_trunk {
                leaves.beams(between(a.at, b.at, 0.5), usize::MAX)
            } else {
                beams[b.to].map(|v| v * 0.9)
            };
            limb(s, (a.at, ra), (b.at, rb), (a.way, tall), bark, light, seed);
        }
    }

    /// What only a bare tree shows: every bough goes on as thin wood and ends in a spray of twigs where its leaves were.
    fn twigs(&self, s: &mut Sprite, base: f32, bark: Bark, leaves: &Leaves, beams: &[Beams], seed: u32) {
        let mut dice = Dice::new(seed);
        let tall = self.joints.iter().map(|j| j.at[1]).fold(1.0, f32::max);
        for (k, b) in self.joints.iter().enumerate().skip(self.trunk) {
            let (a, clump) = (&self.joints[b.from], &leaves.clumps[b.to]);
            let own = skin(bark, 0.0, b.way, 0.5, b.at[1], tall, seed).0;
            let light = 0.30 + 0.35 * beams[b.to][2];
            if self.half(k, base) < 0.24 {
                s.twig((a.at, b.at), Behind::Wood, own, light);
            }
            if b.at != clump.at {
                continue;
            }
            let way = unit(add(unit(sub(b.at, a.at)), mul(unit(sub(b.at, clump.bough)), 0.8)));
            for _ in 0..4 {
                let to = |way: V3, bent: f32, dice: &mut Dice| {
                    unit(std::array::from_fn(|i| {
                        way[i] + dice.swing() * bent + if i == 1 { 0.22 } else { 0.0 }
                    }))
                };
                let (one, r) = (to(way, 0.95, &mut dice), clump.r * dice.from(0.55, 0.85));
                let knee = add(b.at, mul(one, r));
                if !s.twig((b.at, knee), Behind::Twig, own, light) {
                    continue;
                }
                for _ in 0..2 {
                    let end = add(knee, mul(to(one, 0.70, &mut dice), r * dice.from(0.6, 1.0)));
                    s.twig((knee, end), Behind::Twig, own, light);
                }
            }
        }
    }
}

/// One stretch of wood, round, with the shade of the leaves on it.
pub fn limb(
    s: &mut Sprite,
    (a, ra): (V3, f32),
    (b, rb): (V3, f32),
    (way, tall): (f32, f32),
    bark: Bark,
    [sw, se, sky]: Beams,
    seed: u32,
) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let flat = (dx * dx + dy * dy).sqrt().max(1e-3);
    let far = long(sub(b, a));
    let mid = between(a, b, 0.5);
    let r = ra.max(rb).max(0.5);
    for (i, px, py) in s.around(mid, dx.abs() * 0.5 + r + 0.5, dy.abs() * 0.5 + r + 0.5) {
        let (x, y) = (px + mid[0] - a[0], py + mid[1] - a[1]);
        let t = ((x * dx + y * dy) / (flat * flat)).clamp(0.0, 1.0);
        let r = lerp(ra, rb, t).max(0.5);
        let (ox, oy) = (x - dx * t, y - dy * t);
        let d = (ox * ox + oy * oy).sqrt();
        if d > r {
            continue;
        }
        // Across the limb from its left (or lower) side to the other.
        let u = ((x * dy - y * dx) / flat / r).clamp(-1.0, 1.0);
        let round = (1.0 - u * u).sqrt();
        let n = [u * dy / flat, -u * dx / flat, round];
        let (own, dent) = skin(bark, u, way + far * t, r, a[1] + dy * t, tall, seed);
        let side = |l: V3, through: f32| {
            (0.07 + 0.24 * sky * (0.6 + 0.4 * n[1].max(0.0)) + 0.66 * dot(n, l).max(0.0) * through) * dent
        };
        let d = Dab {
            own,
            west: tones(side(WEST, sw), 7.0, 0.1),
            east: tones(side(EAST, se), 7.0, 0.1),
            // Snow lies on the upper side, all along a bough.
            snow: 0.25 + 0.75 * smooth(0.0, 0.6, n[1]),
            leaf: 0.0,
        };
        s.put(i, lerp(a[2], b[2], t) + r * round, d);
    }
}

/// Colour of the bark at a place of a limb, and how much of the light its cracks swallow.
fn skin(bark: Bark, u: f32, way: f32, r: f32, y: f32, tall: f32, seed: u32) -> (Rgb, f32) {
    let across = (u.asin() / PI * r * 2.6).floor() as i32;
    let cell = |high: f32, salt: u32| {
        hash(across, ((way + 9.0 * hash(across, 3, seed + salt)) / high).floor() as i32, seed + salt)
    };
    let thin = r < 1.6;
    match bark {
        Bark::Oak => {
            let own = mix(rgb(96, 84, 70), rgb(122, 108, 88), cell(9.0, 1));
            let moss = smooth(16.0, 2.0, y) * cell(5.0, 2);
            (mix(own, rgb(92, 104, 52), moss * 0.7), if !thin && cell(7.0, 3) < 0.36 { 0.62 } else { 1.0 })
        }
        Bark::Beech => {
            let own = mix(rgb(118, 116, 108), rgb(142, 138, 126), cell(12.0, 1));
            let moss = smooth(12.0, 2.0, y) * cell(6.0, 2);
            (mix(own, rgb(96, 108, 62), moss * 0.6), if !thin && cell(4.0, 3) < 0.10 { 0.78 } else { 1.0 })
        }
        Bark::Birch => {
            let old = smooth(tall * 0.16, tall * 0.03, y);
            let band = hash((way / 2.2).floor() as i32, 5, seed);
            let scar =
                hash((u * 1.6 + 7.0).floor() as i32, (way / 2.2).floor() as i32, seed + 4) < 0.24 + old * 0.4;
            let own = mix(rgb(206, 204, 194), rgb(184, 178, 166), band);
            let own = mix(own, rgb(84, 74, 66), old * 0.6);
            if scar && r > 0.8 {
                (rgb(70, 64, 60), 0.8)
            } else if thin {
                (mix(own, rgb(96, 78, 70), smooth(1.3, 0.6, r)), 1.0)
            } else {
                (own, 1.0)
            }
        }
        Bark::Pine => {
            let red = smooth(tall * 0.30, tall * 0.62, y);
            let own = mix(
                mix(rgb(104, 86, 74), rgb(126, 106, 90), cell(6.0, 1)),
                mix(rgb(158, 100, 62), rgb(176, 118, 74), cell(6.0, 1)),
                red,
            );
            (own, if !thin && cell(5.0, 3) < 0.30 { lerp(0.6, 0.82, red) } else { 1.0 })
        }
        Bark::Fir => {
            let own = mix(rgb(92, 78, 68), rgb(114, 98, 84), cell(4.0, 1));
            (own, if !thin && cell(3.0, 3) < 0.26 { 0.72 } else { 1.0 })
        }
        Bark::Dead => {
            let own = mix(rgb(140, 132, 120), rgb(168, 160, 146), cell(14.0, 1));
            (own, if !thin && cell(16.0, 3) < 0.25 { 0.6 } else { 1.0 })
        }
    }
}

// ---------------- Kinds of trees ----------------

/// How a kind of tree grows. Lengths are shares of its height, pairs are the least and the most.
#[derive(Clone, Copy)]
pub struct Habit {
    /// Where the crown begins, and half its width.
    pub stem: (f32, f32),
    pub wide: (f32, f32),
    /// Where the crown is widest (0 below, 1 on top), and how pointed it is (0.5 round, 1 a cone on both ends).
    pub waist: f32,
    pub point: f32,
    /// How many boughs, how large one is against half the width of the crown, how many clumps it carries.
    pub boughs: (f32, f32),
    pub bough: f32,
    pub clumps: f32,
    /// Size of a clump against the height of the tree, and how flat it is.
    pub clump: f32,
    pub flat: f32,
    /// How far up the trunk goes on through the crown, how crooked wood grows, how far the tree leans.
    pub leader: f32,
    pub crook: f32,
    pub lean: f32,
    /// Half the thickness of the trunk.
    pub trunk: f32,
    pub bark: Bark,
    /// How much light a clump keeps back.
    pub thick: f32,
}

pub const OAK: Habit = Habit {
    stem: (0.20, 0.34),
    wide: (0.40, 0.56),
    waist: 0.44,
    point: 0.50,
    boughs: (7.0, 11.0),
    bough: 0.46,
    clumps: 9.0,
    clump: 0.066,
    flat: 0.74,
    leader: 0.45,
    crook: 1.0,
    lean: 0.10,
    trunk: 0.040,
    bark: Bark::Oak,
    thick: 0.62,
};
pub const BEECH: Habit = Habit {
    stem: (0.24, 0.42),
    wide: (0.28, 0.38),
    waist: 0.46,
    point: 0.62,
    boughs: (8.0, 12.0),
    bough: 0.52,
    clumps: 8.0,
    clump: 0.058,
    flat: 0.70,
    leader: 0.72,
    crook: 0.6,
    lean: 0.05,
    trunk: 0.032,
    bark: Bark::Beech,
    thick: 0.70,
};
pub const BIRCH: Habit = Habit {
    stem: (0.26, 0.40),
    wide: (0.17, 0.25),
    waist: 0.40,
    point: 0.85,
    boughs: (9.0, 14.0),
    bough: 0.52,
    clumps: 5.0,
    clump: 0.044,
    flat: 0.95,
    leader: 0.90,
    crook: 0.5,
    lean: 0.10,
    trunk: 0.018,
    bark: Bark::Birch,
    thick: 0.45,
};
pub const PINE: Habit = Habit {
    stem: (0.52, 0.66),
    wide: (0.18, 0.30),
    waist: 0.52,
    point: 0.55,
    boughs: (6.0, 9.0),
    bough: 0.50,
    clumps: 6.0,
    clump: 0.046,
    flat: 0.52,
    leader: 0.86,
    crook: 0.9,
    lean: 0.09,
    trunk: 0.024,
    bark: Bark::Pine,
    thick: 0.75,
};

/// A tree broken by age: bare, bleached, few boughs left.
pub const DEAD: Habit = Habit {
    stem: (0.30, 0.45),
    wide: (0.22, 0.36),
    waist: 0.5,
    point: 0.6,
    boughs: (4.0, 7.0),
    bough: 0.5,
    clumps: 1.6,
    clump: 0.05,
    flat: 1.0,
    leader: 0.92,
    crook: 1.6,
    lean: 0.16,
    trunk: 0.030,
    bark: Bark::Dead,
    thick: 0.0,
};
/// A stone pine at the last height where trees stand: short, thick, dense, with a top that storms have broken.
pub const ARVE: Habit = Habit {
    stem: (0.14, 0.34),
    wide: (0.20, 0.32),
    waist: 0.46,
    point: 0.62,
    boughs: (8.0, 12.0),
    bough: 0.44,
    clumps: 6.0,
    clump: 0.050,
    flat: 0.62,
    leader: 0.92,
    crook: 1.5,
    lean: 0.10,
    trunk: 0.036,
    bark: Bark::Pine,
    thick: 0.80,
};
/// A dwarf pine that creeps over the ground, wider than it is high.
pub const CREEPER: Habit = Habit {
    stem: (0.02, 0.10),
    wide: (0.85, 1.45),
    waist: 0.30,
    point: 0.5,
    boughs: (7.0, 12.0),
    bough: 0.40,
    clumps: 7.0,
    clump: 0.10,
    flat: 0.62,
    leader: 0.4,
    crook: 1.0,
    lean: 0.3,
    trunk: 0.05,
    bark: Bark::Pine,
    thick: 0.7,
};
/// Hazel, elder and other shrubs: many stems, leaves down to the ground.
pub const BUSH: Habit = Habit {
    stem: (0.02, 0.10),
    wide: (0.55, 0.95),
    waist: 0.34,
    point: 0.5,
    boughs: (5.0, 9.0),
    bough: 0.44,
    clumps: 9.0,
    clump: 0.085,
    flat: 0.80,
    leader: 0.4,
    crook: 0.8,
    lean: 0.2,
    trunk: 0.03,
    bark: Bark::Beech,
    thick: 0.6,
};

/// A tree `tall` art pixels high. One without leaves is dead.
pub fn grow(h: &Habit, leaf: Option<&Leaf>, tall: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let h = &h.seen(tall);
    let stem = tall * dice.from(h.stem.0, h.stem.1);
    let wide = tall * dice.from(h.wide.0, h.wide.1);
    let lean = dice.swing() * h.lean * tall;
    let trunk = stand_up(h, tall, lean, &mut dice);
    let leaves = crown(h, tall, stem, wide, lean, &mut dice);
    let mut wood = Wood::new(&trunk);
    let low = trunk.iter().position(|p| p[1] > stem * 0.55).unwrap_or(1).max(1);
    let mut order: Vec<(usize, &Clump)> = leaves.clumps.iter().enumerate().collect();
    let foot = [lean * 0.5, stem * 0.8, 0.0];
    order.sort_by(|a, b| long(sub(a.1.at, foot)).total_cmp(&long(sub(b.1.at, foot))));
    for c in order {
        wood.reach(c, h.crook, low, &mut dice);
    }
    let beams: Vec<Beams> = leaves.clumps.iter().enumerate().map(|(k, c)| leaves.beams(c.at, k)).collect();
    let mut s = Sprite::new(wide * 1.45 + lean.abs() + 4.0, tall * 1.06 + 4.0, tall * 0.05 + 2.0);
    let base = h.trunk * tall * dice.from(0.85, 1.2);
    wood.paint(&mut s, base, h.bark, &leaves, &beams, seed);
    let Some(leaf) = leaf else { return s };
    let bare = leaf.falls().then(|| {
        let mut bare = s.clone();
        wood.twigs(&mut bare, base, h.bark, &leaves, &beams, seed + 2);
        bare
    });
    leaves.paint(&mut s, &leaf.seen(tall), &beams, seed + 1);
    if let Some(bare) = bare { s.kept(&bare) } else { s }
}

impl Habit {
    /// How the same tree is painted at another size: far trees have fewer, larger parts.
    fn seen(&self, tall: f32) -> Self {
        let t = smooth(8.0, 95.0, tall).powf(0.7);
        let few = lerp(0.42, 1.0, t);
        Self {
            boughs: (self.boughs.0 * few, self.boughs.1 * few),
            clumps: self.clumps * lerp(0.34, 1.0, t),
            clump: self.clump * lerp(2.3, 1.0, t),
            ..*self
        }
    }
}
impl Leaf {
    /// Sprays of leaves on a tree of another size.
    fn seen(&self, tall: f32) -> Self {
        let k = lerp(0.48, 1.0, smooth(6.0, 95.0, tall).powf(0.7));
        Self { wide: self.wide * k, tall: self.tall * k, ..*self }
    }
    /// Every tree has a green of its own: `warm` from blue (-1) to yellow (1), `dark` from pale (-1) to dark (1).
    pub fn own(&self, warm: f32, dark: f32) -> Self {
        let f = |c: Rgb| {
            let k = 1.0 - 0.16 * dark;
            [c[0] * k * (1.0 + 0.13 * warm), c[1] * k * (1.0 + 0.02 * warm), c[2] * k * (1.0 - 0.14 * warm)]
        };
        Self { deep: f(self.deep), own: f(self.own), young: f(self.young), ..*self }
    }
}

/// The line of a trunk.
fn stand_up(h: &Habit, tall: f32, lean: f32, dice: &mut Dice) -> Vec<V3> {
    let n = 9;
    let bend = (dice.swing(), dice.swing());
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let y = tall * h.leader * t;
            let sway =
                tall * 0.030 * h.crook * ((t * PI * 1.3).sin() * bend.0 + (t * PI * 2.6).sin() * bend.1);
            let shake = if k == 0 { 0.0 } else { dice.swing() * tall * 0.006 * h.crook };
            [lean * h.leader * t * t.sqrt() + sway + shake, y, dice.swing() * tall * 0.01 * t]
        })
        .collect()
}

/// Where the leaves of a tree are: boughs in the shape of its crown, clumps over each of them.
fn crown(h: &Habit, tall: f32, stem: f32, wide: f32, lean: f32, dice: &mut Dice) -> Leaves {
    let deep = tall - stem;
    let up = 0.5f32.ln() / h.waist.ln();
    let girth = |t: f32| (PI * t.clamp(0.0, 1.0).powf(up)).sin().max(0.0).powf(h.point);
    let r = h.clump * tall;
    let n = dice.from(h.boughs.0, h.boughs.1).round() as i32;
    let turn = dice.from(0.0, TAU);
    let mut boughs: Vec<(V3, f32)> = Vec::new();
    for k in 0..n {
        // Boughs stand round the trunk like the leaves of a stalk, from below to the top.
        let t = ((k as f32 + dice.from(0.1, 0.9)) / n as f32).powf(0.9);
        let a = turn + k as f32 * 2.4 + dice.swing() * 0.5;
        let size = h.bough * wide * dice.from(0.72, 1.18) * lerp(1.0, 0.8, t);
        let reach = (wide * girth(lerp(0.12, 0.94, t)) - size * 0.55).max(0.0) * dice.from(0.70, 1.12);
        let y = stem + deep * lerp(0.12, 0.90, t);
        let x = lean * (y / tall).powf(1.5);
        boughs.push(([x + a.cos() * reach, y, a.sin() * reach * 0.85], size));
    }
    let mut clumps: Vec<Clump> = Vec::new();
    for (mid, size) in &boughs {
        let n = (h.clumps * (size / (h.bough * wide)).powi(2) * dice.from(0.8, 1.2)).round().max(3.0) as i32;
        for _ in 0..n {
            for _ in 0..4 {
                let (a, y) = (dice.from(0.0, TAU), dice.from(-0.55, 1.0));
                let q = (1.0 - y * y).sqrt();
                let far = size * dice.from(0.55, 1.0);
                let at = add(*mid, [a.cos() * q * far, y * far * 0.72, a.sin() * q * far]);
                let size = r * dice.from(0.72, 1.22);
                // Clumps keep their distance: each wants its own light.
                if clumps.iter().all(|c| long(sub(c.at, at)) > (c.r + size) * 0.62) {
                    clumps.push(Clump { at, r: size, bough: *mid });
                    break;
                }
            }
        }
    }
    let mid = [lean * 0.6, stem + deep * 0.48, 0.0];
    Leaves { clumps, mid, half: (wide, deep * 0.5), flat: h.flat, thick: h.thick }
}

/// A fir `tall` art pixels high, without branches up to the share `bare`: whorls of hanging branches, one over the other.
pub fn fir(leaf: &Leaf, tall: f32, bare: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let leaf = &leaf.seen(tall);
    let half = tall * dice.from(0.145, 0.215);
    let low = tall * bare;
    let lean = dice.swing() * 0.03 * tall;
    let mut s = Sprite::new(half * 1.25 + lean.abs() + 3.0, tall + 2.0, 4.0);
    let at = |y: f32| lean * (y / tall).powi(2);
    let base = tall * 0.020 + 0.3;
    let thin = |y: f32| base * (1.0 - y / tall).max(0.05) * (1.0 + 0.7 * (-y / (base * 2.5)).exp());
    for k in 0..12 {
        let (a, b) = (tall * k as f32 / 12.0, tall * (k + 1) as f32 / 12.0);
        limb(
            &mut s,
            ([at(a), a, 0.0], thin(a)),
            ([at(b), b, 0.0], thin(b)),
            (a, tall),
            Bark::Fir,
            [1.0; 3],
            seed,
        );
    }
    let mut y = tall;
    let mut k = 0;
    while y > low {
        // How far down the crown we are, 0 at the tip.
        let t = (tall - y) / (tall - low);
        let reach = half * t.powf(0.82) * (1.0 - 0.30 * smooth(0.80, 1.0, t)) + 0.6;
        for _ in 0..(4.0 + 6.0 * t) as i32 {
            k += 1;
            if dice.roll() > 0.10 {
                branch(
                    &mut s,
                    [at(y), y + dice.swing() * tall * 0.012, 0.0],
                    reach * dice.from(0.66, 1.14),
                    t,
                    leaf,
                    k,
                    &mut dice,
                );
            }
        }
        y -= (tall * 0.030 * (0.45 + 0.75 * t)).max(0.9);
    }
    s
}

/// One branch of a fir with the needles that hang from it.
fn branch(s: &mut Sprite, from: V3, reach: f32, t: f32, leaf: &Leaf, k: i32, dice: &mut Dice) {
    let a = dice.from(0.0, TAU);
    let (x, z) = (a.cos(), a.sin());
    if z < -0.6 && reach > 3.0 {
        return;
    }
    let sag = dice.from(0.30, 0.58) * (0.35 + 0.65 * t);
    let steps = (reach / (leaf.wide * 0.42)).ceil().max(1.0) as i32;
    let shift = (dice.roll() - 0.5) * 0.12;
    for j in 0..=steps {
        let q = j as f32 / steps as f32;
        let y = from[1] - sag * reach * (0.3 * q + 0.7 * q * q) + 0.13 * reach * smooth(0.7, 1.0, q);
        let p = [from[0] + x * reach * q, y, z * reach * q];
        // Light lies on the ends of the branches; inside it is dark under the whorl above.
        let open = lerp(0.22 + 0.78 * smooth(0.25, 0.92, q), 1.0, smooth(0.16, 0.02, t));
        let side = |l: V3| {
            let turned = smooth(-0.75, 0.70, x * l[0] + z * l[2]);
            (0.06
                + 0.22 * open
                + 0.70 * open * turned * (0.55 * l[1] + 0.45 * (x * l[0] + z * l[2]).max(0.0) + 0.30)
                + shift * open)
                .clamp(0.04, 1.0)
        };
        let tip = smooth(0.14, 0.02, t);
        let q = q.max(tip);
        let own = if q < 0.5 {
            mix(leaf.deep, leaf.own, q * 2.0)
        } else {
            mix(leaf.own, leaf.young, (q * 2.0 - 1.0) * (0.4 + 0.6 * dice.roll()))
        };
        let d = Dab {
            own,
            west: tones(side(WEST), 7.0, 0.0),
            east: tones(side(EAST), 7.0, 0.0),
            snow: 0.35 + 0.6 * open,
            leaf: leaf.turn,
        };
        let size = (
            leaf.wide * 0.5 * lerp(1.15, 0.75, q) * dice.from(0.8, 1.2) * (1.0 - 0.45 * tip),
            leaf.tall * 0.5 * lerp(1.2, 0.8, q) * dice.from(0.8, 1.3),
        );
        s.spray(p, size, leaf.ragged, d, k * 31 + j);
    }
}
