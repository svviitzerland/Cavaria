//! The lay of the land: hills pushed up and worn by water, and the light that falls on them.

use super::W;
use super::base::{Field, Noise, hash, lerp, smooth};
use super::brush::Canvas;
use std::f32::consts::{PI, SQRT_2};

// ---------------- Water at work ----------------

/// Rivers of a relief: where each cell drains to, how far that is, and an order with the water below always first.
pub struct Rivers {
    pub to: Vec<u32>,
    pub run: Vec<f32>,
    pub order: Vec<u32>,
    pub area: Vec<f32>,
}
impl Rivers {
    pub fn new(n: usize) -> Self {
        Self { to: vec![0; n], run: vec![1.0; n], order: Vec::with_capacity(n), area: vec![1.0; n] }
    }
    /// Every cell drains to its lowest neighbour; front and back edge are the sea.
    pub fn find(&mut self, h: &Field) {
        let (w, d) = (h.w, h.d);
        for i in 0..w * d {
            let (x, z) = (i % w, i / w);
            let (mut best, mut to, mut run) = (0.0f32, i, 1.0f32);
            if z > 0 && z < d - 1 {
                let (l, r) = ((x + w - 1) % w, (x + 1) % w);
                let mut look = |j: usize, far: f32| {
                    let fall = (h.v[i] - h.v[j]) / far;
                    if fall > best {
                        (best, to, run) = (fall, j, far);
                    }
                };
                for row in [(z - 1) * w, (z + 1) * w] {
                    look(row + x, 1.0);
                    look(row + l, SQRT_2);
                    look(row + r, SQRT_2);
                }
                look(z * w + l, 1.0);
                look(z * w + r, 1.0);
            }
            self.to[i] = to as u32;
            self.run[i] = run;
        }
    }
    /// Puts the cells in order and counts how much land drains through each.
    pub fn gather(&mut self) {
        let n = self.to.len();
        let mut first = vec![0u32; n + 1];
        for (i, t) in self.to.iter().enumerate() {
            if *t as usize != i {
                first[*t as usize + 1] += 1;
            }
        }
        for i in 0..n {
            first[i + 1] += first[i];
        }
        let mut next = first.clone();
        let mut from = vec![0u32; n];
        for (i, t) in self.to.iter().enumerate() {
            if *t as usize != i {
                from[next[*t as usize] as usize] = i as u32;
                next[*t as usize] += 1;
            }
        }
        self.order.clear();
        self.order.extend((0..n as u32).filter(|i| self.to[*i as usize] == *i));
        let mut k = 0;
        while k < self.order.len() {
            let i = self.order[k] as usize;
            self.order.extend_from_slice(&from[first[i] as usize..first[i + 1] as usize]);
            k += 1;
        }
        self.area.fill(1.0);
        for &i in self.order.iter().rev() {
            let t = self.to[i as usize];
            if t != i {
                self.area[t as usize] += self.area[i as usize];
            }
        }
    }
}

/// How water works on a land: how fast it cuts, how large a stream must be to cut at all (cells it drains),
/// and the steepest a slope stands before it slides.
#[derive(Clone, Copy)]
pub struct Wear {
    pub bite: f32,
    pub spring: f32,
    pub steep: f32,
}

/// Lets rivers carve a land for `ages` while it rises by `lift` in each.
pub fn wear(h: &mut Field, lift: &Field, ages: usize, w: Wear) {
    let mut rivers = Rivers::new(h.v.len());
    let last = h.w * (h.d - 1);
    for _ in 0..ages {
        rivers.find(h);
        rivers.gather();
        for &i in &rivers.order {
            let i = i as usize;
            if i < h.w || i >= last {
                continue;
            }
            let up = h.v[i] + lift.v[i];
            let to = rivers.to[i] as usize;
            h.v[i] = if to == i {
                up
            } else {
                let cut = w.bite * (rivers.area[i] - w.spring).max(0.0).sqrt() / rivers.run[i];
                let low = h.v[to];
                ((up + cut * low) / (1.0 + cut)).clamp(low, low + w.steep * rivers.run[i])
            };
        }
    }
}

// ---------------- Light on the ground ----------------

/// Where the light stands: how far to the side, up, and in front of the land. Its length is 1.
pub const LAMP: [f32; 3] = [0.742, 0.521, 0.421];

/// How much of the light from one side reaches each place, with the shadows the land casts on itself.
/// `tall` makes the light see the land steeper than it is.
pub fn sunlight(h: &Field, tall: f32, west: bool) -> Field {
    let (w, d) = (h.w, h.d);
    let [side, up, front] = LAMP;
    let sx = if west { -side } else { side };
    let tall = tall / h.cell;
    let (lean, drop) = (front / side, up / side / tall);
    let mut out = h.map(|_| 0.0);
    // The height of the shadow over each cell of a column, carried on column by column away from the light.
    let (mut roof, mut next) = (vec![-1e9f32; d], vec![0.0f32; d]);
    for k in 0..w + w / 2 {
        let x = if west { k % w } else { (2 * w - 1 - k) % w };
        let (l, r) = ((x + w - 1) % w, (x + 1) % w);
        for z in 0..d {
            let from = z as f32 - lean;
            let over = if from < 0.0 {
                -1e9
            } else {
                let i = from as usize;
                lerp(roof[i], roof[(i + 1).min(d - 1)], from - i as f32) - drop
            };
            let row = z * w;
            let here = h.v[row + x];
            next[z] = over.max(here);
            if k >= w / 2 {
                let gx = (h.v[row + r] - h.v[row + l]) * 0.5 * tall;
                let gz = (h.v[(z + 1).min(d - 1) * w + x] - h.v[z.saturating_sub(1) * w + x]) * 0.5 * tall;
                let face = (up - gx * sx + gz * front) / (1.0 + gx * gx + gz * gz).sqrt();
                let shade = ((over - here) * tall * 0.4).clamp(0.0, 1.0);
                out.v[row + x] = face.max(0.0) * (1.0 - shade);
            }
        }
        std::mem::swap(&mut roof, &mut next);
    }
    out
}

/// Light from both sides on a rounded thing whose surface looks towards `n` (right, up, towards us).
pub fn both(n: [f32; 3]) -> (f32, f32) {
    let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-4);
    let (side, rest) = (n[0] * LAMP[0] / long, (n[1] * LAMP[1] + n[2] * LAMP[2]) / long);
    let f = |v: f32| (0.12 + 0.88 * v).clamp(0.0, 1.0);
    (f(rest - side), f(rest + side))
}

// ---------------- Ground on the picture ----------------

/// How ground stands on the picture: the row of its front edge, and rows climbed per art pixel into the depth.
#[derive(Clone, Copy)]
pub struct View {
    pub foot: f32,
    pub rise: f32,
}

/// Ground with the light on it.
pub struct Ground {
    pub h: Field,
    pub west: Field,
    pub east: Field,
    /// Below 0 in a hollow, above on a crest.
    pub open: Field,
    pub view: View,
}

/// A place of the ground as the painter sees it.
#[derive(Clone, Copy)]
pub struct Spot {
    pub x: f32,
    pub z: f32,
    pub high: f32,
    pub west: f32,
    pub east: f32,
    pub open: f32,
    /// How steep it is, and which way water would run on the picture (right, down).
    pub steep: f32,
    pub fall: (f32, f32),
}

impl Ground {
    /// `relief` makes the light see more relief than there is, `hollow` is how wide a hollow is (art pixels).
    pub fn new(h: Field, view: View, relief: f32, hollow: f32) -> Self {
        let (west, east) = (sunlight(&h, relief, true), sunlight(&h, relief, false));
        let soft = h.blur((hollow / h.cell).max(1.0) as usize);
        let open =
            Field { v: h.v.iter().zip(&soft.v).map(|(a, b)| (a - b) * relief / hollow).collect(), ..h };
        Self { h, west, east, open, view }
    }
    pub fn row(&self, x: f32, z: f32) -> f32 {
        self.view.foot - z * self.view.rise - self.h.read(x, z)
    }
    pub fn spot(&self, x: f32, z: f32) -> Spot {
        let open = self.open.read(x, z).clamp(-0.5, 0.5);
        let f = |l: &Field| (0.5 + (l.read(x, z) - LAMP[1]) * 1.05 + open * 0.5).clamp(0.0, 1.0);
        let c = self.h.cell;
        let right = if x + c >= W as f32 { x + c - W as f32 } else { x + c };
        let high = self.h.read(x, z);
        let (gx, gz) =
            ((self.h.read(right, z) - high) / c, (self.h.read(x, z + c) - self.h.read(x, z - c)) / (2.0 * c));
        let steep2 = gx * gx + gz * gz;
        Spot {
            x,
            z,
            high,
            west: f(&self.west),
            east: f(&self.east),
            open,
            steep: steep2.sqrt(),
            fall: (-gx, gz * self.view.rise + steep2),
        }
    }
}

// ---------------- Lay of the land ----------------

/// One mass of a mountain range: where it stands, how far back (0 front, 1 behind), how wide, how deep (share of
/// the depth), how high.
pub struct Mass(pub f32, pub f32, pub f32, pub f32, pub f32);

pub struct Range {
    pub masses: Vec<Mass>,
    pub deep: usize,
    pub ages: usize,
    pub water: Wear,
    /// Height of its highest crest in art pixels.
    pub high: f32,
    pub round: f32,
    pub seed: u32,
}

/// The shortest way from `a` to `b` round the strip.
pub fn apart(a: f32, b: f32) -> f32 {
    let d = b - a;
    d - (d / W as f32).round() * W as f32
}

/// Mountains: masses pushed up while rivers carve them, first roughly, then finer.
pub fn range(r: &Range) -> Field {
    let unrest = Noise::new(24, 90.0, r.seed);
    let lift = Field::new(4, r.deep, |x, z| {
        let mut s: f32 = 0.05;
        for m in &r.masses {
            let (dx, dz) = (apart(m.0, x) / m.2, (z / r.deep as f32 - m.1) / m.3);
            let v = (1.0 - (dx * dx + dz * dz).sqrt()).max(0.0);
            s = s.max(m.4 * lerp(v.powf(0.8), v * v * (3.0 - 2.0 * v), r.round));
        }
        s * (1.0 + 0.5 * unrest.rough(x, z, 3)) * 0.35
    });
    let fine = Noise::new(64, 32.0, r.seed + 4);
    let edge = lift.w * (lift.d - 1);
    let mut h = Field::new(4, r.deep, |x, z| 0.6 * fine.rough(x, z, 3));
    for (i, (v, l)) in h.v.iter_mut().zip(&lift.v).enumerate() {
        *v = if i < lift.w || i >= edge { 0.0 } else { *v + l * 12.0 };
    }
    wear(&mut h, &lift, r.ages, r.water);
    let mut h = h.finer().map(|v| v * 2.0);
    wear(&mut h, &lift.finer(), r.ages / 5, Wear { spring: r.water.spring * 3.0, ..r.water });
    let top = h.v.iter().copied().fold(0.0, f32::max);
    h.map(|v| v * r.high / top)
}

/// A rolling hill with its own steep and gentle side: where, how far it reaches west and east, how far back it
/// stands, how deep it is, how high.
pub struct Hill(pub f32, pub f32, pub f32, pub f32, pub f32, pub f32);

pub fn hills(list: &[Hill], deep: usize, unrest: f32, seed: u32) -> Field {
    let (n, n2) = (Noise::new(11, 150.0, seed), Noise::new(36, 48.0, seed + 7));
    let swell = |t: f32| if t.abs() < 1.0 { 0.5 + 0.5 * (t * PI).cos() } else { 0.0 };
    let mut h = Field::new(4, deep, |x, z| {
        let mut sum = 0.0f32;
        for m in list {
            let dx = apart(m.0, x);
            let k = m.5 * swell(dx / if dx < 0.0 { m.1 } else { m.2 }) * swell((z / deep as f32 - m.3) / m.4);
            // Where two hills meet they flow into each other.
            sum = (sum * sum + k * k).sqrt();
        }
        sum + unrest * (n.rough(x, z, 2) + 0.45 * n2.rough(x, z, 2)) * (0.35 + sum * 0.022)
    });
    // Brooks cut their valleys into the slopes, so that these have shoulders and spurs.
    let still = h.map(|_| 0.0);
    wear(&mut h, &still, 9, Wear { bite: 0.045, spring: 5.0, steep: 1.1 });
    h.finer()
}

/// Sets trees on the ground from the back to the front, wherever `here` wants one. Near rows stand further apart.
pub fn plant(
    c: &mut Canvas,
    g: &Ground,
    gap: (f32, f32),
    seed: u32,
    here: impl Fn(f32, f32, f32) -> bool,
    mut set: impl FnMut(&mut Canvas, &Spot, i32, f32, f32),
) {
    let deep = g.h.deep();
    let (mut z, mut line) = (deep, 0);
    while z > 0.0 {
        let near = 1.0 - z / deep;
        let dx = lerp(gap.0, gap.1, near);
        let dz = dx * 0.42 / g.view.rise.max(0.05);
        let n = (W as f32 / dx).round() as i32;
        for k in 0..n {
            let x = (k as f32 + 0.5 + (hash(k, line, seed) - 0.5) * 0.9 + 0.5 * (line % 2) as f32) * W as f32
                / n as f32
                % W as f32;
            let zz = (z + (hash(k, line, seed + 1) - 0.5) * dz).clamp(0.0, deep);
            if here(x, zz, near) {
                set(c, &g.spot(x, zz), g.row(x, zz).round() as i32, near, hash(k, line, seed + 2));
            }
        }
        z -= dz;
        line += 1;
    }
}

/// Clouds let the light through in some places and not in others: one number for a place far apart from the next.
pub fn pools(x: f32, z: f32, seed: u32) -> f32 {
    let n = Noise::new(7, 110.0, seed);
    lerp(0.50, 1.12, smooth(-0.22, 0.22, n.rough(x, z, 2)))
}
