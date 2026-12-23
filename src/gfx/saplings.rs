//! What a young tree looks like in each country, before it grows up (`flora/grow.rs`).
use super::atlas::{Spr, living};
use super::canvas::{Canvas, mix};
use super::flora::kinds::young;
use crate::sim::db::tile;

pub const LANDS: usize = super::terrain::LANDS as usize;

/// By climate. 16 x 16, bottom on the floor.
pub fn build(add: &mut dyn FnMut(&Canvas) -> Spr) -> [Spr; LANDS] {
    std::array::from_fn(|c| {
        let art = sapling(c as u8);
        // Firs and pines are the same all year. The rest turns with it.
        add(&if matches!(c, 1 | 6) { art } else { living(tile::SAPLING, art) })
    })
}

fn sapling(climate: u8) -> Canvas {
    let (bark, t) = young(climate);
    let mut c = Canvas::new(16, 16);
    let snow = [232, 240, 250];
    match climate {
        // A young fir, and a darker, narrower pine.
        1 | 6 => {
            let w = if climate == 1 { 4.6 } else { 3.6 };
            c.line((8.0, 16.0), (8.0, 11.0), 1.6, bark);
            c.poly(&[(8.0, 5.0), (8.0 + w, 13.0), (8.0 - w, 13.0)], t[0]);
            c.poly(&[(8.0, 2.6), (8.0 + w * 0.8, 9.4), (8.0 - w * 0.8, 9.4)], t[1]);
            c.poly(&[(8.0, 0.6), (8.0 + w * 0.5, 5.6), (8.0 - w * 0.5, 5.6)], t[2]);
            let mut c = c.finish(1.2, true);
            if climate == 1 {
                for (x, y) in [(7, 1), (8, 1), (6, 5), (5, 9), (6, 9), (10, 8), (4, 12), (9, 5)] {
                    c.px(x, y, snow);
                }
            }
            return c;
        }
        3 => {
            c.line((8.0, 16.0), (7.0, 8.0), 1.3, bark).line((7.4, 11.0), (10.6, 7.0), 1.0, bark);
            c.oval(6.4, 7.0, 3.4, 1.4, t[1]).oval(11.0, 6.0, 2.8, 1.3, t[2]);
        }
        5 => {
            c.line((8.0, 16.0), (8.0, 6.0), 1.4, bark);
            for (x, len) in [(4.6, 6.0), (6.4, 8.0), (9.6, 8.0), (11.4, 5.4)] {
                c.line((8.0, 4.6), (x, 5.6), 1.6, t[1]).line((x, 5.6), (x - 0.4, 5.6 + len), 1.3, t[2]);
            }
        }
        7 => {
            c.line((8.0, 16.0), (8.0, 6.0), 1.4, bark).line((8.0, 11.0), (11.0, 7.6), 1.0, bark);
            c.line((8.0, 9.0), (5.4, 6.0), 1.0, bark);
            c.lit(60)
                .oval(8.0, 5.0, 1.6, 1.3, mix(t[2], [255, 236, 190], 0.35))
                .oval(11.4, 7.0, 1.5, 1.2, t[2])
                .oval(5.0, 5.4, 1.4, 1.1, t[2]);
        }
        _ => {
            c.line((8.0, 16.0), (8.0, 8.0), 1.5, bark);
            c.oval(5.8, 8.0, 3.0, 2.1, t[1]).oval(10.6, 6.8, 3.0, 2.2, t[1]).oval(8.2, 5.0, 2.2, 1.8, t[2]);
        }
    }
    c.finish(1.2, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_country_has_its_own() {
        let looks: Vec<_> = (0..LANDS).map(|c| sapling(c as u8).rgba).collect();
        for (i, a) in looks.iter().enumerate() {
            assert!(a.iter().filter(|p| p[3] > 0).count() > 12, "{i} is bare");
            assert!(looks[..i].iter().all(|b| a != b), "{i} looks like another");
        }
    }
}
