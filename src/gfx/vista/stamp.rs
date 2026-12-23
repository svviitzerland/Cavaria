//! The tiny firs of a wood on a far ridge: painted once in a few sizes and shapes, set down many times.

use super::base::{hash, lerp, smooth, tones};
use super::relief::both;

/// A small tree: the light on each of its art pixels from west and east, where it has any.
pub struct Stamp {
    pub w: i32,
    pub h: i32,
    pub px: Vec<Option<(f32, f32)>>,
}

/// A fir a few art pixels high: a slim cone, a little lopsided, with light on the ends of its branches.
fn fir(tall: f32, seed: u32) -> Stamp {
    let n = |k: i32| hash(k, 0, seed.wrapping_mul(17) + 3);
    let half = (tall * (0.22 + 0.07 * n(0))).max(1.2);
    let (w, h) = (((half * 2.3).ceil() as i32 + 1) | 1, tall.ceil() as i32 + 1);
    let mut s = Stamp { w, h, px: vec![None; (w * h) as usize] };
    for j in 0..h {
        let down = (j as f32 / (h - 1) as f32).powf(0.85);
        let (left, right) = (half * down * (0.8 + 0.4 * n(j + 9)), half * down * (0.8 + 0.4 * n(j + 40)));
        for i in 0..w {
            let x = i as f32 + 0.5 - w as f32 * 0.5;
            let reach = if x < 0.0 { left } else { right } + 0.45;
            if x.abs() < reach {
                let (a, b) = both([x / reach.max(1.0) * 1.2, 0.35, 0.6]);
                let on = lerp(0.70, 1.15, n(j + 70)) * smooth(1.6, 0.4, down);
                let f = |v: f32| tones(v * on, 5.0, 0.16).max(0.10);
                s.px[(j * w + i) as usize] = Some((f(a), f(b)));
            }
        }
    }
    s
}

/// Firs in several sizes and shapes.
pub struct Grove {
    by_size: Vec<Vec<Stamp>>,
    small: f32,
    large: f32,
}
impl Grove {
    const SIZES: usize = 5;
    const SHAPES: u32 = 6;
    pub fn new(small: f32, large: f32, seed: u32) -> Self {
        let size = |s: usize| lerp(small, large, s as f32 / (Self::SIZES - 1) as f32);
        let shapes = |s: usize| (0..Self::SHAPES).map(|k| fir(size(s), seed + s as u32 * 16 + k)).collect();
        Self { by_size: (0..Self::SIZES).map(shapes).collect(), small, large }
    }
    pub fn pick(&self, size: f32, dice: f32) -> &Stamp {
        let n = (Self::SIZES - 1) as f32;
        let s = ((size - self.small) / (self.large - self.small) * n + 0.5).clamp(0.0, n) as usize;
        &self.by_size[s][(dice * Self::SHAPES as f32) as usize % Self::SHAPES as usize]
    }
}
