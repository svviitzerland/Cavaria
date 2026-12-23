//! The shape of open land: hills worn round, with brooks in their sides, long edges of rock, and mountains.

use super::W;
use super::base::{Field, Noise, smooth};
use super::relief::{Hill, Range, Wear, apart, range, wear};
use std::f32::consts::PI;

/// The shape of the ground.
pub enum Lay {
    /// Hills worn round: which, how restless the ground is between them, and for how long brooks have cut into them.
    Hills(Vec<Hill>, f32, usize),
    /// Mountains with gullies and ribs.
    Range(Range),
}

/// A long edge of rock. The land climbs to it slowly from one side and breaks off on the other.
pub struct Scarp {
    /// Its nose, how long it is, and on which side of the nose it runs out (-1 west, 1 east).
    pub x: f32,
    pub long: f32,
    pub side: f32,
    pub high: f32,
    /// How much of its height stands upright, and how far back it lies.
    pub wall: f32,
    pub z: f32,
}
impl Scarp {
    /// How far along the edge `x` is (0 at its nose, 1 where it runs out), and how far back the foot of the rock lies there.
    fn line(&self, x: f32, seed: u32) -> (f32, f32) {
        let along = apart(self.x, x) * self.side / self.long;
        let (coarse, fine) = (Noise::new(9, 90.0, seed), Noise::new(52, 60.0, seed + 1));
        (
            along,
            self.z
                + 34.0 * along
                + 26.0 * coarse.at(x, 0.0)
                + 13.0 * fine.rough(x, 0.0, 2)
                + 70.0 * smooth(0.0, -0.2, along),
        )
    }
    /// A place under the edge where a block that broke off it lies, `far` down the slope (0 to 1). `seed` is that of the land.
    pub fn below(&self, along: f32, far: f32, seed: u32) -> (f32, f32) {
        let x = (self.x + along * self.side * self.long).rem_euclid(W as f32);
        (x, self.line(x, seed.wrapping_add(5)).1 - 3.0 - far * self.high * 0.9)
    }
    /// The height of the land at a place, where it was `v` before.
    fn over(&self, x: f32, z: f32, v: f32, seed: u32) -> f32 {
        let (along, line) = self.line(x, seed);
        let coarse = Noise::new(9, 90.0, seed);
        // Both its ends run out aslant and with bays, the further back the sooner, not along one straight cut.
        let (back, bay) = (smooth(0.0, 90.0, z - line), Noise::new(23, 70.0, seed + 2).rough(x, z, 2));
        let along = along + (0.34 * back + 0.22 * bay) * smooth(0.25, 0.85, along)
            - (0.09 * back + 0.10 * bay) * smooth(0.20, -0.02, along);
        if !(-0.2..1.0).contains(&along) {
            return v;
        }
        let top = self.high
            * smooth(-0.13, 0.02, along)
            * (1.0 - along.max(0.0)).powf(0.75)
            * (1.0 + 0.10 * coarse.at(x * 3.0, 40.0));
        let d = z - line;
        let slope = top * (1.0 - self.wall) * (d.min(0.0) / (self.high * 0.8)).exp();
        let up = slope + (top - slope) * smooth(-3.5, 1.5, d) - (d.max(0.0) * 0.05).min(top * 0.3);
        v.max(up)
    }
}

/// Lets the land rise and wears it down.
pub fn raise(lay: &Lay, scarps: &[Scarp], deep: usize, seed: u32) -> Field {
    let mut h = match lay {
        Lay::Hills(list, unrest, ages) => fells(list, deep, (*unrest, *ages), seed),
        Lay::Range(r) => range(r),
    };
    h.shape(|x, z, v| scarps.iter().fold(v, |v, s| s.over(x, z, v, seed.wrapping_add(5))));
    h
}

/// Broad backs of old hills. Brooks run down their sides and leave spurs between them.
fn fells(list: &[Hill], deep: usize, (unrest, ages): (f32, usize), seed: u32) -> Field {
    let (n, n2) = (Noise::new(11, 150.0, seed), Noise::new(36, 48.0, seed + 7));
    // Shoulders and hollows in the slopes gather the water, or brooks would run down side by side like the folds of a curtain.
    let folds = Noise::new(17, 105.0, seed + 13);
    let grain = Noise::new(80, 26.0, seed + 17);
    let swell = |t: f32| if t.abs() < 1.0 { 0.5 + 0.5 * (t * PI).cos() } else { 0.0 };
    let mut h = Field::new(4, deep, |x, z| {
        let sum = list.iter().fold(0.0f32, |sum, m| {
            let dx = apart(m.0, x);
            let k = m.5 * swell(dx / if dx < 0.0 { m.1 } else { m.2 }) * swell((z / deep as f32 - m.3) / m.4);
            // Where two hills meet they flow into each other.
            (sum * sum + k * k).sqrt()
        });
        let sum = sum * (1.0 + 0.62 * folds.rough(x + 0.7 * z, z, 3));
        sum + unrest * (n.rough(x, z, 2) + 0.45 * n2.rough(x, z, 2)) * (0.35 + sum * 0.022)
            + 0.045 * sum * grain.rough(x, z, 3)
    });
    let still = h.map(|_| 0.0);
    wear(&mut h, &still, ages, Wear { bite: 0.045, spring: 22.0, steep: 7.0 });
    // Time has rounded what the water cut. From far away a cleft with upright sides looks like a tower in the mist.
    let mut h = h.blur_once(if ages < 8 { 2 } else { 1 });
    // Seen from the front the land would end in a wall behind its last row: carry the row before it on.
    let last = h.w * (h.d - 1);
    h.v.copy_within(last - h.w..last, last);
    debug_assert_eq!(h.w * 4, W);
    h.finer()
}
