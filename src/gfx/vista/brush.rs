//! The canvas and the brush.

use super::base::{Noise, Rgb, hash, lerp, mix, rgb, tones};
use super::relief::{Ground, Spot, View};
use super::stamp::Stamp;
use super::tree::Sprite;
use super::{H, Strip, W};

// ---------------- The canvas ----------------

/// What the brush leaves on one art pixel.
#[derive(Clone, Copy, Default)]
pub struct Dab {
    pub own: Rgb,
    pub west: f32,
    pub east: f32,
    pub snow: f32,
    pub leaf: f32,
}

impl Dab {
    /// What is left of it behind so much air: paler, cooler, in even light.
    pub fn behind(self, air: f32) -> Self {
        const AIR: Rgb = rgb(150, 170, 176);
        Self {
            own: mix(self.own, AIR, air),
            west: lerp(self.west, 0.42, air),
            east: lerp(self.east, 0.42, air),
            ..self
        }
    }
}

#[derive(Clone)]
pub struct Canvas {
    pub dab: Vec<Dab>,
    /// How far behind the front edge each pixel lies; nothing is painted where it is endless.
    pub deep: Vec<f32>,
}

/// How a brush is held: distance between touches, half length, half width, and into how many tones it brings the light.
#[derive(Clone, Copy)]
pub struct Brush {
    pub step: f32,
    pub long: f32,
    pub wide: f32,
    pub tones: f32,
    pub seed: u32,
}

impl Canvas {
    pub fn new() -> Self {
        Self { dab: vec![Dab::default(); W * H], deep: vec![f32::MAX; W * H] }
    }
    pub fn set(&mut self, i: usize, z: f32, d: Dab) {
        self.dab[i] = d;
        self.deep[i] = z;
    }

    /// Paints ground from its front to its back with strokes that follow `way` (the fall of the slope, or level).
    /// What lies behind a crest is hidden.
    pub fn ground(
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
        // A coarse first coat, one colour for four art pixels, since the strokes cover nearly all of it.
        let mut coat: Vec<Option<Dab>> = vec![None; W / 2 * H.div_ceil(2)];
        for (i, z) in far.iter().enumerate().filter(|(_, z)| **z < f32::MAX) {
            let (x, y) = (i % W, i / W);
            let d = coat[y / 2 * (W / 2) + x / 2].get_or_insert_with(|| {
                let d = paint(&g.spot(x as f32, *z));
                Dab { west: tones(d.west, b.tones, 0.2), east: tones(d.east, b.tones, 0.2), ..d }
            });
            self.set(i, *z, *d);
        }
        self.strokes(g, &far, b, way, paint);
    }

    pub fn strokes(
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
    pub fn along(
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
    pub fn stroke(&mut self, at: (f32, f32), way: (f32, f32), size: (f32, f32), far: &[f32], z: f32, d: Dab) {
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
    pub fn stamp(&mut self, s: &Stamp, at: (i32, i32), z: f32, flip: bool, paint: impl Fn(f32, f32) -> Dab) {
        for j in 0..s.h {
            let r = at.1 - s.h + 1 + j;
            if r < 0 || r >= H as i32 {
                continue;
            }
            for i in 0..s.w {
                let k = if flip { s.w - 1 - i } else { i };
                let Some((w, e)) = s.px[(j * s.w + k) as usize] else { continue };
                let x = (at.0 - s.w / 2 + i).rem_euclid(W as i32) as usize;
                let to = r as usize * W + x;
                if self.deep[to] >= z {
                    let (w, e) = if flip { (e, w) } else { (w, e) };
                    self.set(to, z, paint(w, e));
                }
            }
        }
    }

    /// Sets a sprite with its foot at `x` on `row`, at depth `z`, in the light `on` of the place (from west, from east),
    /// with `air` between it and us.
    pub fn place(&mut self, s: &Sprite, at: (i32, i32), z: f32, on: (f32, f32), air: f32) {
        for (i, (near, d)) in s.px.iter().enumerate() {
            let (i, w) = (i as i32, s.w);
            let row = at.1 + i / w - s.foot.1;
            if *near == f32::MIN || !(0..H as i32).contains(&row) {
                continue;
            }
            let to = row as usize * W + (at.0 + i % w - s.foot.0).rem_euclid(W as i32) as usize;
            if self.deep[to] >= z {
                self.set(to, z, Dab { west: d.west * on.0, east: d.east * on.1, ..*d }.behind(air));
            }
        }
    }

    /// Lets mist pool in the hollows: `much` of it on the valley floor, gone `high` art pixels above.
    pub fn mist(&mut self, v: View, much: f32, high: f32, seed: u32) {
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

    pub fn strip(&self) -> Strip {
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
