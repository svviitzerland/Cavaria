//! What a young tree looks like in each country, before it grows up (`flora/grow.rs`).
use super::atlas::{Spr, living};
use super::canvas::{Canvas, mix};
use super::flora::kinds::young;
use crate::sim::db::tile;
use crate::sim::growth::SAPLING_STEPS;

pub const LANDS: usize = super::terrain::LANDS as usize;

/// How big each step is, against a tile. The last is half as high again as one.
const SIZES: [f32; SAPLING_STEPS as usize] = [0.42, 0.72, 1.06, 1.55];
/// All the steps of one country, from a sprout up.
pub type Steps = [Spr; SAPLING_STEPS as usize];

/// By climate. The bottom is on the floor.
pub fn build(add: &mut dyn FnMut(&Canvas) -> Spr) -> [Steps; LANDS] {
    std::array::from_fn(|c| {
        SIZES.map(|k| {
            let art = sapling(c as u8, k);
            // Firs and pines are the same all year. The rest turns with it.
            add(&if matches!(c, 1 | 6) { art } else { living(tile::SAPLING, art) })
        })
    })
}

/// `k` tiles high, about.
fn sapling(climate: u8, k: f32) -> Canvas {
    let (bark, t) = young(climate);
    let side = if k > 1.1 { 26 } else { 18 };
    let mut c = Canvas::new(side, side);
    // Drawn for a tile of 16 by 16 and sized from the foot up.
    let at = |x: f32, y: f32| (side as f32 * 0.5 + (x - 8.0) * k, side as f32 - (16.0 - y) * k);
    let thick = |w: f32| (w * k).max(1.0);
    let line = |c: &mut Canvas, a: (f32, f32), b: (f32, f32), w: f32, hue: [u8; 3]| {
        c.line(at(a.0, a.1), at(b.0, b.1), thick(w), hue);
    };
    let oval = |c: &mut Canvas, x: f32, y: f32, r: (f32, f32), hue: [u8; 3]| {
        let p = at(x, y);
        c.oval(p.0, p.1, (r.0 * k).max(0.9), (r.1 * k).max(0.8), hue);
    };
    // A sprout: a thin stem and a pair of leaves.
    if k < 0.5 && !matches!(climate, 1 | 6) {
        line(&mut c, (8.0, 16.0), (8.0, 5.0), 1.0, mix(bark, t[1], 0.5));
        oval(&mut c, 3.6, 5.4, (4.4, 2.2), t[1]);
        oval(&mut c, 12.4, 3.4, (4.4, 2.2), t[2]);
        return c.finish(1.2, true);
    }
    let snow = [232, 240, 250];
    match climate {
        // A young fir, and a darker, narrower pine.
        1 | 6 => {
            let w = if climate == 1 { 4.6 } else { 3.6 };
            line(&mut c, (8.0, 16.0), (8.0, 11.0), 1.6, bark);
            for (top, foot, wide, hue) in
                [(5.0, 13.0, 1.0, t[0]), (2.6, 9.4, 0.8, t[1]), (0.6, 5.6, 0.5, t[2])]
            {
                c.poly(&[at(8.0, top), at(8.0 + w * wide, foot), at(8.0 - w * wide, foot)], hue);
            }
            let mut c = c.finish(1.2, true);
            if climate == 1 {
                for (x, y) in
                    [(7.0, 1.0), (8.0, 1.0), (6.0, 5.0), (5.0, 9.0), (6.0, 9.0), (10.0, 8.0), (4.0, 12.0)]
                {
                    let p = at(x, y);
                    c.px(p.0 as i32, p.1 as i32, snow);
                }
            }
            return c;
        }
        3 => {
            line(&mut c, (8.0, 16.0), (7.0, 8.0), 1.3, bark);
            line(&mut c, (7.4, 11.0), (10.6, 7.0), 1.0, bark);
            oval(&mut c, 6.4, 7.0, (3.4, 1.4), t[1]);
            oval(&mut c, 11.0, 6.0, (2.8, 1.3), t[2]);
        }
        5 => {
            line(&mut c, (8.0, 16.0), (8.0, 6.0), 1.4, bark);
            for (x, len) in [(4.6, 6.0), (6.4, 8.0), (9.6, 8.0), (11.4, 5.4)] {
                line(&mut c, (8.0, 4.6), (x, 5.6), 1.6, t[1]);
                line(&mut c, (x, 5.6), (x - 0.4, 5.6 + len), 1.3, t[2]);
            }
        }
        7 => {
            line(&mut c, (8.0, 16.0), (8.0, 6.0), 1.4, bark);
            line(&mut c, (8.0, 11.0), (11.0, 7.6), 1.0, bark);
            line(&mut c, (8.0, 9.0), (5.4, 6.0), 1.0, bark);
            c.lit(60);
            oval(&mut c, 8.0, 5.0, (1.6, 1.3), mix(t[2], [255, 236, 190], 0.35));
            oval(&mut c, 11.4, 7.0, (1.5, 1.2), t[2]);
            oval(&mut c, 5.0, 5.4, (1.4, 1.1), t[2]);
        }
        _ => {
            line(&mut c, (8.0, 16.0), (8.0, 8.0), 1.5, bark);
            oval(&mut c, 5.8, 8.0, (3.0, 2.1), t[1]);
            oval(&mut c, 10.6, 6.8, (3.0, 2.2), t[1]);
            oval(&mut c, 8.2, 5.0, (2.2, 1.8), t[2]);
        }
    }
    c.finish(1.2, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_country_has_its_own() {
        let looks: Vec<_> = (0..LANDS).map(|c| sapling(c as u8, 1.06).rgba).collect();
        for (i, a) in looks.iter().enumerate() {
            assert!(a.iter().filter(|p| p[3] > 0).count() > 12, "{i} is bare");
            assert!(looks[..i].iter().all(|b| a != b), "{i} looks like another");
        }
    }

    #[test]
    fn every_step_is_bigger_than_the_one_before() {
        for land in 0..LANDS {
            let n = SIZES.map(|k| sapling(land as u8, k).rgba.iter().filter(|p| p[3] > 0).count());
            assert!(n[0] > 8 && n.windows(2).all(|w| w[1] > w[0]), "{land}: {n:?}");
        }
    }
}
