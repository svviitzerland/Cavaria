//! The paper a tree is painted on: every art pixel knows how near it is, so that the parts of a tree hide one another
//! as they should.
use crate::sim::rng::hash2;
use glam::{Vec2, Vec3, vec2, vec3};

/// Where the light comes from: the west, the east, the open sky.
pub const WEST: Vec3 = vec3(-0.66, 0.60, 0.45);
pub const EAST: Vec3 = vec3(0.66, 0.60, 0.45);
pub const SKY: Vec3 = vec3(0.0, 0.88, 0.475);
/// Light that finds its way to a place: from the west, the east, the open sky.
pub type Beams = [f32; 3];

/// A finished picture. Its bytes are what the sprite shader wants: colour and the beat a leaf flutters with, then the
/// slope of the surface and the light from the west and from the east.
pub struct Picture {
    pub w: i32,
    pub h: i32,
    /// Column of the foot, and the row the ground begins with.
    pub foot: (i32, i32),
    pub color: Vec<[u8; 4]>,
    pub relief: Vec<[u8; 4]>,
}

/// What the brush leaves on one art pixel.
#[derive(Clone, Copy)]
pub struct Dab {
    pub z: f32,
    pub own: Vec3,
    /// Light from the west and from the east.
    pub beam: Vec2,
    /// Which way the surface looks, right and up.
    pub face: Vec2,
    /// 0 for wood, or the beat a leaf moves with.
    pub beat: u8,
}
pub const NONE: Dab = Dab { z: f32::MIN, own: Vec3::ZERO, beam: Vec2::ZERO, face: Vec2::ZERO, beat: 0 };

pub struct Sheet {
    pub w: i32,
    h: i32,
    pub foot: (i32, i32),
    pub px: Vec<Dab>,
}
impl Sheet {
    /// Room for `side` art pixels left and right of the foot, `up` over it and `down` under it.
    pub fn new(side: i32, up: i32, down: i32) -> Self {
        Self::over(side * 2 + 1, side, up, down)
    }
    /// The same, `w` art pixels wide in all.
    pub fn over(w: i32, side: i32, up: i32, down: i32) -> Self {
        let h = up + down;
        Self { w, h, foot: (side, up), px: vec![NONE; (w * h) as usize] }
    }
    /// The art pixels around a place, as index and offset from it, right and up.
    pub fn around(&self, at: Vec2, r: Vec2) -> impl Iterator<Item = (usize, Vec2)> + use<> {
        let c = vec2(self.foot.0 as f32 + 0.5 + at.x, self.foot.1 as f32 - at.y);
        let (x0, x1) = (((c.x - r.x).floor() as i32).max(0), ((c.x + r.x).ceil() as i32).min(self.w - 1));
        let (y0, y1) = (((c.y - r.y).floor() as i32).max(0), ((c.y + r.y).ceil() as i32).min(self.h - 1));
        let w = self.w;
        let off = move |x: i32, y: i32| vec2(x as f32 + 0.5 - c.x, c.y - y as f32 - 0.5);
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| ((y * w + x) as usize, off(x, y))))
    }
    pub fn put(&mut self, i: usize, d: Dab) {
        if d.z > self.px[i].z {
            self.px[i] = d;
        }
    }

    /// Where a part hangs before another, it throws a thin shade on what is behind it.
    fn edges(&mut self) {
        let z: Vec<f32> = self.px.iter().map(|d| d.z).collect();
        let at = |x: i32, y: i32| {
            let inside = x >= 0 && y >= 0 && x < self.w && y < self.h;
            if inside { z[(y * self.w + x) as usize] } else { f32::MIN }
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                let own = z[i] + 2.2;
                let over = |dx: i32, dy: i32| f32::from(u8::from(at(x + dx, y + dy) > own));
                let (up, w, e) = (over(0, -1), over(-1, 0).max(over(-1, -1)), over(1, 0).max(over(1, -1)));
                let k = vec2(1.0 - 0.30 * w - 0.08 * e, 1.0 - 0.30 * e - 0.08 * w) * (1.0 - 0.22 * up);
                self.px[i].beam *= k;
            }
        }
    }

    /// Takes away the foot where it would hang in the air: beside its own tile, on sides without level ground.
    fn stand(&mut self, sides: u8) {
        for (k, way) in [-1, 1].into_iter().enumerate().filter(|(k, _)| sides >> k & 1 == 0) {
            for up in 1 - (self.h - self.foot.1)..9 {
                for out in 9 + up.max(1) / 2 - k as i32..=self.foot.0 {
                    let i = ((self.foot.1 - up) * self.w + self.foot.0 + way * out) as usize;
                    if self.px[i].beat == 0 {
                        self.px[i] = NONE;
                    }
                }
            }
        }
    }

    /// The picture. `sides`: where the ground beside the tree is level, bit 0 west, bit 1 east.
    pub fn finish(mut self, sides: u8) -> Picture {
        self.stand(sides);
        self.whole().trimmed()
    }
    /// The picture with its empty edges.
    pub fn whole(mut self) -> Picture {
        self.edges();
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let slope = |v: f32| (v.clamp(-1.0, 1.0) * 127.0 + 128.0) as u8;
        let (mut color, mut relief) = (vec![[0; 4]; self.px.len()], vec![[128, 128, 0, 0]; self.px.len()]);
        for (i, d) in self.px.iter().enumerate().filter(|(_, d)| d.z > f32::MIN) {
            let own = d.own.to_array().map(byte);
            color[i] = [own[0], own[1], own[2], 255 - d.beat];
            relief[i] = [slope(d.face.x), slope(-d.face.y), byte(d.beam.x), byte(d.beam.y)];
        }
        Picture { w: self.w, h: self.h, foot: self.foot, color, relief }
    }
}
impl Picture {
    /// Without its empty edges.
    fn trimmed(self) -> Self {
        let full = |x: i32, y: i32| self.color[(y * self.w + x) as usize][3] > 0;
        let col = |x: &i32| (0..self.h).any(|y| full(*x, y));
        let row = |y: &i32| (0..self.w).any(|x| full(x, *y));
        let (x0, x1) = ((0..self.w).find(col).unwrap_or(0), (0..self.w).rev().find(col).unwrap_or(0));
        let (y0, y1) = ((0..self.h).find(row).unwrap_or(0), (0..self.h).rev().find(row).unwrap_or(0));
        let part = |v: &[[u8; 4]]| -> Vec<[u8; 4]> {
            let line = |y: i32| ((y * self.w + x0) as usize)..=((y * self.w + x1) as usize);
            (y0..=y1).flat_map(|y| v[line(y)].iter().copied()).collect()
        };
        let (color, relief) = (part(&self.color), part(&self.relief));
        Picture { w: x1 - x0 + 1, h: y1 - y0 + 1, foot: (self.foot.0 - x0, self.foot.1 - y0), color, relief }
    }
}

/// A number from 0 to 1 that belongs to three others.
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    (hash2(x.wrapping_add(seed as i32), y.wrapping_mul(31) ^ seed as i32) % 4096) as f32 / 4096.0
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn rgb(c: [u8; 3]) -> Vec3 {
    Vec3::from(c.map(|v| f32::from(v) / 255.0))
}
/// Brings light down to a few tones.
pub fn tones(v: f32) -> f32 {
    (v.clamp(0.0, 1.0) * 8.0).round() / 8.0
}
