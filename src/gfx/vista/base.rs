//! Small sums, noise and fields of numbers over the ground.

use super::W;

pub type Rgb = [f32; 3];

// ---------------- Small sums ----------------

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
pub const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}
/// Brings light down to `n` tones with a short soft step between them.
pub fn tones(v: f32, n: f32, soft: f32) -> f32 {
    let t = v.clamp(0.0, 1.0) * n;
    let i = t.floor();
    let step =
        if soft > 0.0 { smooth(0.5 - soft, 0.5 + soft, t - i) } else { f32::from(u8::from(t - i > 0.5)) };
    (i + step) / n
}

// ---------------- Noise ----------------

pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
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
pub struct Noise {
    /// Cells over the width of a strip, and how tall one of them is.
    pub across: i32,
    pub tall: f32,
    pub seed: u32,
}
impl Noise {
    pub const fn new(across: i32, tall: f32, seed: u32) -> Self {
        Self { across, tall, seed }
    }
    /// The same noise with another number of cells over the strip. Read at a fraction of `x` it would not come back to itself.
    pub const fn cells(self, across: i32) -> Self {
        Self { across, ..self }
    }
    pub fn at(&self, x: f32, y: f32) -> f32 {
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
    pub fn rough(&self, x: f32, y: f32, octaves: u32) -> f32 {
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
pub struct Field {
    pub w: usize,
    pub d: usize,
    /// Art pixels from one number to the next.
    pub cell: f32,
    pub v: Vec<f32>,
}
impl Field {
    /// A field `deep` art pixels from front to back, worked out from places in art pixels.
    pub fn new(cell: usize, deep: usize, f: impl Fn(f32, f32) -> f32) -> Self {
        let (w, d, c) = (W / cell, deep / cell, cell as f32);
        let mut v = Vec::with_capacity(w * d);
        for z in 0..d {
            v.extend((0..w).map(|x| f(x as f32 * c, z as f32 * c)));
        }
        Self { w, d, cell: c, v }
    }
    pub fn deep(&self) -> f32 {
        (self.d - 1) as f32 * self.cell
    }
    pub fn map(&self, f: impl Fn(f32) -> f32) -> Self {
        Self { v: self.v.iter().map(|v| f(*v)).collect(), ..*self }
    }
    /// Gives every place a new value out of the place and its old one.
    pub fn shape(&mut self, f: impl Fn(f32, f32, f32) -> f32) {
        let (w, c) = (self.w, self.cell);
        for (i, v) in self.v.iter_mut().enumerate() {
            *v = f((i % w) as f32 * c, (i / w) as f32 * c, *v);
        }
    }
    /// The value at a place given in art pixels.
    pub fn read(&self, x: f32, z: f32) -> f32 {
        let (x, z) = (x / self.cell, (z / self.cell).clamp(0.0, self.d as f32 - 1.001));
        let (i, j) = (x as usize, z as usize);
        let (fx, fz) = (x - i as f32, z - j as f32);
        let (a, b) = (i % self.w, (i + 1) % self.w);
        let (n, f) = (j * self.w, (j + 1) * self.w);
        lerp(lerp(self.v[n + a], self.v[n + b], fx), lerp(self.v[f + a], self.v[f + b], fx), fz)
    }
    /// Twice as fine in both directions, rounded off on the way (cubic B-spline).
    pub fn finer(&self) -> Self {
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
    /// Takes away everything that is narrower than `2 r` cells from west to east and leaves the rest as it is.
    pub fn only_broad(&self, r: usize) -> Self {
        let pass = |v: &[f32], pick: fn(f32, f32) -> f32, first: f32| -> Vec<f32> {
            let around = |row: &[f32], x: usize| {
                (0..=2 * r).fold(first, |m, k| pick(m, row[(x + k + self.w - r) % self.w]))
            };
            v.chunks(self.w).flat_map(|row| (0..self.w).map(move |x| around(row, x))).collect()
        };
        let low = pass(&self.v, f32::min, f32::MAX);
        Self { v: pass(&low, f32::max, f32::MIN), ..*self }
    }
    /// Averages over `r` cells to every side. Done twice, the box is nearly round.
    pub fn blur(&self, r: usize) -> Self {
        self.blur_once(r).blur_once(r)
    }
    pub fn blur_once(&self, r: usize) -> Self {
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
