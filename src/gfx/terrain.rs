//! Built ground, the ores and the fringe of grass. Each material is a 64 px picture that joins with
//! itself. Rock and earth are in stones.rs.
use super::canvas::{Canvas, Rgb, ramp, tile_cells, tile_noise};
use crate::sim::db::tile::{
    AMBER, BRICK, BULWARK, COAL, COPPERPLATE, EMBERGLASS, GARNET, GATEBAR, GLASS, HARKSTONE, HEARTSTONE,
    PLANKS, POLISHED, QUARTZ, ROOF, SANDBRICK, SAPPHIRE, STILLSTONE, WOKENSTONE,
};
use crate::sim::db::{TileId, tile_def};
use crate::sim::rng::hash2;

pub const SIDE: i32 = 64;
/// How many countries the surface has.
pub const LANDS: u8 = 8;

/// Tone (0..4, fractional), height, glow and own colour of a material at a texel.
fn texel(t: TileId, x: i32, y: i32) -> (f32, f32, u8, Option<Rgb>) {
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let n = |c: i32, s: i32| tile_noise(fx, fy, 64.0, c, s);
    let cells = |c: i32, s: i32| tile_cells(fx, fy, 64.0, c, s);
    let grain = (hash2(x, y) & 255) as f32 / 255.0;
    match t {
        PLANKS => {
            let row = y / 8;
            let edge = y % 8 == 7;
            let joint = (x + row * 23) % 32 == 0;
            let g = ((fx * 0.35 + (row * 9) as f32).sin() * 1.4 + (y % 8) as f32 * 1.4).sin();
            if edge || joint {
                (0.4, 0.0, 0, None)
            } else {
                (2.0 + g * 0.45 + i32::from(y % 8 == 0) as f32 * 0.9, 1.0, 0, None)
            }
        }
        BRICK => {
            let row = y / 8;
            let bx = (x + (row % 2) * 8) % 16;
            let v = (hash2((x + (row % 2) * 8) / 16 % 4 + 9, row) & 255) as f32 / 255.0;
            if y % 8 == 7 || bx == 15 {
                (0.5, 0.0, 0, None)
            } else {
                let hi = i32::from(y % 8 == 0 || bx == 0) as f32 * 0.9;
                (1.6 + v * 0.8 + hi + n(16, 4) * 0.4, 1.3, 0, None)
            }
        }
        STILLSTONE => {
            let g = (x % 16 == 8 && (y / 4) % 4 != 0) || (y % 16 == 8 && (x / 4 + 1) % 4 != 0);
            if g && n(5, 9) > 0.5 {
                (3.0, 0.2, 150, Some([128, 96, 220]))
            } else {
                (1.4 + n(10, 3) * 0.6, 1.0, 0, None)
            }
        }
        WOKENSTONE => {
            let (d1, d2, v) = cells(8, 2);
            if d2 - d1 < 0.1 { (4.0, 0.0, 130, Some([214, 190, 255])) } else { (1.6 + v, 1.2, 0, None) }
        }
        GLASS => {
            // Mostly clear (see `clear`); a pale frame on the tile grid and diagonal glints.
            let (lx, ly) = (x % 16, y % 16);
            let frame = lx == 0 || ly == 0 || lx == 15 || ly == 15;
            let glint = (lx + ly == 10 || lx + ly == 12) && lx > 2 && ly > 2 && lx < 10;
            if frame {
                (2.6 + i32::from(lx == 0 || ly == 0) as f32 * 1.0, 1.0, 0, None)
            } else if glint {
                (4.0, 0.6, 30, None)
            } else {
                (2.0, 0.2, 0, None)
            }
        }
        ROOF => {
            // Overlapping clay shingles with rounded bottoms, offset each row.
            let row = y / 6;
            let lx = (x + (row % 2) * 4) % 8;
            let ly = y % 6;
            let round = (lx as f32 - 3.5).abs() > 2.6 && ly == 5;
            let v = (hash2((x + (row % 2) * 4) / 8 % 8, row) & 255) as f32 / 255.0;
            if lx == 7 || round {
                (0.4, 0.0, 0, None)
            } else if ly == 5 {
                (1.0, 0.6, 0, None)
            } else {
                (
                    1.9 + v * 0.6 + i32::from(ly == 0) as f32 * 0.9 - ly as f32 * 0.12,
                    1.4 - ly as f32 * 0.15,
                    0,
                    None,
                )
            }
        }
        POLISHED => {
            // Cut into 16 px blocks with a soft sheen across each.
            let (d, _, v) = cells(14, 5);
            let fleck = d < 0.22 && v > 0.6;
            let (lx, ly) = (x % 16, y % 16);
            if lx == 15 || ly == 15 {
                (0.5, 0.0, 0, None)
            } else {
                let sheen = ((lx - ly) as f32).abs() < 2.0 && lx < 10;
                let tone = if fleck { 1.4 } else { 2.0 } + n(8, 2) * 0.3;
                (tone + if sheen { 0.8 } else { 0.0 } + i32::from(lx == 0 || ly == 0) as f32, 1.0, 0, None)
            }
        }
        SANDBRICK => {
            let row = y / 8;
            let bx = (x + (row % 2) * 8) % 16;
            let v = (hash2((x + (row % 2) * 8) / 16 % 4 + 3, row) & 255) as f32 / 255.0;
            if y % 8 == 7 || bx == 15 {
                (0.6, 0.0, 0, None)
            } else {
                let hi = i32::from(y % 8 == 0 || bx == 0) as f32 * 0.9;
                let band = i32::from((fy / 2.0 + n(4, 2) * 3.0).sin() > 0.7) as f32 * 0.35;
                (1.7 + v * 0.5 + hi - band + i32::from(grain > 0.95) as f32 * 0.4, 1.3, 0, None)
            }
        }
        BULWARK => {
            // Heavy planks, bound with riveted copper straps.
            let copper = Some([198, 118, 74]);
            let (lx, ly) = (x % 16, y % 8);
            if (6..10).contains(&lx) {
                let rivet = (lx == 7 || lx == 8) && (y % 8 == 3 || y % 8 == 4);
                let edge = lx == 6 || lx == 9;
                (
                    if rivet {
                        4.0
                    } else if edge {
                        1.2
                    } else {
                        2.4
                    },
                    if rivet { 2.4 } else { 1.8 },
                    0,
                    copper,
                )
            } else if ly == 7 {
                (0.3, 0.0, 0, None)
            } else {
                let g = ((fx * 0.4 + (y / 8 * 7) as f32).sin() * 1.3 + ly as f32 * 1.3).sin();
                (1.5 + g * 0.35 + i32::from(ly == 0) as f32 * 0.8, 1.0, 0, None)
            }
        }
        COPPERPLATE => {
            let (lx, ly) = (x % 16, y % 16);
            let rivet = (lx == 2 || lx == 13) && (ly == 2 || ly == 13);
            let patina = n(6, 11) > 0.72 && grain > 0.5;
            if lx == 15 || ly == 15 {
                (0.5, 0.0, 0, None)
            } else if rivet {
                (4.0, 2.4, 0, None)
            } else if patina {
                (2.2, 1.2, 0, Some([92, 168, 140]))
            } else {
                let hi = i32::from(lx == 0 || ly == 0) as f32 * 1.0;
                (1.8 + n(16, 9) * 0.5 + hi + i32::from((lx + ly) % 7 == 0) as f32 * 0.3, 1.2, 0, None)
            }
        }
        GATEBAR => {
            let lx = x % 8;
            let across = (6..10).contains(&(y % 16));
            let hi = i32::from(lx == 2 || across && y % 16 == 6) as f32 * 1.4;
            (1.7 + hi - i32::from(lx == 5) as f32 * 0.8, 1.6, 0, None)
        }
        // Rock and earth in the bag: a plain block of their colour, lighter in one corner.
        _ => {
            let (_, _, v) = cells(8, 1);
            (1.6 + v, 1.0, 0, None)
        }
    }
}

/// Texels of glass that are see-through.
fn clear(t: TileId, x: i32, y: i32) -> bool {
    if t == GATEBAR {
        return !(2..6).contains(&(x % 8)) && !(6..10).contains(&(y % 16));
    }
    let (lx, ly) = (x % 16, y % 16);
    let glint = (lx + ly == 10 || lx + ly == 12) && lx > 2 && ly > 2 && lx < 10;
    t == GLASS && lx > 0 && ly > 0 && lx < 15 && ly < 15 && !glint
}

/// Paints the picture of a built material. Edges are drawn where the tile lies, in sprite.wgsl.
pub fn sheet(t: TileId) -> Canvas {
    let tones = ramp(tile_def(t).color);
    let mut c = Canvas::new(SIDE, SIDE);
    c.wrap = SIDE;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (tone, z, glow, over) = texel(t, x, y);
            let rgb = over.map_or(tones, ramp)[(tone.clamp(0.0, 4.0) + 0.5) as usize % 5];
            let i = (y * SIDE + x) as usize;
            // Clear glass lets the world show through.
            c.rgba[i] = [rgb[0], rgb[1], rgb[2], if clear(t, x, y) { 0 } else { 255 }];
            c.z[i] = z + 1.5;
            c.glow[i] = glow;
        }
    }
    c
}

/// Ore nuggets laid over the host rock. Echo rings make them shine.
pub fn ore(t: TileId, variant: i32) -> Canvas {
    let col = tile_def(t).color;
    let crystal = matches!(t, HARKSTONE | QUARTZ | HEARTSTONE | AMBER | EMBERGLASS | GARNET | SAPPHIRE);
    let mut c = Canvas::new(16, 16);
    let glow = match t {
        EMBERGLASS | HEARTSTONE | HARKSTONE => 150,
        QUARTZ | AMBER => 70,
        GARNET | SAPPHIRE => 40,
        _ => 0,
    };
    let n = 4 + variant % 2;
    for k in 0..n {
        let h = hash2(variant * 7 + k, i32::from(t) * 3);
        let a = k as f32 / n as f32 * std::f32::consts::TAU + variant as f32;
        let r = if k == 0 { 0.0 } else { 4.6 };
        let (x, y) = (8.0 + a.cos() * r, 8.0 + a.sin() * r);
        let s = 1.7 + (h % 3) as f32 * 0.55;
        c.lit(glow);
        if crystal {
            let l = s + 1.6;
            c.poly(&[(x, y - l), (x + s * 0.8, y), (x, y + l * 0.8), (x - s * 0.8, y)], col);
        } else if t == COAL {
            c.poly(
                &[
                    (x - s, y),
                    (x - s * 0.3, y - s),
                    (x + s, y - s * 0.4),
                    (x + s * 0.6, y + s),
                    (x - s * 0.5, y + s),
                ],
                col,
            );
        } else {
            c.oval(x, y, s, s * 0.85, col);
        }
    }
    let mut c = c.finish(1.6, true);
    for i in 0..c.rgba.len() {
        c.echo[i] = if c.rgba[i][3] > 0 { 255 } else { 0 };
    }
    c
}

/// The colour of what grows on the ground of a country.
pub fn grass_color(climate: u8) -> Rgb {
    // The green woods, snow, red woods, dunes, heath, fens, peaks and ash.
    [
        [104, 164, 68],
        [222, 234, 248],
        [196, 138, 62],
        [184, 164, 96],
        [158, 106, 160],
        [122, 142, 70],
        [132, 156, 128],
        [116, 104, 108],
    ][climate as usize % 8]
}

/// Grass fringe hanging over the top of a tile. 16 x 12, the tile top is at y = 5.
pub fn fringe(variant: i32, climate: u8, deep: bool) -> Canvas {
    let col = if deep { [52, 150, 118] } else { grass_color(climate) };
    let tones = ramp(col);
    let mut c = Canvas::new(16, 12);
    for x in 0..16 {
        let h = hash2(x + variant * 16, 5);
        let up = 1 + (h % 4) as i32 - i32::from(climate == 1);
        // Dry dune grass grows in sparse tufts.
        if matches!(climate, 3 | 7) && !deep && h.is_multiple_of(3) {
            continue;
        }
        let down = 2 + (h >> 4 & 3) as i32;
        for y in 5 - up.max(0)..5 + down {
            let tone = if y <= 5 - up {
                4
            } else if y < 5 {
                3
            } else if y < 4 + down {
                2
            } else {
                1
            };
            c.px(x, y, tones[tone]);
            c.z[(y * 16 + x) as usize] = 2.0 - (y - 5).abs() as f32 * 0.3;
        }
    }
    c
}
