//! A strip of dry or of burnt land: first the ground, then the shadows of all that stands on it, then the things themselves.

use super::base::{Field, Noise, Rgb, hash, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::relief::{Ground, LAMP, Mass, Spot, View, apart};
use super::sand::{Heap, Look};
use super::stone::{self, Grain};
use super::thorn::Plant;
use super::tree::{Dice, Sprite};
use super::{H, Strip, W, floor};

// ---------------- The stage ----------------

/// A strip while it is painted.
pub struct Stage {
    pub c: Canvas,
    pub g: Ground,
    /// How thick the loose sand or ash lies.
    pub thick: Field,
    /// How far each place lies from the crest it came down from, see `Heap`.
    edge: Field,
}
/// Something that stands on it: where, how deep its foot is buried, how much air lies before it.
pub struct Thing {
    pub s: Sprite,
    pub x: f32,
    pub z: f32,
    pub sunk: f32,
    pub air: f32,
}

impl Stage {
    /// Paints the ground: `skin` tells what lies at a place, given how far along its crest the sand there came down and how
    /// thick it lies.
    pub fn new(
        heap: Heap,
        view: View,
        relief: f32,
        brush: Brush,
        skin: impl Fn(&Spot, f32, f32) -> Dab,
    ) -> Self {
        let g = Ground::new(heap.high, view, relief, 18.0);
        let mut c = Canvas::new();
        let near = |f: &Field, s: &Spot| {
            f.v[((s.z / f.cell) as usize).min(f.d - 1) * f.w + (s.x / f.cell) as usize % f.w]
        };
        c.ground(&g, brush, Look::way, |s| skin(s, near(&heap.along, s), near(&heap.thick, s)));
        Self { c, g, thick: heap.thick, edge: heap.edge }
    }
    /// Makes the crests sharp that come towards us.
    pub fn hone(&mut self, look: &Look) {
        const REACH: f32 = 12.0;
        let (w, d, cell) = (self.edge.w, self.edge.d, self.edge.cell);
        for i in 0..W * H {
            let (x, z) = ((i % W) as f32, self.c.deep[i]);
            if z == f32::MAX {
                continue;
            }
            let at = ((z / cell) as usize).min(d - 1) * w + (x / cell) as usize % w;
            let near = self.edge.v[at];
            let k = smooth(REACH, 0.0, near.abs()) * smooth(4.0, 15.0, self.thick.v[at]);
            if k > 0.0 {
                // Between two cells the crest is found to the art pixel. Where the sand of another crest begins the number
                // jumps, and what lies between means nothing.
                let off = self.edge.read(x, z);
                look.hone(&mut self.c.dab[i], if (off - near).abs() < 2.0 * cell { off } else { near }, k);
            }
        }
    }
    /// Sets things on the ground, their shadows first.
    pub fn set(&mut self, mut all: Vec<Thing>) {
        for t in &all {
            self.shade(t);
        }
        all.sort_by(|a, b| b.z.total_cmp(&a.z));
        for t in &all {
            let row = self.g.row(t.x, t.z) + t.sunk;
            self.c.place(&t.s, (t.x as i32, row as i32), t.z, (1.0, 1.0), t.air);
        }
    }
    /// The shadow of a thing on the ground beside and behind it, one for the light from the west and one for the east.
    fn shade(&mut self, t: &Thing) {
        let [side, up, front] = LAMP;
        let tall = t.s.foot.1 as f32 - t.sunk;
        let (half, reach) = (t.s.w as f32 * 0.5, tall * side / up);
        let foot = self.g.h.read(t.x, t.z) - t.sunk;
        let low = (self.g.row(t.x, t.z) + 3.0).min(H as f32 - 1.0) as i32;
        let high = (low - (tall * front / up * self.g.view.rise) as i32 - 24).max(0);
        for r in high..=low {
            for dx in -(half + reach) as i32..=(half + reach) as i32 {
                let x = (t.x as i32 + dx).rem_euclid(W as i32) as usize;
                let i = r as usize * W + x;
                let k = (self.c.deep[i] - t.z) / front;
                if self.c.deep[i] == f32::MAX || k < 0.5 {
                    continue;
                }
                let y = self.g.h.read(x as f32, self.c.deep[i]) + up * k - foot - t.sunk;
                let hit = |way: f32| {
                    let (col, row) =
                        ((dx as f32 + way * side * k) as i32 + t.s.foot.0, t.s.foot.1 - y as i32);
                    (0..t.s.w).contains(&col)
                        && (0..t.s.h).contains(&row)
                        && t.s.px[(row * t.s.w + col) as usize].0 > f32::MIN
                };
                // The further away what throws it, the paler the shadow.
                let left = lerp(0.34, 0.66, smooth(20.0, 150.0, k));
                let (west, east) = (hit(-1.0), hit(1.0));
                let d = &mut self.c.dab[i];
                if west {
                    d.west *= left;
                }
                if east {
                    d.east *= left;
                }
            }
        }
    }
    /// Changes the ground, art pixel by art pixel, where fine lines need it: cracks and crusts. `change` is told how thick
    /// the sand or the ash lies there.
    pub fn etch(&mut self, change: impl Fn(&Spot, f32, &mut Dab)) {
        for i in 0..W * H {
            if self.c.deep[i] < f32::MAX {
                let s = self.g.spot((i % W) as f32, self.c.deep[i]);
                change(&s, self.thick.read(s.x, s.z), &mut self.c.dab[i]);
            }
        }
    }
    /// Water: it mirrors the sky and what stands behind it. `over` is more than 0 where it lies.
    pub fn flood(&mut self, sky: [Rgb; 2], over: impl Fn(f32, f32) -> f32) {
        let ripple = Noise::new(60, 3.0, 92);
        let before = self.c.dab.clone();
        for x in 0..W {
            let mut shore = 0;
            for r in 0..H {
                let i = r * W + x;
                let z = self.c.deep[i];
                let deep = if z < f32::MAX { over(x as f32, z) } else { -1.0 };
                if deep <= 0.0 {
                    shore = r;
                    continue;
                }
                let sway = ripple.at(x as f32, z * 0.6);
                let from = (2 * shore).saturating_sub(r) * W
                    + (x as i32 + (sway * 2.0) as i32).rem_euclid(W as i32) as usize;
                let open = smooth(0.0, 26.0, (r - shore) as f32);
                let mut own = mix(sky[1], sky[0], open);
                if r - shore < shore && self.c.deep[from] < f32::MAX {
                    let d = before[from];
                    own = mix(own, d.own.map(|v| v * (0.35 + 0.65 * d.west.max(d.east))), 0.72 - 0.25 * open);
                }
                let light = 0.60 + 0.10 * sway + 0.10 * smooth(0.10, 0.0, deep);
                self.c.dab[i] = Dab { own, west: light, east: light, snow: 0.0, leaf: 0.0 };
            }
        }
    }
}

// ---------------- Dried and cooled ground ----------------

/// Where a place lies in a net of cells `size` art pixels wide: how near the border of its cell (0 on it), and a number that
/// is the same all over the cell.
pub fn cell(x: f32, z: f32, size: f32, seed: u32) -> (f32, f32) {
    let n = (W as f32 / size).round();
    let (u, v) = (x * n / W as f32, z / size);
    let (i, j) = (u.floor() as i32, v.floor() as i32);
    let (mut first, mut second, mut id) = (f32::MAX, f32::MAX, 0.0);
    for dj in -1..=1 {
        for di in -1..=1 {
            let k = (i + di).rem_euclid(n as i32);
            let at = |s: u32| 0.12 + 0.76 * hash(k, j + dj, seed.wrapping_add(s));
            let (dx, dz) = ((i + di) as f32 + at(0) - u, (j + dj) as f32 + at(1) - v);
            let d = dx * dx + dz * dz;
            if d < first {
                (second, first, id) = (first, d, hash(k, j + dj, seed.wrapping_add(2)));
            } else if d < second {
                second = d;
            }
        }
    }
    (second.sqrt() - first.sqrt(), id)
}

// ---------------- Breath: smoke, steam, sand in the wind ----------------

/// A column of smoke or steam, or a veil of sand off a crest: where it rises, how high it gets, where the wind takes it,
/// how wide it is below and above, how thick.
pub struct Breath {
    pub x: f32,
    pub row: f32,
    pub high: f32,
    pub drift: f32,
    pub wide: (f32, f32),
    pub thick: f32,
    pub own: Rgb,
    pub seed: u32,
}
impl Breath {
    /// Lays it over a finished strip. It lets through what is behind it, and what stands nearer than `z` hides it: smoke comes up
    /// from behind the lip of a crater. `deep` is the distance of every art pixel.
    pub fn over(&self, s: &mut Strip, deep: &[f32], z: f32) {
        let puff = Noise::new(
            (W as f32 / (self.wide.1 * 0.7).max(10.0)) as i32,
            (self.wide.1 * 0.7).max(10.0),
            self.seed,
        );
        let half = self.wide.0.max(self.wide.1) * 1.6;
        let (x0, x1) =
            ((self.x + self.drift.min(0.0) - half) as i32, (self.x + self.drift.max(0.0) + half) as i32);
        for r in (self.row - self.high).max(0.0) as i32..(self.row + self.wide.0).min(H as f32) as i32 {
            // It rises straight at first, then the wind has it.
            let t = ((self.row - r as f32) / self.high).clamp(0.0, 1.0);
            let mid = self.x + self.drift * t.powf(1.8);
            let half = lerp(self.wide.0, self.wide.1, t.powf(0.8));
            let under = (r as f32 - self.row).max(0.0) / self.wide.0.max(1.0);
            for x in x0..=x1 {
                let i = r as usize * W + x.rem_euclid(W as i32) as usize;
                if deep[i] < z {
                    continue;
                }
                let (px, py) = (x as f32 - self.drift * t.powf(1.8), r as f32);
                let n = puff.rough(px.rem_euclid(W as f32), py, 3);
                let u = (x as f32 - mid) / half;
                let body = 1.0 - u.hypot(under) + 0.9 * n;
                // A few tones, like everything here. Only the puffs are cut into tones: the slow fade would show its steps as straight lines.
                let k = self.thick
                    * tones(smooth(0.0, 0.8, body))
                    * smooth(1.0, 0.55, t)
                    * smooth(-0.04, 0.03, t);
                if k < 0.03 {
                    continue;
                }
                let side = 0.60 - 0.10 * t + 0.30 * n;
                let light =
                    |way: f32| ((side + way * 0.24 * u.clamp(-1.0, 1.0)).clamp(0.1, 1.0) * 255.0) as u8;
                blend(s, i, self.own, (light(-1.0), light(1.0)), k);
            }
        }
    }
}
impl Breath {
    /// Lays it along the wind instead: sand torn off a crest, thick at the crest and soon gone.
    pub fn veil(&self, s: &mut Strip) {
        let streak = Noise::new(84, 2.2, self.seed);
        let reach = self.drift.abs();
        for along in -18..reach as i32 {
            let t = (along + 18) as f32 / (reach + 18.0);
            let x = (self.x as i32 + if self.drift < 0.0 { -along } else { along }).rem_euclid(W as i32);
            let (up, down) = (1.5 + self.high * t.sqrt(), 2.0 + 0.12 * along.max(0) as f32);
            for r in (self.row - up).max(0.0) as i32..=(self.row + down).min(H as f32 - 1.0) as i32 {
                let off = r as f32 - self.row;
                let mid = 1.0 - if off < 0.0 { -off / up } else { off / down };
                let n = streak.rough(x as f32, r as f32 + 0.08 * along as f32, 3);
                // The wind tears it: far from the crest only single streaks are left, and they grow thin.
                let k = self.thick
                    * tones(smooth(0.0, 0.8, mid + 1.2 * n - 1.1 * t))
                    * smooth(0.0, 0.16, t)
                    * (1.0 - t);
                if k > 0.02 {
                    blend(s, r as usize * W + x as usize, self.own, (214, 214), k);
                }
            }
        }
    }
}
/// A share between 0 and 1 in seven steps.
fn tones(k: f32) -> f32 {
    (k * 7.0).round() / 7.0
}
/// Lays a veil of `own` colour over one art pixel of a strip.
fn blend(s: &mut Strip, i: usize, own: Rgb, light: (u8, u8), k: f32) {
    let c = &mut s.color[i];
    if c[3] == 254 {
        // One step below full marks what glows by itself. The smoke right before the fire is lit by it.
        for ((c, o), warm) in c.iter_mut().zip(own).zip([0.85, 0.42, 0.30]) {
            *c = lerp(f32::from(*c), o * warm * 255.0, k) as u8;
        }
        return;
    }
    let under = f32::from(c[3]) / 255.0;
    let all = under + (1.0 - under) * k;
    let share = k / all;
    for (c, o) in c.iter_mut().zip(own) {
        *c = lerp(f32::from(*c), o * 255.0, share) as u8;
    }
    c[3] = if under >= 1.0 { 255 } else { (all * 253.0) as u8 };
    let f = &mut s.form[i];
    f[0] = lerp(f32::from(f[0]), f32::from(light.0), share) as u8;
    f[1] = lerp(f32::from(f[1]), f32::from(light.1), share) as u8;
    f[2] = (f32::from(f[2]) * (1.0 - share)) as u8;
}

// ---------------- Places ----------------

/// Places at uneven steps round the strip. The first one leads.
pub fn round(dice: &mut Dice, step: (f32, f32)) -> Vec<f32> {
    let lead = dice.from(0.0, W as f32);
    let (mut all, mut x) = (vec![lead], dice.from(step.0, step.1));
    while x < W as f32 - step.0 * 0.6 {
        all.push((lead + x) % W as f32);
        x += dice.from(step.0, step.1);
    }
    all
}
/// Darker by `k`.
pub fn dim(c: Rgb, k: f32) -> Rgb {
    c.map(|v| v * k)
}

// ---------------- What stands and lies on it ----------------

/// Rock that rises out of the ground.
#[derive(Clone, Copy)]
pub enum Form {
    Tower,
    Arch,
    Mesa,
    Crag,
    /// A crag of black glass, lava that cooled before it could grow grains, and a long ridge of it.
    Glass,
    Blades,
    Boulder,
}
pub struct Rock {
    pub form: Form,
    pub x: f32,
    pub z: f32,
    pub tall: f32,
    pub wide: f32,
}
/// A plant: what, where, how far back, how tall.
pub struct Growth(pub Plant, pub f32, pub f32, pub f32);

/// Groups of plants at uneven steps: one that leads or a few, lower ones round their feet, and in some places nothing tall.
pub struct Groves<'a> {
    pub step: (f32, f32),
    pub back: (f32, f32),
    pub lead: &'a [(Plant, f32, f32)],
    pub under: &'a [(Plant, f32, f32)],
    pub empty: f32,
    pub many: i32,
}
impl Groves<'_> {
    pub fn plant(&self, dice: &mut Dice) -> Vec<Growth> {
        let mut all = Vec::new();
        for (n, x) in round(dice, self.step).into_iter().enumerate() {
            let mut far = 26.0;
            if n == 0 || dice.roll() > self.empty {
                let many = 1 + (dice.roll().powf(1.6) * self.many as f32) as i32;
                let (kind, low, high) =
                    self.lead[(dice.roll() * self.lead.len() as f32) as usize % self.lead.len()];
                for k in 0..many {
                    let tall = dice.from(low, high) * if k == 0 { 1.0 } else { dice.from(0.55, 0.9) };
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    let off =
                        side * (k + 1) as f32 * 0.5 * tall * if k == 0 { 0.0 } else { dice.from(0.30, 0.75) };
                    all.push(Growth(kind, x + off, dice.from(self.back.0, self.back.1), tall));
                    far = tall * 0.8;
                }
            }
            for _ in 0..dice.from(1.0, 6.0) as i32 {
                let (kind, low, high) =
                    self.under[(dice.roll() * self.under.len() as f32) as usize % self.under.len()];
                all.push(Growth(
                    kind,
                    x + dice.swing() * far,
                    dice.from(self.back.0 - 8.0, self.back.1),
                    dice.from(low, high),
                ));
            }
        }
        all
    }
}

/// A pool: its middle and how far it reaches.
pub struct Pool {
    pub x: f32,
    pub z: f32,
    pub wide: f32,
    pub deep: f32,
}
impl Pool {
    pub fn over(&self, x: f32, z: f32) -> f32 {
        const SHORE: Noise = Noise::new(26, 26.0, 191);
        let (u, v) = (apart(self.x, x) / self.wide, (z - self.z) / self.deep);
        1.0 - u * u - v * v + 0.5 * SHORE.rough(x, z, 2)
    }
}
/// Masses at uneven steps; one leads, none are alike.
pub fn peaks(dice: &mut Dice, wide: (f32, f32), rest: (f32, f32)) -> Vec<Mass> {
    let lead = dice.from(0.0, W as f32);
    let mut all = vec![Mass(lead, dice.from(0.48, 0.60), wide.1, dice.from(0.42, 0.54), 1.0)];
    let mut x = wide.1 * dice.from(0.6, 1.2);
    while x < W as f32 - wide.0 * 0.8 {
        let w = lerp(wide.0, wide.1, dice.roll().powf(1.3));
        all.push(Mass(
            (lead + x) % W as f32,
            dice.from(0.40, 0.64),
            w,
            dice.from(0.32, 0.50),
            lerp(rest.0, rest.1, dice.roll().powf(1.2)),
        ));
        x += w * dice.from(0.6, 1.5);
    }
    all
}

impl Rock {
    /// Carves it out of stone that is `stone` from its darkest to its palest layer.
    pub fn carve(&self, stone: [Rgb; 2], dust: Option<Rgb>, seed: u32, dice: &mut Dice) -> Thing {
        let size = smooth(20.0, 110.0, self.tall);
        let g = Grain {
            bed: lerp(1.2, 2.6, size),
            thick: lerp(3.5, 8.0, size),
            dip: dice.swing() * 0.05,
            crack: lerp(1.4, 3.2, size),
            apart: lerp(5.0, 10.0, size),
            round: lerp(5.0, 13.0, size),
            bands: 1.0,
            dust,
            ..Grain::new(stone[0], stone[1], seed)
        };
        // Some glass is blue black, some has a breath of green or of bronze.
        let sheen = [rgb(60, 58, 71), rgb(54, 62, 64), rgb(68, 61, 55)][(stone[0][2] * 255.0) as usize % 3];
        let glass = |round: f32| Grain {
            dark: dim(sheen, 0.42),
            pale: dim(sheen, 0.94),
            bed: 0.0,
            bands: 0.5,
            crack: 0.5,
            round,
            gloss: 1.0,
            ..g
        };
        let (s, sunk) = match self.form {
            Form::Tower => (stone::tower(self.tall, self.wide, &g, dice), 7.0),
            Form::Arch => (stone::arch(self.wide, self.tall, &g, dice), 7.0),
            // A wide wall has wide bays: many thin cracks side by side would look like something built.
            Form::Mesa => (
                stone::mesa(
                    self.wide,
                    self.tall,
                    &Grain {
                        apart: g.apart * dice.from(1.1, 1.8),
                        crack: g.crack * 0.7,
                        bay: (self.tall * dice.from(0.10, 0.17), self.tall * dice.from(0.5, 0.9)),
                        ..g
                    },
                    dice,
                ),
                3.0,
            ),
            // It cooled upright in the throat of its mountain: ribs, hardly any layers.
            Form::Crag => (
                stone::crag(
                    self.tall,
                    self.wide,
                    &Grain {
                        bed: g.bed * 0.4,
                        bands: 0.5,
                        crack: g.crack * 1.5,
                        bay: (self.tall * 0.08, self.wide * 0.5),
                        ..g
                    },
                    dice,
                ),
                4.0,
            ),
            Form::Glass => (stone::crag(self.tall, self.wide, &glass(lerp(3.0, 7.0, size)), dice), 4.0),
            Form::Blades => (stone::ridge(self.wide, self.tall, &glass(lerp(3.0, 12.0, size)), dice), 4.0),
            Form::Boulder => {
                (floor::rock(self.wide, self.tall, mix(stone[0], stone[1], 0.6), -1.0, seed), 2.0)
            }
        };
        Thing { s, x: self.x.rem_euclid(W as f32), z: self.z, sunk, air: 0.0 }
    }
}
