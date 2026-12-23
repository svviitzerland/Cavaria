//! Tiny pixel-art painter. Shapes carry ids so bevels, normals, shading and outlines are automatic.
use crate::sim::rng::hash2;

pub type Rgb = [u8; 3];

#[derive(Clone)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub rgba: Vec<[u8; 4]>,
    /// Surface height, for normals.
    pub z: Vec<f32>,
    /// Self-illumination 0..=255.
    pub glow: Vec<u8>,
    /// How strongly this pixel answers an echo ring.
    pub echo: Vec<u8>,
    id: Vec<u16>,
    /// When set, normals wrap inside cells of this size (seamless sheets).
    pub wrap: i32,
    next: u16,
    cur_glow: u8,
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| {
        (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).clamp(0.0, 255.0) as u8
    })
}
/// Five tones from shadow to highlight. Shadows drift to violet, highlights to warm light.
pub fn ramp(c: Rgb) -> [Rgb; 5] {
    [
        mix(c, [26, 16, 52], 0.58),
        mix(c, [40, 26, 72], 0.28),
        c,
        mix(c, [255, 236, 196], 0.22),
        mix(c, [255, 246, 220], 0.46),
    ]
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        let n = (w * h) as usize;
        Canvas {
            w,
            h,
            rgba: vec![[0; 4]; n],
            z: vec![0.0; n],
            glow: vec![0; n],
            echo: vec![0; n],
            id: vec![0; n],
            wrap: 0,
            next: 1,
            cur_glow: 0,
        }
    }
    fn i(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then_some((y * self.w + x) as usize)
    }
    pub fn px(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.i(x, y) {
            self.rgba[i] = [c[0], c[1], c[2], 255];
            self.id[i] = self.next;
            self.glow[i] = self.cur_glow;
        }
    }
    pub fn erase(&mut self, x: i32, y: i32) {
        if let Some(i) = self.i(x, y) {
            self.rgba[i] = [0; 4];
            self.id[i] = 0;
            self.glow[i] = 0;
        }
    }
    /// Following shapes glow with the given strength.
    pub fn lit(&mut self, g: u8) -> &mut Self {
        self.cur_glow = g;
        self
    }
    fn shape(&mut self, c: Rgb, inside: impl Fn(f32, f32) -> bool) -> &mut Self {
        self.next += 1;
        for y in 0..self.h {
            for x in 0..self.w {
                if inside(x as f32 + 0.5, y as f32 + 0.5) {
                    self.px(x, y, c);
                }
            }
        }
        self
    }
    pub fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgb) -> &mut Self {
        self.shape(c, |x, y| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0)
    }
    pub fn rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, c: Rgb) -> &mut Self {
        let (a, b, d, e) = (x0 as f32, y0 as f32, (x0 + w) as f32, (y0 + h) as f32);
        self.shape(c, |x, y| x > a && x < d && y > b && y < e)
    }
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Rgb) -> &mut Self {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = (dx * dx + dy * dy).max(0.001);
        self.shape(c, |x, y| {
            let t = (((x - a.0) * dx + (y - a.1) * dy) / l2).clamp(0.0, 1.0);
            (x - a.0 - dx * t).hypot(y - a.1 - dy * t) <= w * 0.5
        })
    }
    pub fn poly(&mut self, pts: &[(f32, f32)], c: Rgb) -> &mut Self {
        self.shape(c, |x, y| {
            let mut inside = false;
            let mut j = pts.len() - 1;
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[j]);
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    inside = !inside;
                }
                j = i;
            }
            inside
        })
    }
    /// Bevels every shape, shades in tones from an upper-left light and adds a dark outline.
    pub fn finish(mut self, bevel: f32, outline: bool) -> Self {
        let (w, h) = (self.w, self.h);
        let r = bevel.ceil() as i32;
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if self.id[i] == 0 {
                    continue;
                }
                let mut d = bevel;
                for dy in -r..=r {
                    for dx in -r..=r {
                        let same = self.i(x + dx, y + dy).is_some_and(|j| self.id[j] == self.id[i]);
                        if !same {
                            d = d.min((dx as f32).hypot(dy as f32) - 0.5);
                        }
                    }
                }
                let t = d / bevel;
                self.z[i] = bevel * (1.0 - (1.0 - t).powi(2)).max(0.0).sqrt();
            }
        }
        let src = self.rgba.clone();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if self.id[i] == 0 || self.glow[i] > 150 {
                    continue;
                }
                let (nx, ny) = self.slope(x, y);
                let l = -nx * 0.45 - ny * 0.85;
                let tone = if l > 0.55 {
                    4
                } else if l > 0.2 {
                    3
                } else if l > -0.35 {
                    2
                } else {
                    1
                };
                let c = ramp([src[i][0], src[i][1], src[i][2]])[tone];
                self.rgba[i] = [c[0], c[1], c[2], 255];
            }
        }
        if outline {
            let base = self.rgba.clone();
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    if self.id[i] != 0 {
                        continue;
                    }
                    let n = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .filter_map(|(a, b)| self.i(x + a, y + b))
                        .find(|j| self.id[*j] != 0 && self.glow[*j] < 150);
                    if let Some(j) = n {
                        let c = mix([base[j][0], base[j][1], base[j][2]], [18, 12, 34], 0.78);
                        self.rgba[i] = [c[0], c[1], c[2], 255];
                    }
                }
            }
        }
        self
    }
    /// Surface slope at a pixel, each component roughly -1..1.
    pub fn slope(&self, x: i32, y: i32) -> (f32, f32) {
        let z = |a: i32, b: i32| {
            let (mut a, mut b) = (a, b);
            if self.wrap > 0 {
                a = x.div_euclid(self.wrap) * self.wrap + a.rem_euclid(self.wrap);
                b = b.rem_euclid(self.wrap);
            }
            self.i(a, b).map_or(0.0, |i| self.z[i])
        };
        let gx = z(x - 1, y) - z(x + 1, y);
        let gy = z(x, y - 1) - z(x, y + 1);
        ((gx * 0.7).clamp(-1.0, 1.0), (gy * 0.7).clamp(-1.0, 1.0))
    }
    /// The mean colour of what is painted.
    pub fn mean(&self) -> [u8; 4] {
        let n = self.rgba.iter().filter(|c| c[3] > 0).count().max(1);
        let sum = |k: usize| self.rgba.iter().filter(|c| c[3] > 0).map(|c| c[k] as usize).sum::<usize>();
        [0, 1, 2, 3].map(|k| (sum(k) / n) as u8)
    }
    pub fn flipped(&self) -> Self {
        let mut o = self.clone();
        for y in 0..self.h {
            for x in 0..self.w {
                let (a, b) = ((y * self.w + x) as usize, (y * self.w + self.w - 1 - x) as usize);
                o.rgba[a] = self.rgba[b];
                o.z[a] = self.z[b];
            }
        }
        o
    }
}

/// Tileable value noise: lattice of `cells` across a `size` square.
pub fn tile_noise(x: f32, y: f32, size: f32, cells: i32, seed: i32) -> f32 {
    let (fx, fy) = (x / size * cells as f32, y / size * cells as f32);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - ix, fy - iy);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let g = |a: i32, b: i32| {
        (hash2(a.rem_euclid(cells) + seed * 131, b.rem_euclid(cells) + seed * 17) & 0xffff) as f32 / 65535.0
    };
    let (a, b) = (ix as i32, iy as i32);
    let top = g(a, b) + (g(a + 1, b) - g(a, b)) * s(tx);
    let bot = g(a, b + 1) + (g(a + 1, b + 1) - g(a, b + 1)) * s(tx);
    top + (bot - top) * s(ty)
}
/// Tileable Worley noise: distance to nearest and second nearest point, and the cell's random value.
pub fn tile_cells(x: f32, y: f32, size: f32, cells: i32, seed: i32) -> (f32, f32, f32) {
    let s = size / cells as f32;
    let (cx, cy) = ((x / s).floor() as i32, (y / s).floor() as i32);
    let (mut d1, mut d2, mut v) = (9e9f32, 9e9f32, 0.0);
    for j in cy - 1..=cy + 1 {
        for i in cx - 1..=cx + 1 {
            let h = hash2(i.rem_euclid(cells) + seed * 71, j.rem_euclid(cells) + seed * 37);
            let px = (i as f32 + 0.15 + 0.7 * (h & 255) as f32 / 255.0) * s;
            let py = (j as f32 + 0.15 + 0.7 * (h >> 8 & 255) as f32 / 255.0) * s;
            let d = (x - px).hypot(y - py);
            if d < d1 {
                (d2, d1) = (d1, d);
                v = (h >> 16 & 255) as f32 / 255.0;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (d1 / s, d2 / s, v)
}
