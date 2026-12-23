//! Small deterministic RNG (PCG32) that can be saved with the world.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng(seed ^ 0x9E37_79B9_7F4A_7C15);
        r.u32();
        r.u32();
        r
    }
    pub fn u32(&mut self) -> u32 {
        let old = self.0;
        self.0 = old.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let xs = (((old >> 18) ^ old) >> 27) as u32;
        xs.rotate_right((old >> 59) as u32)
    }
    /// Uniform in `0.0..1.0`.
    pub fn f(&mut self) -> f32 {
        (self.u32() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }
    /// Uniform in `lo..hi` (returns `lo` when empty).
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.u32() % (hi - lo) as u32) as i32
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.int(0, items.len() as i32) as usize]
    }
}

/// Sine, the same to the last bit on every machine. The system's own may round another way, and
/// ground made on a server has to be what a guest's machine makes of the same seed.
pub fn sine(x: f32) -> f32 {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};
    let x = f64::from(x);
    let t = x - (x / TAU).round() * TAU;
    let t = if t.abs() > FRAC_PI_2 { PI.copysign(t) - t } else { t };
    // The series, from its smallest term up.
    let q = t * t;
    let s = (1..=9).rev().fold(1.0, |s, k| 1.0 - s * q / f64::from(2 * k * (2 * k + 1)));
    (t * s) as f32
}

/// Stateless hash for per-tile variation.
pub fn hash2(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x85EB_CA6B) ^ (y as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x27D4_EB2F);
    h ^ (h >> 13)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_is_a_sine() {
        for i in -40_000..40_000 {
            let x = i as f32 * 2.61;
            assert!((sine(x) - x.sin()).abs() < 2e-7, "{x}: {} {}", sine(x), x.sin());
        }
    }
}
