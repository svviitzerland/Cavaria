//! What flowers in each country, and what a young tree looks like there. Little pictures, a
//! letter a pixel, put together into tufts that are never quite the same.
use super::atlas::{Spr, living};
use super::canvas::{Canvas, Rgb, mix};
use super::flora::kinds::young;
use crate::sim::db::{TileId, tile};
use crate::sim::rng::hash2;

const LANDS: usize = super::terrain::LANDS as usize;

#[derive(Default)]
pub struct Beds {
    /// By climate, then variant. 16 x 16, bottom on the floor.
    pub flower: [[Spr; 4]; LANDS],
    pub sapling: [Spr; LANDS],
}
impl Beds {
    pub fn build(add: &mut dyn FnMut(&Canvas) -> Spr) -> Self {
        // Snowdrops, firs and pines are the same all year. The rest turns with it.
        let mut grow = |still: bool, t: TileId, c: Canvas| add(&if still { c } else { living(t, c) });
        Beds {
            flower: std::array::from_fn(|c| {
                std::array::from_fn(|v| grow(c == 1, tile::FLOWER, flower(c, v as i32)))
            }),
            sapling: std::array::from_fn(|c| grow(matches!(c, 1 | 6), tile::SAPLING, sapling(c as u8))),
        }
    }
}

/// One plant each, the lowest row being the stem that is drawn out to its height.
const PLANTS: [&[&[&str]]; LANDS] = [
    // Wildflowers.
    &[&[".v.", "vvv", "v.v", ".g."], &["..v", ".vv", ".g.", "gg.", ".g."], &["vv.", "vvg", ".g."]],
    // Snowdrops.
    &[
        &[".gg.", "g..w", "g.ww", "g..i", "g..."],
        &[".gg.", "w..g", "ww.g", "i..g", "...g"],
        &["g.", "gg", ".g"],
    ],
    // Asters.
    &[
        &[".oo.", "oyyo", ".oo.", ".g..", ".gg.", ".g.."],
        &["r.r", ".y.", "r.r", ".g."],
        &["oyo", ".o.", ".g."],
    ],
    // What the desert keeps for after the rain.
    &[
        &[".pp.", "pyyp", ".pp.", ".l..", "llll", ".l.."],
        &["p.p", ".y.", "p.p", ".l.", "l.l", ".l."],
        &["l.l", "lll", ".l."],
    ],
    // Heather.
    &[
        &[".m.", "mm.", ".mp", "mm.", ".gm", "mg.", ".g."],
        &["p..", "pm.", ".mm", "mg.", ".g."],
        &[".m", "mm", "m.", "gm", "g."],
    ],
    // Cottongrass.
    &[&[".w.", "www", "wiw", ".k.", ".l."], &["ww", "wi", "k.", "l."], &["..l", ".l.", ".l."]],
    // Edelweiss.
    &[&["w.w.w", ".wyw.", "w.w.w", "..s.."], &[".w.", "wyw", ".w.", "ss.", ".s."], &["w.w", ".y.", ".s."]],
    // Fireweed.
    &[
        &["..m", ".mm", "mm.", ".mp", "mm.", ".g.", "gg.", ".g."],
        &[".m.", "mm.", ".mm", ".g.", ".gg", ".g."],
        &["m.", "mm", "g.", "gg", "g."],
    ],
];

/// The colours of the letters.
fn ink(c: char) -> Option<Rgb> {
    Some(match c {
        'w' => [250, 250, 255],
        'i' => [190, 210, 240],
        'y' => [250, 206, 90],
        'v' => [176, 132, 220],
        'p' => [246, 160, 196],
        'm' => [204, 88, 152],
        'o' => [240, 146, 58],
        'r' => [206, 82, 58],
        'g' => [84, 140, 78],
        'l' => [132, 152, 96],
        's' => [146, 158, 142],
        'k' => [112, 84, 66],
        _ => return None,
    })
}

/// A tuft: two to four of the country's plants, each at its own height.
fn flower(climate: usize, v: i32) -> Canvas {
    let h = |k: i32| hash2(v * 37 + k, 61 + climate as i32) as i32;
    let set = PLANTS[climate];
    let mut c = Canvas::new(16, 16);
    let mut x = h(1) % 2;
    for n in 0..2 + v % 3 {
        let rows = set[((h(n + 5) + n) as usize) % set.len()];
        let wide = rows[0].len() as i32;
        if x + wide > 16 {
            break;
        }
        // What stands low keeps low; the rest differs by up to three pixels.
        let tall = rows.len() as i32 + if climate == 3 { 0 } else { h(n + 20) % 4 };
        for y in 0..tall {
            let row = rows[(y as usize).min(rows.len() - 1)];
            for (dx, ch) in row.chars().enumerate() {
                if let Some(col) = ink(ch) {
                    let petal = !matches!(ch, 'g' | 'l' | 's' | 'k');
                    c.lit(if petal { 40 } else { 0 });
                    c.px(x + dx as i32, 16 - tall + y, if petal { col } else { shade(col, y, tall) });
                }
            }
        }
        x += wide + h(n + 40) % 3;
    }
    c
}
/// Darker towards the ground.
fn shade(c: Rgb, y: i32, tall: i32) -> Rgb {
    mix(c, [40, 52, 60], 0.45 * (y + 1) as f32 / tall as f32)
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

    /// Snow country has white flowers and a young fir, and no two countries share theirs.
    #[test]
    fn every_country_has_its_own() {
        let looks: Vec<_> = (0..LANDS).map(|c| (flower(c, 2).rgba, sapling(c as u8).rgba)).collect();
        for (i, a) in looks.iter().enumerate() {
            assert!(a.0.iter().filter(|p| p[3] > 0).count() > 12, "{i} is bare");
            assert!(looks[..i].iter().all(|b| a.0 != b.0 && a.1 != b.1), "{i} looks like another");
        }
        let petals = |c: usize| {
            let lit = |v: i32| {
                let f = flower(c, v);
                f.rgba.iter().zip(&f.glow).filter(|(_, g)| **g > 0).map(|(p, _)| *p).collect::<Vec<_>>()
            };
            (0..4).flat_map(lit).collect::<Vec<_>>()
        };
        assert!(petals(1).iter().all(|p| p[..3].iter().all(|v| *v > 180)), "white in the snow");
    }
}
