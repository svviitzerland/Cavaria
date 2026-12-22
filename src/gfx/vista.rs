//! The far country, painted once per strip on a worker thread.
//!
//! A landscape painter's way of working: build the land as a relief worn by water, see where the light falls from the
//! west and from the east, and set that down with a brush in a few tones. Nothing here is random at run time: the
//! same land and layer always give the same strip.

/// Size of every strip in art pixels. Strips repeat without a seam left and right.
pub const W: usize = 2048;
pub const H: usize = 256;
/// Strips of one country, from the farthest (0) to the nearest (4).
pub const LAYERS: usize = 5;

/// Which piece of far land. The same numbers always give the same picture, on every machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Place {
    /// The seed of the world.
    pub seed: u64,
    /// 0 green woods, 1 snowfields, 2 red woods, 3 dunes, 4 heath, 5 fens, 6 high peaks, 7 ash fields.
    pub land: u8,
    /// Which stretch of the endless land, counted along x. Every stretch has a view of its own.
    pub stretch: i32,
}

pub struct Strip {
    /// Own colour (sRGB, in plain even daylight) and cover of each art pixel, row by row from the top.
    pub color: Vec<[u8; 4]>,
    /// Light on it from the west, light on it from the east (0 deep shade, 128 even, 255 full light),
    /// how readily snow lies there (0 never, 255 first), how much of it is leaf or grass that turns with the year.
    pub form: Vec<[u8; 4]>,
}

/// How a layer stands: `pace` share of the camera's way it moves, `foot` rows from the horizon down to its last row,
/// `haze` how much of it is lost in the air.
pub struct Stand {
    pub pace: f32,
    pub foot: f32,
    pub haze: f32,
}

type Rgb = [f32; 3];
use std::f32::consts::{PI, SQRT_2, TAU};

// ---------------- Small sums ----------------

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}
/// Brings light down to `n` tones with a short soft step between them.
fn tones(v: f32, n: f32, soft: f32) -> f32 {
    let t = v.clamp(0.0, 1.0) * n;
    let i = t.floor();
    let step =
        if soft > 0.0 { smooth(0.5 - soft, 0.5 + soft, t - i) } else { f32::from(u8::from(t - i > 0.5)) };
    (i + step) / n
}

// ---------------- Noise ----------------

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth noise from about -1 to 1 that comes back to itself after the width of a strip.
#[derive(Clone, Copy)]
struct Noise {
    /// Cells over the width of a strip, and how tall one of them is.
    across: i32,
    tall: f32,
    seed: u32,
}
impl Noise {
    const fn new(across: i32, tall: f32, seed: u32) -> Self {
        Self { across, tall, seed }
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        const TO: [(f32, f32); 8] = [
            (1.0, 0.0),
            (0.7, 0.7),
            (0.0, 1.0),
            (-0.7, 0.7),
            (-1.0, 0.0),
            (-0.7, -0.7),
            (0.0, -1.0),
            (0.7, -0.7),
        ];
        let (u, v) = (x * self.across as f32 / W as f32, y / self.tall);
        let (i, j) = (u.floor(), v.floor());
        let (fu, fv) = (u - i, v - j);
        let (i, j) = (i as i32, j as i32);
        let corner = |di: i32, dj: i32| {
            let k = hash((i + di).rem_euclid(self.across), j + dj, self.seed);
            let (gx, gy) = TO[(k * 8.0) as usize & 7];
            gx * (fu - di as f32) + gy * (fv - dj as f32)
        };
        let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (su, sv) = (ease(fu), ease(fv));
        lerp(lerp(corner(0, 0), corner(1, 0), su), lerp(corner(0, 1), corner(1, 1), su), sv) * 1.5
    }
    /// The same with finer and finer noise on top.
    fn rough(&self, x: f32, y: f32, octaves: u32) -> f32 {
        let (mut n, mut amp, mut sum) = (*self, 0.5, 0.0);
        for _ in 0..octaves {
            sum += n.at(x, y) * amp;
            n = Noise { across: n.across * 2, tall: n.tall * 0.5, seed: n.seed + 101 };
            amp *= 0.5;
        }
        sum * 1.3
    }
}

// ---------------- Fields ----------------

/// Numbers over a stretch of ground. It wraps round from left to right and ends in front and behind.
#[derive(Clone)]
struct Field {
    w: usize,
    d: usize,
    /// Art pixels from one number to the next.
    cell: f32,
    v: Vec<f32>,
}
impl Field {
    /// A field `deep` art pixels from front to back, worked out from places in art pixels.
    fn new(cell: usize, deep: usize, f: impl Fn(f32, f32) -> f32) -> Self {
        let (w, d, c) = (W / cell, deep / cell, cell as f32);
        let mut v = Vec::with_capacity(w * d);
        for z in 0..d {
            v.extend((0..w).map(|x| f(x as f32 * c, z as f32 * c)));
        }
        Self { w, d, cell: c, v }
    }
    fn deep(&self) -> f32 {
        (self.d - 1) as f32 * self.cell
    }
    fn map(&self, f: impl Fn(f32) -> f32) -> Self {
        Self { v: self.v.iter().map(|v| f(*v)).collect(), ..*self }
    }
    /// The value at a place given in art pixels.
    fn read(&self, x: f32, z: f32) -> f32 {
        let (x, z) = (x / self.cell, (z / self.cell).clamp(0.0, self.d as f32 - 1.001));
        let (i, j) = (x as usize, z as usize);
        let (fx, fz) = (x - i as f32, z - j as f32);
        let (a, b) = (i % self.w, (i + 1) % self.w);
        let (n, f) = (j * self.w, (j + 1) * self.w);
        lerp(lerp(self.v[n + a], self.v[n + b], fx), lerp(self.v[f + a], self.v[f + b], fx), fz)
    }
    /// Twice as fine in both directions, rounded off on the way (cubic B-spline).
    fn finer(&self) -> Self {
        let (w, d, ww) = (self.w, self.d, self.w * 2);
        let mut wide = vec![0.0; ww * d];
        for z in 0..d {
            let row = &self.v[z * w..(z + 1) * w];
            for x in 0..w {
                let (l, c, r) = (row[(x + w - 1) % w], row[x], row[(x + 1) % w]);
                wide[z * ww + x * 2] = c * 0.75 + (l + r) * 0.125;
                wide[z * ww + x * 2 + 1] = (c + r) * 0.5;
            }
        }
        let mut v = vec![0.0; ww * d * 2];
        for z in 0..d {
            let (n, f) = (z.saturating_sub(1) * ww, (z + 1).min(d - 1) * ww);
            for x in 0..ww {
                let (a, b, c) = (wide[n + x], wide[z * ww + x], wide[f + x]);
                v[2 * z * ww + x] = b * 0.75 + (a + c) * 0.125;
                v[(2 * z + 1) * ww + x] = (b + c) * 0.5;
            }
        }
        Self { w: ww, d: d * 2, cell: self.cell * 0.5, v }
    }
    /// Averages over `r` cells to every side. Done twice, the box is nearly a round hump.
    fn blur(&self, r: usize) -> Self {
        self.blur_once(r).blur_once(r)
    }
    fn blur_once(&self, r: usize) -> Self {
        let (w, d, k) = (self.w, self.d, 1.0 / (2 * r + 1) as f32);
        let mut mid = vec![0.0; w * d];
        for (row, out) in self.v.chunks(w).zip(mid.chunks_mut(w)) {
            let mut sum: f32 = (0..=2 * r).map(|i| row[(i + w - r) % w]).sum();
            for x in 0..w {
                out[x] = sum * k;
                sum += row[(x + r + 1) % w] - row[(x + w - r) % w];
            }
        }
        let line = |z: i32| z.clamp(0, d as i32 - 1) as usize * w;
        let mut sums = vec![0.0f32; w];
        for z in -(r as i32)..=r as i32 {
            sums.iter_mut().zip(&mid[line(z)..]).for_each(|(s, m)| *s += m);
        }
        let mut v = vec![0.0; w * d];
        for z in 0..d {
            let (inn, gone) = (line((z + r + 1) as i32), line(z as i32 - r as i32));
            for x in 0..w {
                v[z * w + x] = sums[x] * k;
                sums[x] += mid[inn + x] - mid[gone + x];
            }
        }
        Self { v, ..*self }
    }
}

// ---------------- Water at work ----------------

/// Rivers of a relief: where each cell drains to, how far that is, and an order with the water below always first.
struct Rivers {
    to: Vec<u32>,
    run: Vec<f32>,
    order: Vec<u32>,
    area: Vec<f32>,
}
impl Rivers {
    fn new(n: usize) -> Self {
        Self { to: vec![0; n], run: vec![1.0; n], order: Vec::with_capacity(n), area: vec![1.0; n] }
    }
    /// Every cell drains to its lowest neighbour; front and back edge are the sea.
    fn find(&mut self, h: &Field) {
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
    fn gather(&mut self) {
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
struct Wear {
    bite: f32,
    spring: f32,
    steep: f32,
}

/// Lets rivers carve a land for `ages` while it rises by `lift` in each.
fn wear(h: &mut Field, lift: &Field, ages: usize, w: Wear) {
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
const LAMP: [f32; 3] = [0.742, 0.521, 0.421];

/// How much of the light from one side reaches each place, with the shadows the land casts on itself.
/// `tall` makes the light see the land steeper than it is.
fn sunlight(h: &Field, tall: f32, west: bool) -> Field {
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
fn both(n: [f32; 3]) -> (f32, f32) {
    let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-4);
    let (side, rest) = (n[0] * LAMP[0] / long, (n[1] * LAMP[1] + n[2] * LAMP[2]) / long);
    let f = |v: f32| (0.12 + 0.88 * v).clamp(0.0, 1.0);
    (f(rest - side), f(rest + side))
}

// ---------------- Ground on the picture ----------------

/// How ground stands on the picture: the row of its front edge, and rows climbed per art pixel into the depth.
#[derive(Clone, Copy)]
struct View {
    foot: f32,
    rise: f32,
}

/// Ground with the light on it.
struct Ground {
    h: Field,
    west: Field,
    east: Field,
    /// Below 0 in a hollow, above on a crest.
    open: Field,
    view: View,
}

/// A place of the ground as the painter sees it.
#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    z: f32,
    high: f32,
    west: f32,
    east: f32,
    open: f32,
    /// How steep it is, and which way water would run on the picture (right, down).
    steep: f32,
    fall: (f32, f32),
}

impl Ground {
    /// `relief` makes the light see more relief than there is, `hollow` is how wide a hollow is (art pixels).
    fn new(h: Field, view: View, relief: f32, hollow: f32) -> Self {
        let (west, east) = (sunlight(&h, relief, true), sunlight(&h, relief, false));
        let soft = h.blur((hollow / h.cell).max(1.0) as usize);
        let open =
            Field { v: h.v.iter().zip(&soft.v).map(|(a, b)| (a - b) * relief / hollow).collect(), ..h };
        Self { h, west, east, open, view }
    }
    fn row(&self, x: f32, z: f32) -> f32 {
        self.view.foot - z * self.view.rise - self.h.read(x, z)
    }
    fn spot(&self, x: f32, z: f32) -> Spot {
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

// ---------------- The canvas ----------------

/// What the brush leaves on one art pixel.
#[derive(Clone, Copy, Default)]
struct Dab {
    own: Rgb,
    west: f32,
    east: f32,
    snow: f32,
    leaf: f32,
}

#[derive(Clone)]
struct Canvas {
    dab: Vec<Dab>,
    /// How far behind the front edge each pixel lies; nothing is painted where it is endless.
    deep: Vec<f32>,
}

/// How a brush is held: distance between touches, half length, half width, and into how many tones it brings the light.
#[derive(Clone, Copy)]
struct Brush {
    step: f32,
    long: f32,
    wide: f32,
    tones: f32,
    seed: u32,
}

impl Canvas {
    fn new() -> Self {
        Self { dab: vec![Dab::default(); W * H], deep: vec![f32::MAX; W * H] }
    }
    fn set(&mut self, i: usize, z: f32, d: Dab) {
        self.dab[i] = d;
        self.deep[i] = z;
    }

    /// Paints ground from its front to its back with strokes that follow `way` (the fall of the slope, or level).
    /// What lies behind a crest is hidden.
    fn ground(
        &mut self,
        g: &Ground,
        b: Brush,
        way: impl Fn(&Spot) -> (f32, f32),
        paint: impl Fn(&Spot) -> Dab,
    ) {
        // First where each pixel lies in the depth, then the strokes on it.
        let mut far = vec![f32::MAX; W * H];
        for x in 0..W {
            let (mut top, mut last) = (H as f32, g.view.foot.max(H as f32));
            for k in 0..g.h.d {
                let z = k as f32 * g.h.cell;
                let row = g.row(x as f32, z);
                if row < top {
                    for r in row.ceil().max(0.0) as usize..(top.ceil().max(0.0) as usize).min(H) {
                        let t = if last - row > 0.01 {
                            ((last - r as f32) / (last - row)).clamp(0.0, 1.0)
                        } else {
                            1.0
                        };
                        far[r * W + x] = (z - g.h.cell * (1.0 - t)).max(0.0);
                    }
                    top = row;
                }
                last = row;
            }
        }
        for (i, z) in far.iter().enumerate().filter(|(_, z)| **z < f32::MAX) {
            let s = g.spot((i % W) as f32, *z);
            let mut d = paint(&s);
            d.west = tones(d.west, b.tones, 0.2);
            d.east = tones(d.east, b.tones, 0.2);
            self.set(i, *z, d);
        }
        self.strokes(g, &far, b, way, paint);
    }

    fn strokes(
        &mut self,
        g: &Ground,
        far: &[f32],
        b: Brush,
        way: impl Fn(&Spot) -> (f32, f32),
        paint: impl Fn(&Spot) -> Dab,
    ) {
        let (nx, ny) = ((W as f32 / b.step).round() as i32, (H as f32 / b.step) as i32);
        for pass in 0..4 {
            for j in (pass / 2..ny).step_by(2) {
                for i in (pass % 2..nx).step_by(2) {
                    let x = (i as f32 + hash(i, j, b.seed)) * W as f32 / nx as f32;
                    let y = (j as f32 + hash(i, j, b.seed + 1)) * b.step;
                    let at = (y as usize).min(H - 1) * W + (x as usize).min(W - 1);
                    if far[at] == f32::MAX {
                        continue;
                    }
                    let s = g.spot((at % W) as f32, far[at]);
                    let long = b.long * (0.7 + 0.6 * hash(i, j, b.seed + 2));
                    let way = way(&s);
                    let mut d = paint(&s);
                    let (w, e) = self.along((x, y), way, long, far, far[at], (d.west, d.east));
                    d.west = tones(w, b.tones, 0.0);
                    d.east = tones(e, b.tones, 0.0);
                    self.stroke((x, y), way, (long, b.wide), far, far[at], d);
                }
            }
        }
    }

    /// The mean light along the way of a stroke, as far as it stays on the same piece of ground.
    fn along(
        &self,
        at: (f32, f32),
        way: (f32, f32),
        long: f32,
        far: &[f32],
        z: f32,
        here: (f32, f32),
    ) -> (f32, f32) {
        let k = long / (way.0 * way.0 + way.1 * way.1).sqrt().max(1e-3);
        let (mut w, mut e, mut n) = (here.0, here.1, 1.0);
        for t in [-0.8, -0.4, 0.4, 0.8] {
            let (x, y) = ((at.0 + way.0 * k * t) as i32, (at.1 + way.1 * k * t) as i32);
            if (0..H as i32).contains(&y) {
                let i = y as usize * W + x.rem_euclid(W as i32) as usize;
                let d = self.dab[i];
                if far[i] < f32::MAX
                    && (far[i] - z).abs() < 26.0
                    && (d.west - here.0).abs().max((d.east - here.1).abs()) < 0.4
                {
                    w += d.west;
                    e += d.east;
                    n += 1.0;
                }
            }
        }
        (w / n, e / n)
    }

    /// One stroke of the brush. It stops where the ground breaks off and where light turns into shade.
    fn stroke(&mut self, at: (f32, f32), way: (f32, f32), size: (f32, f32), far: &[f32], z: f32, d: Dab) {
        let long = (way.0 * way.0 + way.1 * way.1).sqrt().max(1e-3);
        let (ux, uy) = (way.0 / long, way.1 / long);
        let (rx, ry) = ((ux * size.0).abs() + size.1, (uy * size.0).abs() + size.1);
        for y in (at.1 - ry).floor().max(0.0) as i32..=((at.1 + ry).ceil() as i32).min(H as i32 - 1) {
            for x in (at.0 - rx).floor() as i32..=(at.0 + rx).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
                let (a, b) = ((dx * ux + dy * uy) / size.0, (dy * ux - dx * uy) / size.1);
                if a * a + b * b > 1.0 {
                    continue;
                }
                let i = y as usize * W + x.rem_euclid(W as i32) as usize;
                let old = self.dab[i];
                let apart = (old.west - d.west).abs().max((old.east - d.east).abs());
                if far[i] < f32::MAX && (far[i] - z).abs() < 26.0 && apart < 0.34 {
                    self.dab[i] = d;
                }
            }
        }
    }

    /// Sets a stamp with its stem at `x` on `row`, at depth `z`.
    fn stamp(
        &mut self,
        s: &Stamp,
        at: (i32, i32),
        z: f32,
        flip: bool,
        paint: impl Fn(Part, f32, f32) -> Dab,
    ) {
        for j in 0..s.h {
            let r = at.1 - s.h + 1 + j;
            if r < 0 || r >= H as i32 {
                continue;
            }
            for i in 0..s.w {
                let k = if flip { s.w - 1 - i } else { i };
                let (part, w, e) = s.px[(j * s.w + k) as usize];
                let x = (at.0 - s.w / 2 + i).rem_euclid(W as i32) as usize;
                let to = r as usize * W + x;
                if part != Part::None && self.deep[to] >= z {
                    let (w, e) = if flip { (e, w) } else { (w, e) };
                    self.set(to, z, paint(part, w, e));
                }
            }
        }
    }

    /// Lets mist pool in the hollows: `much` of it on the valley floor, gone `high` art pixels above.
    fn mist(&mut self, v: View, much: f32, high: f32, seed: u32) {
        const MIST: Rgb = rgb(222, 232, 238);
        let drift = Noise::new(11, 60.0, seed);
        for i in 0..W * H {
            let z = self.deep[i];
            if z == f32::MAX {
                continue;
            }
            let up = (v.foot - z * v.rise - (i / W) as f32).max(0.0);
            let m =
                much * (-up / high).exp() * (0.65 + 0.5 * drift.rough((i % W) as f32, z, 2)).clamp(0.0, 1.0);
            let d = &mut self.dab[i];
            d.own = mix(d.own, MIST, m);
            d.west = lerp(d.west, 0.6, m);
            d.east = lerp(d.east, 0.6, m);
            d.snow *= 1.0 - m;
            d.leaf *= 1.0 - m;
        }
    }

    fn strip(&self) -> Strip {
        let b = |v: f32| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        let there = |i: usize| self.deep[i] < f32::MAX;
        let color = self
            .dab
            .iter()
            .enumerate()
            .map(|(i, d)| if there(i) { [b(d.own[0]), b(d.own[1]), b(d.own[2]), 255] } else { [0; 4] });
        let form = self.dab.iter().enumerate().map(|(i, d)| {
            if there(i) { [b(d.west), b(d.east), b(d.snow), b(d.leaf)] } else { [128, 128, 0, 0] }
        });
        Strip { color: color.collect(), form: form.collect() }
    }
}

// ---------------- Trees ----------------

#[derive(Clone, Copy, PartialEq)]
enum Part {
    None,
    Leaf,
    Bark,
}

/// A small thing painted once and set down many times: its parts with the light from west and east.
#[derive(Clone)]
struct Stamp {
    w: i32,
    h: i32,
    px: Vec<(Part, f32, f32)>,
}

/// One touch of a round brush, in one tone.
#[derive(Clone, Copy)]
struct Touch {
    x: f32,
    y: f32,
    z: f32,
    r: f32,
    west: f32,
    east: f32,
}

impl Stamp {
    fn new(w: i32, h: i32) -> Self {
        Self { w, h, px: vec![(Part::None, 0.0, 0.0); (w * h) as usize] }
    }
    fn trunk(&mut self, from: f32, half: f32) {
        let mid = self.w as f32 * 0.5;
        for j in from.max(0.0) as i32..self.h {
            for i in 0..self.w {
                let x = i as f32 + 0.5 - mid;
                if x.abs() < half {
                    self.px[(j * self.w + i) as usize] =
                        (Part::Bark, if x < 0.0 { 0.5 } else { 0.2 }, if x > 0.0 { 0.5 } else { 0.2 });
                }
            }
        }
    }
    fn touch(&mut self, t: &Touch) {
        let (rw, rh) = (t.r * 1.12, t.r * 0.92);
        for j in ((t.y - rh).floor() as i32).max(0)..=((t.y + rh).ceil() as i32).min(self.h - 1) {
            for i in ((t.x - rw).floor() as i32).max(0)..=((t.x + rw).ceil() as i32).min(self.w - 1) {
                let (dx, dy) = ((i as f32 + 0.5 - t.x) / rw, (j as f32 + 0.5 - t.y) / rh);
                if dx * dx + dy * dy <= 1.0 {
                    self.px[(j * self.w + i) as usize] = (Part::Leaf, t.west, t.east);
                }
            }
        }
    }
}

/// A leafy crown: a few boughs inside a large round shape, each covered with touches of the brush.
/// `r` is half its width, `tall` its height against its width, `stem` how much bare trunk stands under it.
fn crown(r: f32, tall: f32, stem: f32, seed: u32) -> Stamp {
    let n = |k: i32, j: i32| hash(k, j, seed.wrapping_mul(31) + 7);
    let (rx, ry) = (r, r * tall * (0.9 + 0.2 * n(0, 0)));
    let mut s = Stamp::new((rx * 2.9).ceil() as i32 | 1, (ry * 2.5 + stem).ceil() as i32);
    let (cx, cy) = (s.w as f32 * 0.5, ry * 1.38);
    let mut boughs: Vec<([f32; 3], f32)> = vec![([0.0, 0.0, -0.05], 0.62)];
    let large = if r < 4.0 { 3 } else { 7 };
    for k in 0..large {
        let a = (k as f32 + 0.8 * n(k, 1)) / large as f32 * TAU + 0.4;
        let q = 0.50 + 0.22 * n(k, 2);
        boughs.push(([a.cos() * q, a.sin() * q, 0.10 + 0.25 * n(k, 4)], 0.30 + 0.17 * n(k, 3)));
    }
    let size = (0.9 + r * 0.085).min(3.4);
    let mut touches: Vec<Touch> = Vec::new();
    for (b, (c, br)) in boughs.iter().enumerate() {
        let b = b as i32;
        for k in 0..((br * r / size).powi(2) * 3.0).ceil().max(4.0) as i32 {
            let (u, v) = (n(k, 20 + b) * TAU, n(k, 50 + b).sqrt());
            let m = [u.cos() * v, u.sin() * v, (1.0 - v * v).max(0.0).sqrt()];
            let p: [f32; 3] = std::array::from_fn(|i| c[i] + m[i] * br);
            let hull = [p[0], p[1] + 0.12, 0.45];
            let (west, east) = both(std::array::from_fn(|i| hull[i] * 0.75 + m[i] * 0.55));
            // Shade between the boughs and under the crown.
            let deep = 0.55 + 0.45 * smooth(0.05, 0.6, p[2]);
            let low = 1.0 - 0.55 * smooth(0.25, -0.75, p[1]);
            let f = |v: f32| tones(v * deep * low * 1.1 + (n(k, 80 + b) - 0.5) * 0.08, 5.0, 0.0).max(0.12);
            touches.push(Touch {
                x: cx + p[0] * rx,
                y: cy - p[1] * ry,
                z: p[2],
                r: size * (0.75 + 0.5 * n(k, 90)),
                west: f(west),
                east: f(east),
            });
        }
    }
    touches.sort_by(|a, b| a.z.total_cmp(&b.z));
    s.trunk(cy, (r * 0.08).max(0.5));
    for t in &touches {
        s.touch(t);
    }
    s
}

/// A fir: skirts of branches hanging one over the other.
fn fir(tall: f32, seed: u32) -> Stamp {
    let n = |k: i32, j: i32| hash(k, j, seed.wrapping_mul(17) + 3);
    let half = (tall * (0.19 + 0.05 * n(0, 0))).max(1.2);
    let tiers = (2.2 + tall / 7.5).min(9.0).floor();
    let mut s = Stamp::new(((half * 2.3).ceil() as i32 + 1) | 1, tall.ceil() as i32 + 1);
    let cx = s.w as f32 * 0.5;
    s.trunk(tall * 0.8, (tall * 0.028).max(0.5));
    let skirts: Vec<(f32, f32, f32)> = (0..tiers as i32)
        .map(|t| {
            let at = |k: f32| tall * 0.93 * (k / tiers).max(0.0);
            (
                at(t as f32 - 0.75),
                at(t as f32 + 1.0),
                half * ((t as f32 + 1.0) / tiers).powf(0.85) * (0.9 + 0.2 * n(t, 5)),
            )
        })
        .collect();
    for j in 0..s.h {
        for i in 0..s.w {
            let (x, y) = (i as f32 + 0.5 - cx, j as f32 + 0.3);
            // The upper skirt hangs over the lower one.
            let hit = skirts.iter().enumerate().find_map(|(t, (top, low, wide))| {
                let u = (y - top) / (low - top);
                let end = 1.0
                    - 0.22 * n((x / 1.6).floor() as i32, t as i32 + 9) * (tall / 14.0).min(1.0)
                    - 0.10 * (x.abs() / wide);
                let reach = wide * u.max(0.0).powf(0.9) + 0.45;
                (u >= 0.0 && u < end && x.abs() < reach).then_some((u, x / reach.max(1.0)))
            });
            if let Some((u, k)) = hit {
                let (a, b) = both([k * 1.2, 0.35, 0.6]);
                // Light lies on the ends of the branches, shade under the skirt above.
                let on = 0.45 + 0.75 * smooth(0.25, 0.95, u);
                let f = |v: f32| tones(v * on, 5.0, 0.16).max(0.10);
                s.px[(j * s.w + i) as usize] = (Part::Leaf, f(a), f(b));
            }
        }
    }
    s
}

/// Trees of one kind in several sizes and shapes.
struct Grove {
    by_size: Vec<Vec<Stamp>>,
    small: f32,
    large: f32,
}
impl Grove {
    const SIZES: usize = 5;
    const SHAPES: u32 = 6;
    fn new(small: f32, large: f32, seed: u32, make: impl Fn(f32, u32) -> Stamp) -> Self {
        let size = |s: usize| lerp(small, large, s as f32 / (Self::SIZES - 1) as f32);
        let shapes = |s: usize| (0..Self::SHAPES).map(|k| make(size(s), seed + s as u32 * 16 + k)).collect();
        Self { by_size: (0..Self::SIZES).map(shapes).collect(), small, large }
    }
    fn pick(&self, size: f32, dice: f32) -> &Stamp {
        let n = (Self::SIZES - 1) as f32;
        let s = ((size - self.small) / (self.large - self.small) * n + 0.5).clamp(0.0, n) as usize;
        &self.by_size[s][(dice * Self::SHAPES as f32) as usize % Self::SHAPES as usize]
    }
}

// ---------------- Lay of the land ----------------

/// One mass of a mountain range: where it stands, how far back (0 front, 1 behind), how wide, how deep (share of
/// the depth), how high.
struct Mass(f32, f32, f32, f32, f32);

struct Range {
    masses: &'static [Mass],
    deep: usize,
    ages: usize,
    water: Wear,
    /// Height of its highest crest in art pixels.
    high: f32,
    round: f32,
    seed: u32,
}

/// The shortest way from `a` to `b` round the strip.
fn apart(a: f32, b: f32) -> f32 {
    let d = b - a;
    d - (d / W as f32).round() * W as f32
}

/// Mountains: masses pushed up while rivers carve them, first roughly, then finer.
fn range(r: &Range) -> Field {
    let unrest = Noise::new(24, 90.0, r.seed);
    let lift = Field::new(4, r.deep, |x, z| {
        let mut s: f32 = 0.05;
        for m in r.masses {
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
struct Hill(f32, f32, f32, f32, f32, f32);

fn hills(list: &[Hill], deep: usize, unrest: f32, seed: u32) -> Field {
    let (n, n2) = (Noise::new(9, 170.0, seed), Noise::new(31, 60.0, seed + 7));
    let hump = |t: f32| if t.abs() < 1.0 { 0.5 + 0.5 * (t * PI).cos() } else { 0.0 };
    Field::new(4, deep, |x, z| {
        let mut sum = 0.0f32;
        for m in list {
            let dx = apart(m.0, x);
            let k = m.5 * hump(dx / if dx < 0.0 { m.1 } else { m.2 }) * hump((z / deep as f32 - m.3) / m.4);
            // Where two hills meet they flow into each other.
            sum = (sum * sum + k * k).sqrt();
        }
        sum + unrest * (n.at(x, z) * 0.7 + n2.at(x, z) * 0.3) * (0.3 + sum * 0.03)
    })
    .finer()
}

/// Sets trees on the ground from the back to the front, wherever `here` wants one. Near rows stand further apart.
fn plant(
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
fn pools(x: f32, z: f32, seed: u32) -> f32 {
    let n = Noise::new(7, 110.0, seed);
    lerp(0.50, 1.12, smooth(-0.22, 0.22, n.rough(x, z, 2)))
}

// ---------------- Green woods ----------------

const FAR: Range = Range {
    masses: &[
        Mass(420.0, 0.56, 230.0, 0.50, 1.0),
        Mass(610.0, 0.50, 150.0, 0.40, 0.62),
        Mass(250.0, 0.46, 150.0, 0.34, 0.46),
        Mass(900.0, 0.60, 170.0, 0.36, 0.30),
        Mass(1130.0, 0.5, 160.0, 0.36, 0.24),
        Mass(1370.0, 0.6, 180.0, 0.44, 0.56),
        Mass(1640.0, 0.55, 150.0, 0.45, 0.80),
        Mass(1760.0, 0.62, 170.0, 0.45, 0.66),
        Mass(2000.0, 0.55, 170.0, 0.36, 0.28),
    ],
    deep: 288,
    ages: 60,
    water: Wear { bite: 0.10, spring: 12.0, steep: 0.85 },
    high: 112.0,
    round: 0.0,
    seed: 5,
};
const HIGH_WOODS: Range = Range {
    masses: &[
        Mass(130.0, 0.55, 250.0, 0.5, 0.80),
        Mass(480.0, 0.60, 170.0, 0.4, 0.35),
        Mass(850.0, 0.52, 260.0, 0.5, 1.0),
        Mass(1240.0, 0.6, 180.0, 0.4, 0.20),
        Mass(1560.0, 0.5, 230.0, 0.5, 0.72),
        Mass(1860.0, 0.6, 130.0, 0.4, 0.22),
    ],
    deep: 200,
    ages: 36,
    water: Wear { bite: 0.06, spring: 10.0, steep: 0.6 },
    high: 66.0,
    round: 0.5,
    seed: 25,
};

fn far_range() -> Canvas {
    let g = Ground::new(range(&FAR), View { foot: 255.0, rise: 0.13 }, 1.0, 14.0);
    let mut c = Canvas::new();
    let ragged = Noise::new(48, 40.0, 77);
    let b = Brush { step: 3.6, long: 5.5, wide: 2.5, tones: 6.0, seed: 3 };
    c.ground(
        &g,
        b,
        |s| s.fall,
        |s| {
            let line = 62.0 + 22.0 * ragged.rough(s.x, s.z, 3) - s.open * 30.0;
            let snow = smooth(line - 2.0, line + 2.0, s.high);
            let rock = mix(rgb(120, 122, 118), rgb(148, 134, 126), smooth(0.2, 0.8, s.steep));
            let own = mix(rock, rgb(246, 248, 250), snow);
            Dab { own, west: s.west, east: s.east, snow: 1.0, leaf: 0.0 }
        },
    );
    c
}

fn high_woods() -> Canvas {
    let g = Ground::new(range(&HIGH_WOODS), View { foot: 255.0, rise: 0.17 }, 1.0, 14.0);
    let mut c = Canvas::new();
    let b = Brush { step: 3.0, long: 4.0, wide: 1.6, tones: 6.0, seed: 13 };
    let light = |s: &Spot, v: f32| v * pools(s.x, s.z, 301);
    let mass = Noise::new(20, 50.0, 31);
    let wood = |x: f32, z: f32| mass.rough(x, z, 2) > -0.22;
    let (dark, pale) = (rgb(56, 90, 74), rgb(104, 134, 88));
    c.ground(
        &g,
        b,
        |s| s.fall,
        |s| {
            let own = if wood(s.x, s.z) { dark } else { pale };
            Dab { own, west: light(s, s.west) * 0.8, east: light(s, s.east) * 0.8, snow: 0.8, leaf: 0.7 }
        },
    );
    let firs = Grove::new(3.0, 7.0, 19, fir);
    plant(
        &mut c,
        &g,
        (3.0, 4.4),
        41,
        |x, z, _| wood(x, z),
        |c, s, row, near, dice| {
            let own = mix(rgb(52, 86, 74), rgb(62, 98, 76), dice);
            let (gw, ge) = (light(s, s.west), light(s, s.east));
            c.stamp(firs.pick(lerp(3.0, 6.5, near), dice), (s.x as i32, row), s.z, dice > 0.5, |_, w, e| {
                Dab { own, west: w * (0.3 + 1.2 * gw), east: e * (0.3 + 1.2 * ge), snow: 0.8, leaf: 0.25 }
            });
        },
    );
    c.mist(g.view, 0.55, 14.0, 71);
    c
}

/// A stretch of country with woods and meadows.
struct Vale {
    hills: &'static [Hill],
    deep: usize,
    rise: f32,
    foot: f32,
    /// Half width of a crown at the back and in front.
    trees: (f32, f32),
    mist: (f32, f32),
    seed: u32,
}

fn vale(v: &Vale) -> Canvas {
    let g = Ground::new(hills(v.hills, v.deep, 5.0, v.seed), View { foot: v.foot, rise: v.rise }, 1.6, 26.0);
    let mut c = Canvas::new();
    let light = |s: &Spot, l: f32| (l * pools(s.x, s.z, v.seed + 300)).clamp(0.0, 1.0);
    let b = Brush { step: 3.4, long: 7.0, wide: 1.5, tones: 7.0, seed: v.seed };
    c.ground(
        &g,
        b,
        |s| (1.0, s.fall.0 * 0.4),
        |s| Dab {
            own: rgb(136, 160, 78),
            west: light(s, s.west),
            east: light(s, s.east),
            snow: 0.9,
            leaf: 0.9,
        },
    );
    let (lo, hi) = v.trees;
    let oaks = Grove::new(lo, hi, v.seed, |r, k| crown(r, 0.82, r * 0.5, k));
    let firs = Grove::new(lo * 2.6, hi * 3.2, v.seed, fir);
    let wood = Noise::new(12, 100.0, v.seed + 31);
    let kind = Noise::new(8, 90.0, v.seed + 37);
    plant(
        &mut c,
        &g,
        (lo * 1.35, hi * 1.35),
        v.seed + 41,
        |x, z, _| wood.rough(x, z, 2) > -0.08,
        |c, s, row, near, dice| {
            let conifer = kind.rough(s.x, s.z, 2) + (dice - 0.5) * 0.2 > 0.14;
            let size = lerp(lo, hi, near) * (0.8 + 0.4 * dice);
            let shape = dice * 7.0 % 1.0;
            let (own, st) = if conifer {
                (mix(rgb(40, 78, 62), rgb(54, 94, 64), shape), firs.pick(size * 2.9, shape))
            } else {
                (mix(rgb(80, 118, 52), rgb(112, 138, 58), shape), oaks.pick(size, shape))
            };
            let (gw, ge) = (light(s, s.west), light(s, s.east));
            c.stamp(st, (s.x as i32, row + 1), s.z, dice > 0.5, |p, w, e| Dab {
                own: if p == Part::Bark { rgb(92, 76, 62) } else { own },
                west: (w * (0.35 + 1.2 * gw)).min(1.0),
                east: (e * (0.35 + 1.2 * ge)).min(1.0),
                snow: 0.8,
                leaf: if conifer { 0.15 } else { 1.0 },
            });
        },
    );
    c.mist(g.view, v.mist.0, v.mist.1, v.seed + 71);
    c
}

const VALE: Vale = Vale {
    hills: &[
        Hill(280.0, 280.0, 330.0, 0.80, 0.5, 34.0),
        Hill(1130.0, 330.0, 360.0, 0.78, 0.5, 42.0),
        Hill(1500.0, 120.0, 140.0, 0.6, 0.4, 14.0),
        Hill(1800.0, 210.0, 200.0, 0.84, 0.4, 26.0),
    ],
    deep: 180,
    rise: 0.29,
    foot: 255.0,
    trees: (2.4, 4.6),
    mist: (0.6, 11.0),
    seed: 45,
};
const NEAR: Vale = Vale {
    hills: &[
        Hill(210.0, 260.0, 330.0, 0.75, 0.5, 42.0),
        Hill(1080.0, 300.0, 280.0, 0.78, 0.5, 46.0),
        Hill(1780.0, 260.0, 230.0, 0.75, 0.5, 36.0),
    ],
    deep: 190,
    rise: 0.40,
    foot: 255.0,
    trees: (4.6, 9.0),
    mist: (0.6, 14.0),
    seed: 65,
};
const CLOSE: Vale = Vale {
    hills: &[Hill(350.0, 300.0, 360.0, 0.8, 0.5, 44.0), Hill(1300.0, 330.0, 320.0, 0.8, 0.5, 40.0)],
    deep: 240,
    rise: 0.56,
    foot: 255.0,
    trees: (9.0, 20.0),
    mist: (0.5, 16.0),
    seed: 85,
};

pub fn stand(_place: Place, layer: usize) -> Stand {
    Stand {
        pace: [0.03, 0.06, 0.12, 0.22, 0.38][layer],
        foot: [6.0, 26.0, 60.0, 112.0, 205.0][layer],
        haze: [0.58, 0.42, 0.26, 0.14, 0.06][layer],
    }
}
pub fn paint(_place: Place, layer: usize) -> Strip {
    match layer {
        0 => far_range(),
        1 => high_woods(),
        2 => vale(&VALE),
        3 => vale(&NEAR),
        _ => vale(&CLOSE),
    }
    .strip()
}
pub fn clouds(_seed: u64, _layer: usize) -> Strip {
    Canvas::new().strip()
}
