//! Terrain sheets. Each material is a 64 px seamless texture in five edge shapes, so any
//! arrangement of tiles gets rounded, outlined, organic borders.
use super::canvas::{Canvas, Rgb, mix, ramp, tile_cells, tile_noise};
use crate::sim::db::tile::{
    AMBER, AMBERROCK, ASH, BARKSTONE, BRICK, BULWARK, CHIMESTONE, CLAY, CLOUDSTONE, COAL, COPPERPLATE, DIRT,
    DROWNSTONE, EMBERGLASS, EMBERROCK, FARMSOIL, FROSTSTONE, GARNET, GATEBAR, GLASS, GRANITE, GRASS,
    HARKSTONE, HEARTSTONE, HUSHSTONE, ICE, MOSSLOAM, OBSIDIAN, PLANKS, POLISHED, QUARTZ, ROOF, RUBBLE,
    RUSTSTONE, SALTSTONE, SAND, SANDBRICK, SANDSTONE, SAPPHIRE, SNOW, STILLSTONE, STONE, THREADSTONE,
    WOKENSTONE,
};
use crate::sim::db::{TileId, tile_def};
use crate::sim::rng::hash2;

pub const SIDE: i32 = 64;
/// Shapes per sheet: inner, horizontal edge, vertical edge, outer corner, inner corner.
pub const SHAPES: i32 = 5;
/// The cover of the dark rim around a tile. It tells the shaders where the rim is, for snow to lie over it.
const RIM: u8 = 247;
/// How many countries the surface has.
pub const LANDS: u8 = 8;

/// Tone (0..4, fractional), height and glow of a material at a texel.
fn texel(t: TileId, x: i32, y: i32) -> (f32, f32, u8, Option<Rgb>) {
    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
    let n = |c: i32, s: i32| tile_noise(fx, fy, 64.0, c, s);
    let cells = |c: i32, s: i32| tile_cells(fx, fy, 64.0, c, s);
    let grain = (hash2(x, y) & 255) as f32 / 255.0;
    match t {
        DIRT | GRASS | FARMSOIL => {
            let (d, _, v) = cells(9, 3);
            let pebble = d < 0.20 && v > 0.80;
            let base = 1.35 + n(8, 1) * 1.1 + i32::from(grain > 0.9) as f32 * 0.7
                - i32::from(grain < 0.1) as f32 * 0.7;
            if pebble {
                (3.1 - d * 3.0, 1.4, 0, Some([150, 128, 116]))
            } else {
                (base, n(16, 2) * 0.9, 0, None)
            }
        }
        STONE | RUBBLE => {
            let c = if t == STONE { 7 } else { 11 };
            let (d1, d2, v) = cells(c, i32::from(t));
            let seam = d2 - d1;
            if seam < 0.09 {
                (0.5, 0.0, 0, None)
            } else {
                (
                    1.5 + v * 1.0 + n(16, 5) * 0.5 + if seam < 0.2 { -0.3 } else { 0.0 },
                    1.2 + (seam * 3.0).min(1.0),
                    0,
                    None,
                )
            }
        }
        CLAY => {
            let b = ((fy + n(6, 2) * 9.0) / 5.0).sin();
            (1.7 + b * 0.55 + n(12, 3) * 0.4, b * 0.4 + 0.5, 0, None)
        }
        SAND => {
            let b = ((fy * 1.2 + n(5, 4) * 14.0) / 3.0).sin();
            (
                2.0 + b * 0.35 + i32::from(grain > 0.93) as f32 * 1.2 - i32::from(grain < 0.05) as f32,
                b * 0.35,
                0,
                None,
            )
        }
        SNOW => (
            2.5 + n(6, 5) * 0.9 - n(12, 8) * 0.8 + i32::from(grain > 0.985) as f32 * 2.0,
            n(8, 5) * 1.6,
            0,
            None,
        ),
        ICE => {
            let s = ((fx + fy) * std::f32::consts::TAU / 32.0 + n(4, 2) * 3.0).sin();
            (2.0 + i32::from(s > 0.86) as f32 * 1.8 + n(5, 1) * 0.5, s * 0.5, 14, None)
        }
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
        CHIMESTONE | OBSIDIAN => {
            let (d1, d2, v) = cells(if t == OBSIDIAN { 6 } else { 5 }, i32::from(t));
            let facet = (v * std::f32::consts::TAU + d1 * 2.0).sin();
            let seam = d2 - d1 < 0.07;
            let glint = d1 < 0.10 && v > 0.5;
            let tone = 1.8 + facet * 0.9 + if seam { 1.1 } else { 0.0 } + if glint { 1.5 } else { 0.0 };
            (tone, v * 2.0 + d1, if t == CHIMESTONE && glint { 90 } else { 0 }, None)
        }
        MOSSLOAM => {
            let m = n(7, 3) + n(16, 4) * 0.35;
            let spore = cells(4, 9).0 < 0.07;
            if spore {
                (4.0, 1.0, 90, Some([86, 190, 160]))
            } else if m > 0.78 {
                (2.6 + grain * 0.8, 1.6, 0, None)
            } else {
                (1.0 + m * 0.9 + grain * 0.4, 0.5, 0, Some([62, 78, 88]))
            }
        }
        DROWNSTONE => {
            let wave = ((fy + ((fx / 64.0 * std::f32::consts::TAU * 2.0).sin()) * 2.5)
                * std::f32::consts::TAU
                / 16.0)
                .sin();
            (1.8 + wave * 0.7 + n(16, 2) * 0.5, wave * 0.9 + 1.0, 0, None)
        }
        FROSTSTONE => {
            let (d1, d2, v) = cells(5, 8);
            let crack = d2 - d1 < 0.05;
            (
                if crack { 4.0 } else { 1.6 + v * 0.8 + n(12, 1) * 0.6 },
                if crack { 0.0 } else { 1.0 + v },
                if crack { 26 } else { 0 },
                None,
            )
        }
        EMBERROCK => {
            let (d1, d2, v) = cells(6, 4);
            let crack = d2 - d1;
            let hot = n(4, 7) > 0.56;
            if crack < 0.07 && hot {
                (4.0, 0.0, 120, Some([226, 96, 40]))
            } else if crack < 0.1 {
                (0.4, 0.0, 0, None)
            } else {
                (1.2 + v * 1.1 + grain * 0.3, 1.5, 0, None)
            }
        }
        AMBERROCK => {
            let (d1, _, v) = cells(10, 6);
            if d1 < 0.2 + v * 0.1 { (0.7, 0.0, 0, None) } else { (2.0 + n(8, 3) * 1.0, 1.4, 0, None) }
        }
        HUSHSTONE => {
            let r = ((fx - 32.0).hypot(fy - 32.0) * 0.55).sin();
            (1.5 + r * 0.25 + n(5, 2) * 0.5, r * 0.3, 0, None)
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
        GRANITE | POLISHED => {
            let (d, _, v) = cells(14, 5);
            let fleck = d < 0.22;
            let base = 1.8 + n(8, 2) * 0.5;
            let tone = if fleck && v > 0.6 {
                0.6
            } else if fleck && v < 0.25 {
                3.6
            } else if grain > 0.93 {
                0.9
            } else {
                base + (grain - 0.5) * 0.4
            };
            if t == GRANITE {
                (tone, 1.2 + n(16, 3) * 0.6, 0, if fleck && v > 0.8 { Some([90, 84, 96]) } else { None })
            } else {
                // Cut into 16 px blocks with a soft sheen across each.
                let (lx, ly) = (x % 16, y % 16);
                if lx == 15 || ly == 15 {
                    (0.5, 0.0, 0, None)
                } else {
                    let sheen = ((lx - ly) as f32).abs() < 2.0 && lx < 10;
                    (
                        tone * 0.6
                            + 0.9
                            + if sheen { 1.0 } else { 0.0 }
                            + i32::from(lx == 0 || ly == 0) as f32,
                        1.0,
                        0,
                        None,
                    )
                }
            }
        }
        SANDSTONE => {
            let b = ((fy + n(4, 6) * 6.0) / 2.6).sin();
            let layer = ((fy + n(4, 6) * 6.0) / 8.0).floor();
            let shade = (hash2(layer as i32, 4) & 255) as f32 / 255.0;
            let seam = ((fy + n(4, 6) * 6.0) % 8.0) < 1.0;
            (
                1.1 + shade * 1.7 + b * 0.3 - i32::from(seam) as f32 * 0.6
                    + i32::from(grain > 0.95) as f32 * 0.6,
                b * 0.4 + 1.0,
                0,
                None,
            )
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
        ASH => {
            let bed = ((fy + n(5, 4) * 12.0) / 3.4).sin();
            if grain > 0.985 {
                (4.0, 0.4, 90, Some([226, 112, 56]))
            } else {
                (1.5 + bed * 0.4 + n(12, 2) * 0.7 + i32::from(grain > 0.9) as f32 * 0.9, bed * 0.3, 0, None)
            }
        }
        THREADSTONE => {
            // Skeins laid over and under each other.
            let warp = n(4, 3) * 5.0;
            let over = ((x + y / 8 * 8) / 8 + y / 8) % 2 == 0;
            let along = if over { fx + warp } else { fy + warp };
            let across = if over { y % 8 } else { x % 8 } as f32;
            let strand = (along * std::f32::consts::TAU / 4.0).sin() * 0.35;
            let round = 1.0 - ((across - 3.5) / 4.0).powi(2);
            (0.7 + round * 1.7 + strand + n(16, 4) * 0.4, round * 1.4, 0, None)
        }
        SALTSTONE => {
            // Square crystals grown into one another.
            let big = hash2(x / 16, y / 16 + 7) & 3;
            let side = if big == 0 { 16 } else { 8 };
            let v = (hash2(x / side + 31, y / side) & 255) as f32 / 255.0;
            let (lx, ly) = (x % side, y % side);
            let lit = i32::from(lx == 0 || ly == 0) as f32;
            let dark = i32::from(lx == side - 1 || ly == side - 1) as f32;
            let step = i32::from(lx == ly && side == 16) as f32 * 0.7;
            (1.7 + v * 1.0 + lit * 1.1 - dark * 1.1 + step, 0.8 + v * 1.8, 0, None)
        }
        BARKSTONE => {
            // Fissured bark turned to stone, with a knot here and there.
            let (d1, _, v) = cells(4, 12);
            let knot = d1 < 0.24 && v > 0.45;
            let ridge = ((fx * std::f32::consts::TAU / 8.0) + n(6, 5) * 5.0 + n(3, 6) * 4.0).sin();
            if knot {
                let ring = (d1 * 70.0).sin();
                (1.4 + ring * 0.9, 1.0 + ring * 0.4, 0, None)
            } else if ridge < -0.72 {
                (0.4, 0.0, 0, None)
            } else {
                (1.6 + ridge * 0.9 + (grain - 0.5) * 0.5, 1.0 + ridge * 0.8, 0, None)
            }
        }
        RUSTSTONE => {
            // Plates that flake, with fresh orange where they have.
            let (d1, d2, v) = cells(7, 14);
            let edge = d2 - d1;
            let flake = n(9, 6) + v * 0.3;
            if edge < 0.06 {
                (0.4, 0.0, 0, None)
            } else if flake > 0.82 {
                (2.6 + grain * 0.8, 0.8, 0, Some([206, 122, 62]))
            } else if flake < 0.34 {
                (1.6 + grain * 0.5, 1.2, 0, Some([98, 74, 78]))
            } else {
                (1.5 + v * 0.9 + i32::from(edge < 0.16) as f32 * 0.6, 1.5, 0, None)
            }
        }
        CLOUDSTONE => {
            let (d1, _, v) = cells(5, 9);
            let puff = (1.0 - d1 * 1.5).max(0.0);
            (1.6 + puff * 1.9 + v * 0.3, puff * 2.4, 0, None)
        }
        GATEBAR => {
            let lx = x % 8;
            let across = (6..10).contains(&(y % 16));
            let hi = i32::from(lx == 2 || across && y % 16 == 6) as f32 * 1.4;
            (1.7 + hi - i32::from(lx == 5) as f32 * 0.8, 1.6, 0, None)
        }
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

/// Distance in pixels from a quadrant texel to the exposed border for each shape.
fn border(shape: i32, qx: i32, qy: i32, lx: i32, ly: i32) -> f32 {
    let dx = if qx == 0 { lx } else { 7 - lx } as f32 + 0.5;
    let dy = if qy == 0 { ly } else { 7 - ly } as f32 + 0.5;
    match shape {
        1 => dy,
        2 => dx,
        3 => {
            let r = 5.5;
            if dx < r && dy < r { r - (r - dx).hypot(r - dy) } else { dx.min(dy) }
        }
        4 => dx.hypot(dy) - 0.8,
        _ => 99.0,
    }
}

/// Paints a whole sheet, SHAPES * 64 wide.
pub fn sheet(t: TileId) -> Canvas {
    let col = tile_def(t).color;
    let col = if t == GRASS { tile_def(DIRT).color } else { col };
    let tones = ramp(col);
    let built = matches!(
        t,
        PLANKS | BRICK | FARMSOIL | GLASS | ROOF | POLISHED | SANDBRICK | BULWARK | COPPERPLATE | GATEBAR
    );
    let mut c = Canvas::new(SIDE * SHAPES, SIDE);
    c.wrap = SIDE;
    for s in 0..SHAPES {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (mut tone, mut z, mut glow, over) = texel(t, x, y);
                let tones = over.map_or(tones, ramp);
                let (qx, qy, lx, ly) = (x / 8 % 2, y / 8 % 2, x % 8, y % 8);
                let mut d = border(s, qx, qy, lx, ly);
                if !built && s != 0 && s != 4 {
                    // Wobble follows the edge, so it is continuous between tiles.
                    let along = if s == 1 { x } else { y } as f32;
                    d -= tile_noise(along, (s * 8 + qx + qy * 2) as f32, 64.0, 16, 77) * 1.9;
                }
                if d < 0.0 {
                    continue;
                }
                let i = (y * c.w + s * SIDE + x) as usize;
                let dark = mix(tones[0], [14, 9, 28], 0.55);
                let rgb = if d < 1.0 {
                    glow = 0;
                    z = 0.0;
                    dark
                } else {
                    if d < 5.0 {
                        z += 1.5 * ((d - 1.0) / 4.0).sqrt() - 1.5;
                        if d < 2.2 {
                            tone += if qy == 0 || s == 2 { 1.2 } else { -0.8 };
                        }
                    }
                    let k = tone.clamp(0.0, 4.0);
                    tones[(k + 0.5) as usize % 5]
                };
                // Clear glass keeps its tint for the icon but lets the world show through.
                let a = if d < 1.0 {
                    RIM
                } else if clear(t, x, y) {
                    0
                } else {
                    255
                };
                c.rgba[i] = [rgb[0], rgb[1], rgb[2], a];
                c.z[i] = z + 1.5;
                c.glow[i] = glow;
            }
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
