//! Objects, items, creatures and people, painted with the shape canvas.
use super::canvas::{Canvas, Rgb, mix};
use crate::sim::db::{ItemId, ItemKind, TileId, item, item_def, tile, tile_def};
use crate::sim::rng::hash2;

const WOOD: Rgb = [150, 102, 62];
const DARKWOOD: Rgb = [104, 70, 50];
const METAL: Rgb = [150, 156, 176];
const GOLD: Rgb = [238, 188, 92];
const FLAME: Rgb = [255, 190, 84];
const BONE: Rgb = [226, 214, 186];
const CLOTH: Rgb = [176, 62, 74];

/// Colour of a metal tier: flint, copper, silver, steel, ember, heart.
fn tier_color(name: &str) -> Rgb {
    match name.rsplit('_').next().unwrap_or("") {
        "flint" => [124, 120, 138],
        "copper" => [224, 134, 82],
        "silver" => [190, 222, 240],
        "steel" => [92, 160, 164],
        "ember" => [255, 138, 64],
        "heart" => [255, 128, 190],
        "bone" => BONE,
        "hide" => [150, 104, 70],
        _ => WOOD,
    }
}

/// Objects that live in the tile grid. Canvas is drawn centred on the tile, bottom aligned.
pub fn object(t: TileId, v: i32) -> Option<Canvas> {
    use tile::*;
    let col = tile_def(t).color;
    let h = |k: i32| hash2(v * 13 + k, t as i32);
    let c = match t {
        TRUNK => {
            let mut c = Canvas::new(16, 16);
            c.rect(4, 0, 8, 16, col);
            for y in 0..16 {
                let d = if hash2(v, y / 3).is_multiple_of(3) { 1 } else { 0 };
                for x in [4 + d, 7, 10 - d] {
                    if hash2(x + v * 3, y / 2).is_multiple_of(2) {
                        c.px(x, y, mix(col, [40, 26, 40], 0.4));
                    }
                }
            }
            return Some(flat_sides(c));
        }
        LEAVES => return Some(leaves(v, 0)),
        TALLGRASS => {
            let mut c = Canvas::new(16, 16);
            for k in 0..6 {
                let x = 2.0 + k as f32 * 2.3 + (h(k) % 2) as f32;
                let top = 5.0 + (h(k + 9) % 6) as f32;
                let tint = mix(col, [220, 236, 140], (h(k + 4) % 40) as f32 / 100.0);
                c.line((x, 16.0), (x + (h(k + 3) % 5) as f32 - 2.0, top), 1.2, tint);
            }
            return Some(c);
        }
        FLOWER => {
            let mut c = Canvas::new(16, 16);
            for k in 0..2 + v % 2 {
                let x = 4.0 + k as f32 * 4.0;
                let y = 6.0 + (h(k) % 4) as f32;
                c.line((x, 16.0), (x + 1.0, y), 1.0, [84, 140, 78]);
                c.lit(40);
                c.poly(&[(x - 1.5, y + 3.0), (x + 1.0, y - 1.0), (x + 3.8, y + 3.0)], col);
                c.lit(0);
            }
            return Some(c);
        }
        SAPLING => {
            let mut c = Canvas::new(16, 16);
            c.line((8.0, 16.0), (8.0, 8.0), 1.5, DARKWOOD);
            c.oval(6.0, 8.0, 3.0, 2.0, col).oval(10.5, 6.5, 3.0, 2.2, col);
            c.finish(1.5, true)
        }
        BERRYBUSH => {
            let mut c = Canvas::new(24, 18);
            c.oval(8.0, 12.0, 6.0, 5.0, [74, 128, 74]).oval(16.0, 12.0, 6.5, 5.5, [84, 140, 78]);
            c.oval(12.0, 8.0, 6.0, 5.0, [96, 154, 84]);
            if v < 4 {
                for k in 0..7 {
                    let (x, y) = (5.0 + (h(k) % 14) as f32, 6.0 + (h(k + 30) % 9) as f32);
                    c.oval(x, y, 1.6, 1.6, [222, 60, 96]);
                }
            }
            c.finish(2.0, true)
        }
        MUSHROOM | GLOWCAP => {
            let mut c = Canvas::new(16, 16);
            let big = 1.0 + (v % 3) as f32 * 0.2;
            c.line((8.0, 16.0), (7.5, 9.0), 2.6, [222, 206, 188]);
            c.line((12.5, 16.0), (12.5, 12.0), 1.8, [222, 206, 188]);
            if t == GLOWCAP {
                c.lit(210);
            }
            c.oval(7.5, 8.0, 4.8 * big, 3.2 * big, if t == MUSHROOM { [196, 92, 72] } else { col });
            c.oval(12.5, 11.8, 2.6, 1.8, if t == MUSHROOM { [196, 92, 72] } else { col });
            for y in 9..16 {
                for x in 0..16 {
                    if y as f32 > 8.0 + 1.6 * big
                        && (x - 8i32).abs() > 1
                        && (x < 11 || y > 13 && (x - 12i32).abs() > 0)
                    {
                        c.erase(x, y);
                    }
                }
            }
            c.finish(1.6, true)
        }
        ROOTS => {
            let mut c = Canvas::new(16, 16);
            for k in 0..4 {
                let x = 2.0 + k as f32 * 4.0;
                let l = 6.0 + (h(k) % 10) as f32;
                c.line(
                    (x, 0.0),
                    (x + (h(k + 5) % 5) as f32 - 2.0, l),
                    1.4,
                    mix(col, [70, 50, 50], (k % 2) as f32 * 0.3),
                );
            }
            return Some(c);
        }
        SPIKE => {
            let mut c = Canvas::new(16, 16);
            c.poly(&[(1.0, 0.0), (8.0, 0.0), (4.5, 9.0 + (h(1) % 6) as f32)], col);
            c.poly(&[(8.0, 0.0), (14.0, 0.0), (11.0, 5.0 + (h(2) % 6) as f32)], col);
            c.finish(2.0, true)
        }
        CRYSTAL => {
            let mut c = Canvas::new(16, 20);
            c.lit(120);
            for k in 0..3 {
                let x = 4.0 + k as f32 * 4.0;
                let top = 3.0 + (h(k) % 8) as f32;
                let lean = (k as f32 - 1.0) * 2.0;
                let tint = mix(col, [255, 190, 250], (h(k + 7) % 50) as f32 / 100.0);
                c.poly(
                    &[
                        (x - 2.2, 20.0),
                        (x - 2.0 + lean, top + 4.0),
                        (x + lean, top),
                        (x + 2.0 + lean, top + 4.0),
                        (x + 2.2, 20.0),
                    ],
                    tint,
                );
            }
            let mut c = c.finish(1.8, true);
            c.echo.iter_mut().zip(&c.rgba).for_each(|(e, p)| *e = if p[3] > 0 { 160 } else { 0 });
            c
        }
        EMBERBLOOM => {
            let mut c = Canvas::new(16, 16);
            c.line((8.0, 16.0), (8.0, 9.0), 1.5, [110, 60, 50]);
            c.lit(220);
            for k in 0..5 {
                let a = k as f32 * 1.256 - 1.57;
                c.oval(8.0 + a.cos() * 3.0, 7.0 + a.sin() * 3.0, 2.1, 2.1, col);
            }
            c.oval(8.0, 7.0, 1.6, 1.6, [255, 232, 160]);
            c
        }
        BONES => {
            let mut c = Canvas::new(16, 16);
            c.oval(5.0, 12.5, 3.2, 2.8, col);
            c.line((8.0, 14.5), (14.0, 13.0), 1.8, col).line((9.0, 12.0), (13.0, 15.0), 1.6, col);
            let mut c = c.finish(1.5, true);
            c.px(4, 12, [40, 30, 44]);
            c.px(6, 12, [40, 30, 44]);
            c
        }
        URN => {
            let mut c = Canvas::new(16, 16);
            let tint = [[190, 120, 84], [120, 130, 168], [150, 150, 108]][v as usize % 3];
            c.oval(8.0, 11.0, 4.6, 4.8, tint).rect(6, 3, 4, 4, tint).rect(
                5,
                2,
                6,
                2,
                mix(tint, [255, 240, 210], 0.2),
            );
            c.rect(4, 10, 8, 1, mix(tint, [40, 20, 40], 0.5));
            c.finish(2.2, true)
        }
        TORCH => {
            let mut c = Canvas::new(16, 16);
            c.line((8.0, 15.0), (8.0, 8.0), 2.0, WOOD);
            let mut c = c.finish(1.2, true);
            c.lit(255);
            let f = v % 4;
            c.oval(8.0, 6.5, 2.6, 2.8, [255, 140, 52]);
            c.oval(8.0 + [0.0, 0.6, 0.0, -0.6][f as usize], 4.5, 1.6, 2.4, FLAME);
            c.oval(8.0, 6.5, 1.2, 1.6, [255, 244, 206]);
            c
        }
        LANTERN => {
            let mut c = Canvas::new(16, 16);
            c.rect(5, 3, 6, 2, METAL).rect(5, 12, 6, 2, METAL).line((8.0, 0.0), (8.0, 3.0), 1.2, METAL);
            c.lit(250).rect(6, 5, 4, 7, [214, 240, 255]);
            c.finish(1.2, true)
        }
        DOOR => {
            let mut c = Canvas::new(16, 16);
            c.rect(5, 0, 6, 16, WOOD).rect(5, 2, 6, 1, DARKWOOD).rect(5, 13, 6, 1, DARKWOOD);
            c.rect(9, 8, 1, 2, GOLD);
            return Some(flat_sides(c));
        }
        DOOR_OPEN => {
            let mut c = Canvas::new(16, 16);
            c.rect(2, 0, 2, 16, DARKWOOD);
            return Some(flat_sides(c));
        }
        ROPE => {
            let mut c = Canvas::new(16, 16);
            c.rect(7, 0, 2, 16, col);
            for y in (0..16).step_by(4) {
                c.rect(6, y, 4, 1, mix(col, [90, 60, 40], 0.4));
            }
            return Some(flat_sides(c));
        }
        PLATFORM => {
            let mut c = Canvas::new(16, 16);
            c.rect(0, 0, 16, 3, col)
                .rect(0, 3, 16, 1, DARKWOOD)
                .rect(2, 3, 2, 4, DARKWOOD)
                .rect(12, 3, 2, 4, DARKWOOD);
            return Some(c);
        }
        BED => {
            let mut c = Canvas::new(28, 16);
            let blanket = [[178, 76, 84], [84, 122, 178], [112, 150, 86]][v as usize % 3];
            c.rect(1, 5, 3, 11, WOOD).rect(24, 8, 3, 8, WOOD).rect(3, 11, 22, 3, DARKWOOD);
            c.rect(4, 8, 7, 4, [236, 230, 220]).rect(10, 7, 14, 5, blanket).rect(
                10,
                7,
                3,
                5,
                mix(blanket, [255, 240, 220], 0.4),
            );
            c.finish(1.8, true)
        }
        WORKBENCH => {
            let mut c = Canvas::new(28, 20);
            c.rect(1, 8, 26, 4, WOOD)
                .rect(3, 12, 3, 8, DARKWOOD)
                .rect(22, 12, 3, 8, DARKWOOD)
                .rect(5, 15, 18, 2, DARKWOOD);
            c.rect(6, 4, 6, 4, METAL).line((16.0, 7.0), (23.0, 3.0), 1.6, WOOD).rect(21, 1, 4, 4, METAL);
            c.finish(1.5, true)
        }
        FORGE => {
            let mut c = Canvas::new(28, 28);
            c.poly(
                &[
                    (2.0, 28.0),
                    (4.0, 12.0),
                    (9.0, 9.0),
                    (9.0, 1.0),
                    (18.0, 1.0),
                    (18.0, 9.0),
                    (24.0, 12.0),
                    (26.0, 28.0),
                ],
                [118, 112, 128],
            );
            for k in 0..9 {
                let (x, y) = (4 + (h(k) % 18) as i32, 12 + (h(k + 11) % 14) as i32);
                c.rect(x, y, 3, 2, [100, 94, 112]);
            }
            c.lit(255).oval(14.0, 22.0, 6.0, 5.0, [255, 120, 44]).oval(14.0, 24.0, 4.0, 3.2, [255, 206, 104]);
            c.lit(0).rect(7, 26, 14, 2, [80, 74, 92]);
            c.finish(1.8, true)
        }
        KITCHEN => {
            let mut c = Canvas::new(28, 22);
            c.rect(2, 14, 24, 8, [130, 118, 122]).rect(1, 12, 26, 3, WOOD);
            c.oval(9.0, 9.0, 6.0, 4.5, [70, 70, 88]).rect(3, 5, 12, 2, [92, 92, 112]);
            c.lit(230).rect(6, 17, 6, 3, [255, 150, 60]).lit(0);
            c.rect(18, 8, 6, 4, [214, 176, 112]).line((21.0, 8.0), (25.0, 2.0), 1.4, WOOD);
            c.finish(1.6, true)
        }
        LOOM => {
            let mut c = Canvas::new(28, 26);
            c.rect(3, 2, 3, 24, WOOD)
                .rect(22, 2, 3, 24, WOOD)
                .rect(2, 3, 24, 2, DARKWOOD)
                .rect(2, 20, 24, 2, DARKWOOD);
            for k in 0..7 {
                c.rect(7 + k * 2, 5, 1, 15, if k % 2 == 0 { [170, 150, 226] } else { [226, 214, 240] });
            }
            c.rect(7, 13, 14, 5, [150, 108, 206]).rect(7, 14, 14, 1, GOLD);
            c.finish(1.3, true)
        }
        HEARTH => {
            let mut c = Canvas::new(40, 30);
            for k in 0..7 {
                let a = k as f32 / 6.0 * std::f32::consts::PI;
                c.oval(20.0 - a.cos() * 14.0, 27.5 - a.sin() * 1.5, 4.2, 3.4, [124, 118, 136]);
            }
            c.line((10.0, 25.0), (28.0, 20.0), 3.2, DARKWOOD).line((30.0, 25.0), (12.0, 20.0), 3.2, WOOD);
            let mut c = c.finish(2.0, true);
            let f = v as f32 * 1.571;
            c.lit(255);
            c.oval(20.0, 18.0, 8.5, 7.0, [255, 112, 40]);
            c.oval(20.0 + f.sin(), 13.0, 5.5, 8.5, [255, 150, 54]);
            c.oval(15.0 + f.cos(), 15.0, 3.0, 6.0 + f.sin(), [255, 138, 48]);
            c.oval(25.0 - f.cos(), 15.0, 3.0, 6.0 - f.sin(), [255, 138, 48]);
            c.oval(20.0 - f.sin() * 0.7, 17.0, 4.4, 6.4, FLAME).oval(20.0, 20.0, 3.0, 3.6, [255, 246, 214]);
            c
        }
        WAYSTONE => {
            let mut c = Canvas::new(24, 30);
            c.poly(&[(6.0, 30.0), (7.0, 8.0), (12.0, 2.0), (17.0, 8.0), (18.0, 30.0)], [112, 118, 142]);
            c.rect(4, 27, 16, 3, [92, 96, 120]);
            c.lit(230).line((12.0, 8.0), (12.0, 22.0), 1.6, col).oval(12.0, 12.0, 3.0, 3.0, col).line(
                (9.0, 19.0),
                (15.0, 19.0),
                1.4,
                col,
            );
            c.finish(2.5, true)
        }
        BARLEY => {
            let mut c = Canvas::new(16, 20);
            let g = (v % 4) as f32;
            let tint = mix([110, 168, 84], col, g / 3.0);
            for k in 0..5 {
                let x = 2.5 + k as f32 * 2.8;
                let top = 16.0 - g * 4.0 - (h(k) % 2) as f32;
                c.line((x, 20.0), (x, top), 1.2, tint);
                if g >= 2.0 {
                    c.oval(x, top + 1.0, 1.4, 2.6, tint);
                }
            }
            return Some(c);
        }
        DECOY => {
            let mut c = Canvas::new(16, 16);
            c.oval(8.0, 11.0, 6.0, 5.0, [132, 126, 142]).oval(8.0, 5.5, 4.0, 3.6, [148, 142, 156]);
            c.lit(200).rect(6, 5, 1, 2, col).rect(9, 5, 1, 2, col).lit(0).rect(6, 10, 5, 2, [50, 40, 60]);
            c.finish(2.0, true)
        }
        CHIME => {
            let mut c = Canvas::new(16, 16);
            c.rect(3, 1, 10, 2, WOOD);
            c.lit(60);
            for k in 0..4 {
                c.rect(3 + k * 3, 3, 2, 6 + [2, 5, 4, 1][k as usize], col);
            }
            c.finish(1.2, true)
        }
        THORNS => {
            let mut c = Canvas::new(16, 16);
            for k in 0..4 {
                let x = 2.0 + k as f32 * 4.0;
                c.poly(&[(x - 1.8, 16.0), (x, 6.0 + (k % 2) as f32 * 2.0), (x + 1.8, 16.0)], METAL);
            }
            c.finish(1.4, true)
        }
        TABLE => {
            let mut c = Canvas::new(28, 16);
            c.rect(1, 5, 26, 3, WOOD).rect(4, 8, 2, 8, DARKWOOD).rect(22, 8, 2, 8, DARKWOOD);
            c.rect(8, 2, 4, 3, [196, 140, 90]).oval(18.0, 4.0, 3.0, 1.6, [220, 214, 204]);
            c.finish(1.3, true)
        }
        BANNER => {
            let mut c = Canvas::new(16, 28);
            let tint = [CLOTH, [70, 108, 160], [92, 138, 92]][v as usize % 3];
            c.rect(1, 0, 14, 2, WOOD)
                .poly(&[(3.0, 2.0), (13.0, 2.0), (13.0, 26.0), (8.0, 21.0), (3.0, 26.0)], tint);
            c.oval(8.0, 10.0, 2.8, 2.8, GOLD);
            c.finish(1.5, true)
        }
        CHEST => {
            let mut c = Canvas::new(22, 18);
            c.rect(2, 8, 18, 10, WOOD)
                .poly(&[(2.0, 8.0), (4.0, 3.0), (18.0, 3.0), (20.0, 8.0)], [176, 122, 72]);
            c.rect(4, 3, 2, 15, GOLD).rect(16, 3, 2, 15, GOLD).rect(2, 8, 18, 1, DARKWOOD);
            c.lit(150).rect(9, 7, 4, 4, [255, 220, 130]);
            c.finish(1.6, true)
        }
        BELL => {
            let mut c = Canvas::new(48, 60);
            c.rect(3, 4, 4, 56, [98, 84, 96]).rect(41, 4, 4, 56, [98, 84, 96]).rect(
                1,
                2,
                46,
                5,
                [116, 98, 106],
            );
            c.rect(21, 6, 6, 5, [120, 100, 84]);
            c.lit(26);
            c.poly(
                &[
                    (17.0, 14.0),
                    (20.0, 10.0),
                    (28.0, 10.0),
                    (31.0, 14.0),
                    (33.0, 30.0),
                    (38.0, 42.0),
                    (38.0, 45.0),
                    (10.0, 45.0),
                    (10.0, 42.0),
                    (15.0, 30.0),
                ],
                [196, 150, 82],
            );
            c.rect(10, 41, 28, 3, [226, 182, 104]).rect(16, 20, 16, 2, [226, 182, 104]);
            c.lit(200).oval(24.0, 31.0, 2.6, 4.0, [255, 226, 150]).lit(0).oval(
                24.0,
                48.0,
                3.2,
                3.4,
                [150, 110, 70],
            );
            let mut c = c.finish(4.0, true);
            c.echo.iter_mut().zip(&c.rgba).for_each(|(e, p)| *e = if p[3] > 0 { 120 } else { 0 });
            c
        }
        GRAVE => {
            let mut c = Canvas::new(16, 18);
            c.poly(&[(3.0, 18.0), (3.0, 7.0), (8.0, 2.0), (13.0, 7.0), (13.0, 18.0)], [140, 142, 162]);
            c.rect(7, 6, 2, 7, [100, 100, 124]).rect(5, 8, 6, 2, [100, 100, 124]);
            c.finish(2.0, true)
        }
        ECHOSTONE => {
            let mut c = Canvas::new(32, 40);
            c.poly(&[(6.0, 40.0), (8.0, 32.0), (24.0, 32.0), (26.0, 40.0)], [96, 92, 126]);
            let g = if v >= 4 { 40 } else { 220 };
            c.lit(g).poly(&[(16.0, 2.0), (23.0, 14.0), (16.0, 29.0), (9.0, 14.0)], [176, 156, 255]);
            c.poly(&[(16.0, 6.0), (19.0, 14.0), (16.0, 22.0), (13.0, 14.0)], [226, 216, 255]);
            c.finish(3.0, true)
        }
        CAGE => {
            let mut c = Canvas::new(24, 28);
            c.line((12.0, 0.0), (12.0, 6.0), 1.2, [210, 210, 230]);
            c.oval(12.0, 17.0, 8.0, 10.5, [206, 206, 228]);
            for k in 0..6 {
                let y = 8.0 + k as f32 * 3.4;
                c.line((4.0, y + 2.0), (20.0, y), 1.0, [170, 170, 204]);
            }
            c.lit(120).oval(12.0, 14.0, 2.6, 1.6, [255, 226, 180]);
            c.finish(2.5, true)
        }
        _ => return None,
    };
    Some(c)
}

/// Simple vertical shading for things that must tile vertically without outlines at the joins.
fn flat_sides(mut c: Canvas) -> Canvas {
    for y in 0..c.h {
        for x in 0..c.w {
            let i = (y * c.w + x) as usize;
            if c.rgba[i][3] == 0 {
                continue;
            }
            let solid = |x: i32| x >= 0 && x < c.w && c.rgba[(y * c.w + x) as usize][3] > 0;
            let (l, r) = (solid(x - 1), solid(x + 1));
            let p = [c.rgba[i][0], c.rgba[i][1], c.rgba[i][2]];
            let q = if !r {
                mix(p, [18, 12, 34], 0.6)
            } else if !l {
                mix(p, [255, 240, 210], 0.22)
            } else {
                p
            };
            c.rgba[i] = [q[0], q[1], q[2], 255];
            c.z[i] = if l && r { 1.5 } else { 0.3 };
        }
    }
    c
}

/// 16 px inventory icon; tools point up and to the right so they can be swung.
pub fn icon(id: ItemId) -> Canvas {
    let d = item_def(id);
    let t = tier_color(&d.name);
    let mut c = Canvas::new(16, 16);
    match &d.kind {
        ItemKind::Block(_) | ItemKind::Place(_) => {
            if let Some(tl) = d.tile {
                if tile_def(tl).solid && tl != tile::DOOR {
                    let s = super::terrain::sheet(tl);
                    for y in 0..12 {
                        for x in 0..12 {
                            let i = (y * s.w + x) as usize;
                            let edge = x == 0 || y == 0 || x == 11 || y == 11;
                            if edge && (x == 0 || x == 11) && (y == 0 || y == 11) {
                                continue;
                            }
                            let p = [s.rgba[i][0], s.rgba[i][1], s.rgba[i][2]];
                            let p = if y == 1 || x == 1 { mix(p, [255, 246, 220], 0.3) } else { p };
                            c.px(x + 2, y + 2, if edge { mix(p, [16, 10, 30], 0.75) } else { p });
                        }
                    }
                    return c;
                }
                if let Some(o) = object(tl, 0) {
                    return shrink(&o, 16);
                }
            }
            c
        }
        ItemKind::Pick { .. }
        | ItemKind::Axe { .. }
        | ItemKind::Shovel { .. }
        | ItemKind::Rod(_)
        | ItemKind::Use(_) => {
            c.line((3.0, 13.5), (11.0, 5.0), 1.9, WOOD);
            c.poly(
                &[
                    (4.5, 3.6),
                    (8.5, 1.6),
                    (12.4, 3.4),
                    (14.4, 7.4),
                    (12.6, 11.6),
                    (11.6, 8.0),
                    (10.6, 5.6),
                    (8.0, 4.4),
                ],
                t,
            );
            c.finish(1.2, true)
        }
        ItemKind::Blade { .. } => {
            match id {
                item::CLUB => {
                    c.line((3.0, 13.0), (8.0, 8.0), 2.0, DARKWOOD).line((7.5, 8.5), (12.5, 3.5), 4.4, WOOD);
                }
                item::BLADE_STEEL => {
                    c.line((2.5, 13.5), (10.0, 6.0), 2.0, WOOD)
                        .poly(&[(6.0, 4.0), (10.0, 0.8), (15.2, 6.0), (12.0, 10.0)], t);
                }
                _ => {
                    c.line((2.0, 14.0), (4.5, 11.5), 2.0, DARKWOOD).line((3.0, 9.4), (6.6, 13.0), 1.8, GOLD);
                    c.poly(&[(4.6, 10.0), (11.6, 2.4), (14.4, 1.6), (13.6, 4.4), (6.0, 11.4)], t);
                }
            }
            c.finish(1.2, true)
        }
        ItemKind::Bow { .. } => {
            let w = if id == item::BOW_WOOD { WOOD } else { t };
            c.line((4.0, 2.0), (11.0, 3.6), 1.9, w).line((11.0, 3.6), (13.0, 8.0), 2.1, w).line(
                (13.0, 8.0),
                (13.6, 13.0),
                1.9,
                w,
            );
            let mut c = c.finish(1.0, true);
            c.line((4.0, 2.5), (13.0, 13.0), 0.9, [230, 226, 214]);
            c
        }
        ItemKind::Horn { .. } => {
            c.poly(
                &[
                    (1.5, 12.0),
                    (5.0, 9.6),
                    (8.0, 5.0),
                    (11.0, 1.5),
                    (14.8, 5.0),
                    (12.0, 9.0),
                    (7.0, 12.6),
                    (2.6, 14.0),
                ],
                t,
            );
            c.line((9.6, 2.8), (13.6, 6.8), 1.3, GOLD);
            c.finish(2.0, true)
        }
        ItemKind::Garb(_) => {
            c.poly(
                &[
                    (1.0, 4.0),
                    (5.0, 2.0),
                    (11.0, 2.0),
                    (15.0, 4.0),
                    (14.0, 9.0),
                    (12.0, 8.0),
                    (12.0, 15.0),
                    (4.0, 15.0),
                    (4.0, 8.0),
                    (2.0, 9.0),
                ],
                t,
            );
            c.poly(&[(6.0, 2.0), (10.0, 2.0), (8.0, 5.0)], mix(t, [30, 20, 50], 0.6));
            c.rect(4, 10, 8, 2, mix(t, [50, 30, 40], 0.5)).rect(7, 10, 2, 2, GOLD);
            c.finish(1.8, true)
        }
        ItemKind::Charm(_) => {
            let col = [
                [140, 220, 120],
                [190, 220, 255],
                [160, 230, 240],
                [222, 206, 244],
                [150, 120, 96],
                [255, 226, 120],
                [90, 170, 230],
                [255, 120, 70],
                [150, 156, 190],
                [130, 240, 220],
                [255, 120, 140],
                [110, 110, 200],
            ][(id - item::CHARM_LEAP) as usize % 12];
            c.line((3.0, 2.0), (8.0, 7.0), 1.0, GOLD).line((13.0, 2.0), (8.0, 7.0), 1.0, GOLD);
            match id % 3 {
                0 => c.oval(8.0, 10.0, 4.2, 4.2, GOLD).lit(90).oval(8.0, 10.0, 2.6, 2.6, col),
                1 => c
                    .poly(&[(8.0, 5.0), (12.6, 10.0), (8.0, 15.0), (3.4, 10.0)], GOLD)
                    .lit(90)
                    .poly(&[(8.0, 7.0), (10.6, 10.0), (8.0, 13.0), (5.4, 10.0)], col),
                _ => c.rect(4, 6, 8, 8, GOLD).lit(90).rect(5, 7, 6, 6, col),
            };
            c.finish(1.2, true)
        }
        ItemKind::Throw(_) => {
            let col = [[170, 90, 70], [90, 210, 180], [230, 190, 110]][(id - item::THUNDERPOT) as usize % 3];
            c.oval(7.5, 10.0, 5.0, 4.8, col).rect(5, 3, 5, 3, mix(col, [255, 240, 220], 0.2));
            c.line((8.0, 3.0), (12.0, 1.0), 1.0, WOOD).lit(250).oval(12.5, 1.5, 1.3, 1.3, FLAME);
            c.finish(2.0, true)
        }
        ItemKind::Ammo => {
            c.line((3.0, 13.0), (12.0, 4.0), 1.1, WOOD).poly(&[(10.0, 3.0), (15.0, 1.0), (13.0, 6.0)], METAL);
            c.poly(&[(1.0, 12.0), (4.0, 11.0), (5.0, 12.0), (4.0, 15.0)], [236, 226, 214]);
            c.finish(0.9, true)
        }
        ItemKind::Food { .. } => food(id),
        ItemKind::Material => material(id),
    }
}

fn food(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    match id {
        item::BERRY => {
            c.oval(5.5, 10.0, 3.4, 3.4, [214, 52, 92]).oval(10.5, 11.0, 3.4, 3.4, [196, 44, 92]).oval(
                8.5,
                6.5,
                3.2,
                3.2,
                [232, 76, 106],
            );
            c.line((8.0, 4.0), (11.0, 1.5), 1.2, [84, 140, 78]);
        }
        item::MUSHROOM | item::GLOWCAP => {
            let col = if id == item::MUSHROOM { [196, 92, 72] } else { [90, 240, 200] };
            c.rect(6, 8, 4, 6, [230, 216, 198]).oval(8.0, 6.5, 6.0, 4.2, col);
        }
        item::RAW_MEAT | item::ROAST => {
            let col = if id == item::ROAST { [168, 96, 52] } else { [216, 92, 92] };
            c.line((10.0, 10.0), (14.0, 14.0), 2.2, BONE).oval(6.8, 6.8, 5.6, 4.8, col);
            c.oval(5.0, 5.6, 1.8, 1.4, mix(col, [255, 230, 200], 0.4));
        }
        item::BARLEY => {
            for k in 0..3 {
                let x = 4.5 + k as f32 * 3.4;
                c.line((8.0, 15.0), (x, 5.0), 1.0, [200, 168, 84]).oval(x, 4.5, 1.8, 3.2, [232, 200, 104]);
            }
        }
        item::DEEPFISH => {
            c.oval(7.0, 8.5, 5.6, 3.4, [92, 150, 190])
                .poly(&[(11.0, 8.5), (15.4, 4.8), (15.4, 12.4)], [72, 124, 170]);
            c.lit(220).oval(4.0, 7.6, 1.0, 1.0, [220, 255, 240]);
        }
        item::BREAD => {
            c.oval(8.0, 9.0, 6.6, 4.4, [206, 146, 78]);
            for k in 0..3 {
                c.line((4.6 + k as f32 * 3.0, 10.5), (6.0 + k as f32 * 3.0, 7.0), 1.0, [240, 202, 136]);
            }
        }
        item::PIE => {
            c.poly(&[(2.0, 9.0), (14.0, 9.0), (12.0, 14.0), (4.0, 14.0)], [196, 136, 74]).oval(
                8.0,
                8.4,
                6.6,
                2.8,
                [226, 172, 98],
            );
            c.oval(8.0, 8.0, 3.6, 1.3, [180, 40, 84]);
        }
        item::FEAST => {
            c.oval(8.0, 12.0, 7.4, 2.6, [214, 214, 226]).oval(6.5, 8.0, 4.4, 3.6, [176, 100, 54]).oval(
                12.0,
                9.6,
                2.2,
                2.2,
                [214, 60, 90],
            );
            c.oval(3.2, 10.6, 1.8, 1.6, [120, 180, 90]);
        }
        _ => {
            let soup = if id == item::SOUP { [104, 176, 196] } else { [186, 122, 76] };
            c.poly(&[(1.5, 7.0), (14.5, 7.0), (12.0, 14.0), (4.0, 14.0)], [126, 92, 78])
                .oval(8.0, 7.0, 6.4, 2.2, soup);
            c.oval(6.0, 6.8, 1.4, 0.9, [240, 220, 180]).oval(10.0, 7.2, 1.2, 0.8, [220, 120, 90]);
        }
    }
    c.finish(1.8, true)
}

fn material(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    let name = item_def(id).name.as_str();
    if name.ends_with("_bar") {
        let t = tier_color(match name {
            "deepsteel_bar" => "x_steel",
            n => n.trim_end_matches("_bar"),
        });
        let t = match id {
            item::COPPER_BAR => [224, 134, 82],
            item::SILVER_BAR => [190, 222, 240],
            item::EMBER_BAR => [255, 138, 64],
            item::HEART_BAR => [255, 128, 190],
            _ => t,
        };
        if matches!(id, item::EMBER_BAR | item::HEART_BAR) {
            c.lit(80);
        }
        c.poly(&[(1.0, 12.0), (4.0, 6.0), (13.0, 5.0), (15.0, 10.0), (12.0, 13.0)], t);
        c.poly(&[(4.2, 6.4), (12.6, 5.4), (11.0, 8.6), (3.4, 9.6)], mix(t, [255, 250, 235], 0.4));
        return c.finish(1.2, true);
    }
    let ore = match id {
        item::COAL => Some(tile::COAL),
        item::COPPER_ORE => Some(tile::COPPER),
        item::SILVER_ORE => Some(tile::SILVER),
        item::DEEPSTEEL_ORE => Some(tile::DEEPSTEEL),
        _ => None,
    };
    if let Some(o) = ore {
        let col = tile_def(o).color;
        let rock = if o == tile::COAL { [64, 60, 76] } else { [112, 108, 126] };
        c.poly(&[(2.0, 9.0), (5.0, 3.0), (11.0, 2.5), (14.5, 8.0), (12.0, 14.0), (4.0, 13.5)], rock);
        c.oval(6.0, 6.6, 2.2, 1.9, col).oval(10.6, 8.6, 2.4, 2.0, col).oval(6.6, 11.2, 1.8, 1.5, col);
        return c.finish(1.6, true);
    }
    match id {
        item::WOOD => {
            c.line((3.0, 11.0), (12.0, 5.0), 5.4, WOOD)
                .oval(12.2, 4.9, 2.2, 2.8, [222, 180, 124])
                .oval(12.2, 4.9, 0.9, 1.2, WOOD);
        }
        item::FIBER => {
            for k in 0..4 {
                c.line(
                    (3.0 + k as f32 * 2.5, 14.0),
                    (6.0 + k as f32 * 2.0, 2.0),
                    1.4,
                    mix([140, 180, 92], [220, 210, 130], k as f32 * 0.2),
                );
            }
            c.rect(4, 7, 9, 2, [200, 170, 110]);
        }
        item::EMBERGLASS | item::HEARTSONG | item::QUARTZ | item::AMBER => {
            let col = match id {
                item::EMBERGLASS => [255, 122, 56],
                item::HEARTSONG => [255, 120, 190],
                item::QUARTZ => [226, 206, 255],
                _ => [255, 186, 72],
            };
            c.lit(70);
            c.poly(&[(8.0, 1.0), (12.0, 6.0), (10.0, 14.5), (6.0, 14.5), (4.0, 6.0)], col);
            c.poly(&[(8.0, 1.5), (9.5, 6.0), (8.0, 14.0), (6.0, 6.0)], mix(col, [255, 255, 255], 0.45));
        }
        item::HIDE => {
            c.poly(
                &[
                    (2.0, 3.0),
                    (6.0, 4.5),
                    (10.0, 4.5),
                    (14.0, 3.0),
                    (12.5, 8.0),
                    (14.0, 13.0),
                    (9.0, 12.0),
                    (7.0, 12.0),
                    (2.0, 13.0),
                    (3.5, 8.0),
                ],
                [162, 112, 76],
            );
        }
        item::CHITIN => {
            c.poly(
                &[(8.0, 1.5), (14.0, 6.0), (12.0, 13.0), (8.0, 15.0), (4.0, 13.0), (2.0, 6.0)],
                [96, 110, 170],
            );
            c.line((8.0, 2.0), (8.0, 14.0), 1.0, [60, 66, 120]);
        }
        item::SILK | item::HUSHSILK => {
            let col = if id == item::SILK { [232, 228, 244] } else { [96, 92, 122] };
            c.rect(4, 2, 8, 2, WOOD).rect(4, 12, 8, 2, WOOD).oval(8.0, 8.0, 4.6, 4.4, col);
            for k in 0..3 {
                c.line(
                    (4.0, 6.0 + k as f32 * 2.4),
                    (12.0, 5.0 + k as f32 * 2.4),
                    0.9,
                    mix(col, [60, 50, 90], 0.3),
                );
            }
        }
        item::BONE => {
            c.line((4.0, 12.0), (12.0, 4.0), 2.2, BONE)
                .oval(3.4, 11.0, 1.7, 1.7, BONE)
                .oval(5.0, 12.8, 1.7, 1.7, BONE);
            c.oval(11.0, 3.2, 1.7, 1.7, BONE).oval(12.8, 5.0, 1.7, 1.7, BONE);
        }
        item::GLOWDUST => {
            c.lit(230);
            for k in 0..9 {
                let h = hash2(k, 77);
                c.oval(3.0 + (h % 10) as f32, 4.0 + (h >> 8 & 7) as f32, 1.2, 1.2, [180, 255, 210]);
            }
        }
        item::EMBERBLOOM => return object(tile::EMBERBLOOM, 0).map_or(c, |o| shrink(&o, 16)),
        item::SAPLING => return object(tile::SAPLING, 0).map_or(c, |o| shrink(&o, 16)),
        _ => {
            c.oval(8.0, 8.0, 5.0, 5.0, [200, 200, 200]);
        }
    }
    c.finish(1.6, true)
}

/// Nearest-neighbour fit into a square icon.
pub fn shrink(o: &Canvas, s: i32) -> Canvas {
    let mut c = Canvas::new(s, s);
    let m = o.w.max(o.h);
    let k = if m > s { m as f32 / s as f32 } else { 1.0 };
    let (ow, oh) = (o.w as f32 / k, o.h as f32 / k);
    let (dx, dy) = ((s as f32 - ow) * 0.5, (s as f32 - oh) * 0.5);
    for y in 0..s {
        for x in 0..s {
            let (sx, sy) = (((x as f32 + 0.5 - dx) * k) as i32, ((y as f32 + 0.5 - dy) * k) as i32);
            if (x as f32) < dx.floor()
                || (y as f32) < dy.floor()
                || sx >= o.w
                || sy >= o.h
                || sx < 0
                || sy < 0
            {
                continue;
            }
            let (i, j) = ((y * s + x) as usize, (sy * o.w + sx) as usize);
            c.rgba[i] = o.rgba[j];
            c.glow[i] = o.glow[j];
        }
    }
    c
}

// ---- people --------------------------------------------------------------------------------------

/// Parts are light grey where they will be tinted per person.
pub const PARTS: [&str; 16] = [
    "head", "hair0", "hair1", "hair2", "hair3", "beard0", "beard1", "beard2", "torso", "arm", "leg",
    "p_head", "p_cloak", "p_cloak2", "p_arm", "p_leg",
];
pub fn part(name: &str) -> Canvas {
    const G: Rgb = [214, 210, 206];
    let teal = [42, 138, 142];
    let mut c = Canvas::new(16, 16);
    match name {
        "head" => {
            c.oval(8.0, 9.0, 4.6, 4.2, [236, 186, 150]).oval(12.4, 10.0, 1.7, 1.5, [236, 160, 130]);
            let mut c = c.finish(2.2, true);
            c.px(10, 8, [34, 22, 40]);
            c.px(10, 9, [34, 22, 40]);
            return c;
        }
        "hair0" => {
            // Pointed felt hat.
            c.poly(&[(2.0, 7.4), (4.4, 2.6), (3.0, 0.0), (9.0, 1.6), (12.6, 7.4)], G).rect(
                2,
                6,
                12,
                2,
                mix(G, [120, 100, 110], 0.4),
            );
        }
        "hair1" => {
            c.oval(7.2, 5.8, 5.0, 3.4, G).oval(3.6, 8.6, 1.8, 3.2, G);
        }
        "hair2" => {
            // Miner's cap with a lamp.
            c.oval(8.0, 5.8, 5.2, 3.4, G).rect(3, 6, 11, 2, mix(G, [110, 100, 110], 0.4)).lit(240).oval(
                12.0,
                4.6,
                1.6,
                1.6,
                [255, 236, 160],
            );
        }
        "hair3" => {
            c.oval(7.0, 4.0, 2.6, 2.6, G).oval(7.4, 6.2, 5.0, 2.8, G).line((3.4, 8.0), (2.6, 12.0), 2.0, G);
        }
        "beard0" => {
            c.poly(&[(6.0, 10.6), (13.4, 10.6), (12.0, 14.0), (9.4, 15.8), (7.0, 13.6)], G);
        }
        "beard1" => {
            c.oval(10.0, 12.0, 3.6, 2.0, G);
        }
        "beard2" => return c,
        "torso" => {
            c.poly(&[(4.6, 2.0), (11.0, 2.0), (12.6, 11.0), (3.4, 11.0)], G)
                .rect(3, 8, 10, 2, [104, 70, 50])
                .rect(8, 8, 2, 2, GOLD);
        }
        "arm" => {
            c.line((8.0, 2.6), (8.0, 8.0), 3.2, G).oval(8.0, 9.2, 1.7, 1.6, [236, 186, 150]);
        }
        "leg" => {
            c.line((8.0, 1.6), (8.0, 4.4), 3.0, [92, 78, 96]).oval(8.8, 5.4, 2.8, 1.7, [88, 58, 48]);
        }
        "p_head" => {
            // Deep hood with a lit face and a small antler-like tuning fork on the brow.
            c.oval(8.4, 10.0, 4.0, 3.8, [240, 196, 160]);
            c.poly(
                &[
                    (1.6, 14.0),
                    (2.6, 6.4),
                    (7.0, 2.4),
                    (12.0, 4.0),
                    (14.0, 7.6),
                    (9.6, 6.8),
                    (6.6, 9.0),
                    (6.4, 14.6),
                ],
                teal,
            );
            c.lit(200).rect(9, 1, 1, 4, GOLD).rect(12, 1, 1, 4, GOLD).rect(9, 4, 4, 1, GOLD).lit(0);
            let mut c = c.finish(2.2, true);
            c.px(10, 9, [30, 20, 40]);
            c.px(10, 10, [30, 20, 40]);
            return c;
        }
        "p_cloak" | "p_cloak2" => {
            let s = if name == "p_cloak" { 0.0 } else { 1.4 };
            c.poly(
                &[(5.0, 0.0), (11.0, 0.0), (12.8, 11.0), (2.6 - s, 13.0 - s)],
                mix(teal, [20, 30, 60], 0.18),
            );
            c.poly(&[(6.6, 1.0), (11.0, 1.0), (12.2, 11.4), (7.0, 11.4)], [196, 168, 130]);
            // A red scarf and the little bell the Cantor is named for.
            c.oval(8.4, 1.6, 4.2, 1.7, [226, 84, 62]).line(
                (5.6, 2.0),
                (3.0 - s, 6.0 - s),
                2.2,
                [204, 66, 56],
            );
            c.rect(6, 8, 6, 1, [104, 70, 50]).lit(230).oval(9.6, 4.8, 1.6, 1.7, [255, 206, 110]);
        }
        "p_arm" => {
            c.line((8.0, 2.4), (8.0, 8.4), 3.2, teal).oval(8.0, 9.8, 1.7, 1.6, [240, 196, 160]);
        }
        "p_leg" => {
            c.line((8.0, 1.0), (8.0, 6.4), 3.0, [84, 72, 92]).oval(8.8, 7.6, 2.9, 1.7, [96, 62, 48]);
        }
        _ => {}
    }
    c.finish(1.8, true)
}

// ---- creatures -----------------------------------------------------------------------------------

/// Creature frame 0..4, facing right.
pub fn mob(name: &str, f: i32) -> Canvas {
    let ph = f as f32 * std::f32::consts::FRAC_PI_2;
    let (s, k) = (ph.sin(), ph.cos());
    let legs = |c: &mut Canvas, xs: &[f32], y: f32, bottom: f32, col: Rgb| {
        for (i, x) in xs.iter().enumerate() {
            let d = if i % 2 == 0 { s } else { -s } * 2.0;
            c.line((*x, y), (*x + d, bottom), 2.0, col);
        }
    };
    let eye = |c: &mut Canvas, x: f32, y: f32, col: Rgb| {
        c.lit(255).oval(x, y, 1.1, 1.2, col).lit(0);
    };
    match name {
        "woolback" => {
            let mut c = Canvas::new(24, 20);
            legs(&mut c, &[7.0, 10.0, 15.0, 18.0], 13.0, 19.0, [84, 66, 72]);
            c.oval(11.0, 9.0 + k * 0.4, 8.6, 6.0, [232, 224, 212])
                .oval(6.0, 8.0, 3.6, 3.6, [244, 238, 228])
                .oval(13.0, 6.0, 4.0, 3.0, [244, 238, 228]);
            c.oval(19.4, 9.0, 3.2, 3.0, [96, 76, 84]).line((18.0, 6.6), (16.0, 8.4), 1.8, [84, 66, 72]);
            c.oval(20.4, 8.4, 0.8, 0.8, [244, 240, 230]);
            c.finish(2.5, true)
        }
        "grubbin" => {
            let mut c = Canvas::new(20, 12);
            for i in 0..5 {
                let y = 8.0 - (ph + i as f32).sin().abs() * 2.0;
                c.oval(
                    3.6 + i as f32 * 3.0,
                    y,
                    3.0,
                    3.2,
                    mix([232, 200, 160], [214, 150, 130], i as f32 * 0.2),
                );
            }
            c.oval(17.0, 7.0, 0.8, 0.8, [40, 26, 40]);
            c.finish(2.0, true)
        }
        "gloamling" => {
            let mut c = Canvas::new(18, 22);
            legs(&mut c, &[7.0, 11.0], 15.0, 21.0, [42, 38, 66]);
            c.oval(9.0, 12.0, 5.4, 6.0, [64, 58, 98]).oval(10.0, 6.0, 4.8, 4.2, [74, 66, 112]);
            c.poly(&[(5.0, 5.0), (4.0, 0.0), (8.0, 3.0)], [74, 66, 112])
                .poly(&[(10.0, 3.0), (13.0, 0.0), (14.0, 5.0)], [74, 66, 112]);
            c.line((12.0, 11.0), (16.0, 13.0 + s * 2.0), 1.8, [54, 48, 84]);
            eye(&mut c, 11.0, 6.0, [255, 226, 110]);
            eye(&mut c, 13.6, 6.2, [255, 226, 110]);
            c.finish(2.2, true)
        }
        "snapper" | "rimehopper" => {
            let col = if name == "snapper" { [124, 92, 64] } else { [150, 190, 224] };
            let mut c = Canvas::new(22, 18);
            c.line((6.0, 12.0), (3.0 - s, 17.0), 3.0, col).line((14.0, 13.0), (16.0 + s, 17.0), 2.4, col);
            c.oval(9.0, 10.0, 7.0, 5.0, col).poly(
                &[(11.0, 4.0), (21.0, 7.0 - k), (20.0, 9.0), (12.0, 10.0)],
                mix(col, [255, 255, 255], 0.1),
            );
            c.poly(
                &[(12.0, 10.0), (20.0, 10.0 + k), (19.0, 12.6 + k), (11.0, 14.0)],
                mix(col, [60, 30, 50], 0.2),
            );
            for i in 0..3 {
                c.poly(
                    &[
                        (14.0 + i as f32 * 2.0, 8.6),
                        (15.6 + i as f32 * 2.0, 8.6),
                        (14.8 + i as f32 * 2.0, 11.0),
                    ],
                    BONE,
                );
                let x = 4.0 + i as f32 * 3.0;
                c.poly(
                    &[(x - 1.4, 6.6), (x, 2.4), (x + 1.6, 6.0)],
                    mix(col, if name == "snapper" { [110, 160, 80] } else { [240, 250, 255] }, 0.7),
                );
            }
            eye(&mut c, 13.0, 6.4, if name == "snapper" { [255, 170, 70] } else { [90, 240, 255] });
            c.finish(2.2, true)
        }
        "clapperwing" | "duskmoth" | "cindermoth" => {
            let (body, wing, e): (Rgb, Rgb, Rgb) = match name {
                "clapperwing" => ([84, 62, 88], [128, 84, 108], [255, 90, 90]),
                "duskmoth" => ([206, 198, 226], [150, 140, 214], [255, 255, 255]),
                _ => ([90, 50, 50], [255, 124, 56], [255, 240, 180]),
            };
            let mut c = Canvas::new(26, 20);
            let up = [-6.0, -1.0, 5.0, -1.0][f as usize];
            c.lit(if name == "cindermoth" { 160 } else { 0 });
            c.poly(&[(11.0, 9.0), (1.0, 9.0 + up), (3.0, 13.0 + up * 0.6), (10.0, 13.0)], wing);
            c.poly(&[(15.0, 9.0), (25.0, 9.0 + up), (23.0, 13.0 + up * 0.6), (16.0, 13.0)], wing);
            c.lit(0).oval(13.0, 11.0, 3.4, 4.6, body);
            c.poly(&[(10.6, 8.0), (10.0, 4.0), (12.6, 7.0)], body)
                .poly(&[(13.4, 7.0), (16.0, 4.0), (15.4, 8.0)], body);
            eye(&mut c, 12.0, 9.0, e);
            eye(&mut c, 14.6, 9.0, e);
            c.finish(1.8, true)
        }
        "shardback" => {
            let mut c = Canvas::new(26, 18);
            legs(&mut c, &[7.0, 11.0, 15.0, 19.0], 12.0, 17.0, [60, 58, 92]);
            c.oval(12.0, 11.0, 9.0, 4.6, [84, 92, 150]).oval(21.0, 11.6, 3.4, 2.8, [66, 68, 112]);
            c.lit(90);
            for i in 0..4 {
                let x = 6.0 + i as f32 * 4.0;
                c.poly(
                    &[(x - 2.0, 9.0), (x - 1.0, 2.0 + (i % 2) as f32 * 2.4), (x + 2.0, 8.6)],
                    mix([150, 170, 255], [240, 170, 240], i as f32 * 0.25),
                );
            }
            c.lit(0);
            eye(&mut c, 22.4, 11.0, [180, 255, 250]);
            c.finish(2.0, true)
        }
        "sporeling" => {
            let mut c = Canvas::new(20, 22);
            legs(&mut c, &[8.0, 12.0], 15.0, 21.0, [210, 200, 190]);
            c.oval(10.0, 14.0, 4.4, 4.4, [226, 216, 200]).lit(110).oval(
                10.0,
                7.0 - k * 0.6,
                9.0,
                5.4,
                [70, 190, 160],
            );
            c.lit(220)
                .oval(6.0, 5.6, 1.5, 1.3, [200, 255, 230])
                .oval(12.0, 4.4, 1.7, 1.3, [200, 255, 230])
                .lit(0);
            c.oval(11.0, 14.0, 0.9, 1.1, [40, 30, 50]).oval(13.4, 14.0, 0.9, 1.1, [40, 30, 50]);
            c.finish(2.2, true)
        }
        "lanternjaw" => {
            let mut c = Canvas::new(28, 22);
            c.poly(&[(8.0, 12.0), (1.0, 7.0 + s * 2.0), (1.0, 17.0 + s * 2.0)], [40, 78, 104]);
            c.oval(14.0, 12.0, 8.6, 6.0, [52, 98, 126])
                .poly(&[(15.0, 13.0), (26.0, 11.0), (24.0, 18.0), (14.0, 18.0)], [38, 70, 96]);
            for i in 0..4 {
                c.poly(
                    &[
                        (16.0 + i as f32 * 2.4, 12.4),
                        (17.6 + i as f32 * 2.4, 12.4),
                        (16.8 + i as f32 * 2.4, 15.4),
                    ],
                    BONE,
                );
            }
            c.line((15.0, 6.0), (22.0, 2.0), 1.2, [52, 98, 126])
                .lit(255)
                .oval(23.4, 3.4, 2.2, 2.2, [170, 255, 236])
                .lit(0);
            eye(&mut c, 18.0, 9.0, [255, 255, 200]);
            c.finish(2.4, true)
        }
        "chorister" | "bonecaller" | "shade" => {
            let (robe, face, e): (Rgb, Rgb, Rgb) = match name {
                "chorister" => ([60, 124, 140], [190, 226, 226], [190, 255, 250]),
                "bonecaller" => ([120, 84, 56], BONE, [255, 180, 70]),
                _ => ([44, 42, 58], [26, 24, 38], [236, 236, 255]),
            };
            let mut c = Canvas::new(22, 32);
            let w = s * 1.2;
            c.poly(
                &[
                    (7.0, 10.0),
                    (15.0, 10.0),
                    (19.0 + w, 27.0),
                    (15.0, 31.0 + k * 0.6),
                    (11.0 + w, 27.0),
                    (7.0, 31.0 - k * 0.6),
                    (3.0 + w, 27.0),
                ],
                robe,
            );
            c.oval(11.0, 8.0, 5.6, 6.4, mix(robe, [255, 255, 255], 0.08)).oval(12.4, 8.6, 3.6, 4.2, face);
            c.line((14.0, 14.0), (19.0, 17.0 + s), 2.2, robe);
            if name == "bonecaller" {
                c.line((19.0, 8.0), (19.0, 30.0), 1.6, WOOD).oval(19.0, 6.4, 2.4, 2.4, BONE);
            }
            if name == "chorister" {
                c.oval(13.0, 11.0, 1.3, 1.8, [20, 40, 60]);
            }
            eye(&mut c, 11.4, 7.6, e);
            eye(&mut c, 14.6, 7.6, e);
            c.finish(2.4, true)
        }
        "emberhound" => {
            let mut c = Canvas::new(30, 22);
            legs(&mut c, &[7.0, 11.0, 18.0, 22.0], 13.0, 21.0, [60, 36, 44]);
            c.oval(14.0, 11.0, 9.6, 4.8, [78, 44, 50])
                .oval(23.6, 8.0, 4.2, 3.6, [86, 48, 52])
                .poly(&[(25.0, 7.0), (30.0, 9.0), (25.0, 11.6)], [86, 48, 52]);
            c.poly(&[(21.0, 6.0), (20.0, 1.6), (24.0, 4.6)], [86, 48, 52]);
            c.lit(230);
            for i in 0..5 {
                let x = 5.0 + i as f32 * 3.6;
                c.poly(
                    &[(x - 2.0, 8.0), (x - 1.6 - s, 2.6 + (i % 2) as f32 * 2.0), (x + 2.0, 7.4)],
                    [255, 140, 50],
                );
            }
            c.poly(&[(4.0, 10.0), (0.0, 4.0 + s * 2.0), (6.0, 8.0)], [255, 170, 70]).lit(0);
            eye(&mut c, 24.6, 7.4, [255, 240, 150]);
            c.finish(2.2, true)
        }
        "marrowmite" => {
            let mut c = Canvas::new(20, 13);
            legs(&mut c, &[5.0, 8.0, 11.0, 14.0], 7.0, 12.0, [186, 170, 136]);
            c.oval(8.0, 7.0, 6.4, 3.6, BONE).oval(15.0, 7.4, 3.2, 2.8, [206, 190, 156]);
            c.line((17.0, 8.0), (19.4, 10.0 + s), 1.4, [150, 90, 70]);
            eye(&mut c, 16.0, 6.6, [255, 140, 60]);
            c.finish(1.8, true)
        }
        "hushling" => {
            let mut c = Canvas::new(20, 22);
            let ink = [30, 27, 44];
            c.oval(10.0, 9.0, 6.4, 7.0, ink);
            for i in 0..4 {
                let x = 5.0 + i as f32 * 3.2;
                c.line((x, 12.0), (x + (ph + i as f32).sin() * 2.0, 20.0), 2.2, ink);
            }
            c.oval(10.6, 8.4, 4.2, 4.4, [222, 220, 236])
                .oval(9.2, 7.8, 1.1, 1.5, ink)
                .oval(12.6, 7.8, 1.1, 1.5, ink);
            c.finish(2.6, true)
        }
        "muffler" => {
            let mut c = Canvas::new(36, 36);
            let ink = [34, 31, 50];
            c.line((11.0, 26.0), (9.0 + s * 2.0, 35.0), 5.0, ink).line(
                (23.0, 26.0),
                (25.0 - s * 2.0, 35.0),
                5.0,
                ink,
            );
            c.oval(17.0, 18.0, 13.0, 12.0, ink).line((27.0, 16.0), (33.0, 26.0 + k * 2.0), 5.0, ink).line(
                (7.0, 16.0),
                (2.5, 26.0 - k * 2.0),
                5.0,
                ink,
            );
            c.oval(19.0, 13.0, 7.0, 6.0, [214, 212, 230])
                .oval(16.6, 12.4, 1.5, 2.2, ink)
                .oval(22.0, 12.4, 1.5, 2.2, ink);
            c.rect(14, 17, 11, 2, ink);
            c.finish(3.5, true)
        }
        "listener" => {
            let mut c = Canvas::new(48, 52);
            let skin = [52, 46, 66];
            c.line((16.0, 34.0), (12.0 + s * 3.0, 51.0), 4.0, skin).line(
                (28.0, 34.0),
                (32.0 - s * 3.0, 51.0),
                4.0,
                skin,
            );
            c.oval(22.0, 28.0, 11.0, 13.0, skin);
            c.line((30.0, 24.0), (42.0, 38.0 + k * 2.0), 3.4, skin).line(
                (42.0, 38.0 + k * 2.0),
                (45.0, 46.0),
                2.2,
                BONE,
            );
            c.line((13.0, 24.0), (5.0, 40.0 - k * 2.0), 3.4, skin).line(
                (5.0, 40.0 - k * 2.0),
                (3.0, 47.0),
                2.2,
                BONE,
            );
            // Enormous ears, no eyes.
            c.poly(&[(16.0, 14.0), (1.0, 1.0), (6.0, 18.0), (17.0, 20.0)], [98, 70, 90])
                .poly(&[(30.0, 14.0), (46.0, 1.0), (41.0, 18.0), (29.0, 20.0)], [98, 70, 90]);
            c.poly(&[(15.0, 15.0), (5.0, 6.0), (9.0, 17.0)], [170, 96, 110])
                .poly(&[(31.0, 15.0), (42.0, 6.0), (38.0, 17.0)], [170, 96, 110]);
            c.oval(23.0, 14.0, 8.4, 7.6, [72, 62, 88]);
            c.oval(24.0, 18.0, 5.0, 1.4, [24, 16, 30]);
            for i in 0..5 {
                c.rect(20 + i * 2, 17, 1, 2, BONE);
            }
            c.finish(3.5, true)
        }
        "mother_root" => {
            let mut c = Canvas::new(64, 48);
            let bark = [112, 78, 56];
            for i in 0..6 {
                let x = 10.0 + i as f32 * 9.0;
                c.line((32.0, 26.0), (x + (ph + i as f32).sin() * 2.0, 47.0), 4.0, bark);
            }
            c.oval(32.0, 24.0, 22.0, 15.0, bark).oval(32.0, 20.0, 15.0, 11.0, [132, 94, 66]);
            for i in 0..5 {
                let x = 14.0 + i as f32 * 8.0;
                c.oval(x, 10.0 + (i % 2) as f32 * 3.0 + s, 6.0, 4.6, [88, 138, 74]);
            }
            c.poly(&[(20.0, 27.0), (46.0, 27.0), (42.0, 36.0), (24.0, 36.0)], [44, 24, 34]);
            for i in 0..5 {
                let x = 22.0 + i as f32 * 5.0;
                c.poly(&[(x, 27.0), (x + 4.0, 27.0), (x + 2.0, 32.0)], BONE);
            }
            c.lit(255).oval(25.0, 20.0, 2.6, 2.8, [255, 176, 70]).oval(39.0, 20.0, 2.6, 2.8, [255, 176, 70]);
            c.finish(4.0, true)
        }
        "chimeking" => {
            let mut c = Canvas::new(64, 56);
            let shell = [84, 92, 156];
            for i in 0..4 {
                let x = 14.0 + i as f32 * 11.0;
                c.line(
                    (x, 38.0),
                    (x - 5.0 + if i % 2 == 0 { s } else { -s } * 3.0, 55.0),
                    4.4,
                    [62, 64, 110],
                );
            }
            c.oval(30.0, 34.0, 25.0, 13.0, shell).oval(54.0, 36.0, 8.0, 7.0, [70, 74, 126]);
            c.lit(120);
            for i in 0..7 {
                let x = 9.0 + i as f32 * 7.0;
                let top = [12.0, 6.0, 14.0, 1.0, 10.0, 4.0, 14.0][i as usize];
                c.poly(
                    &[(x - 4.0, 28.0), (x - 2.0, top + 5.0), (x, top), (x + 3.0, top + 6.0), (x + 4.0, 28.0)],
                    mix([140, 160, 255], [255, 170, 240], i as f32 / 7.0),
                );
            }
            c.lit(0).poly(&[(58.0, 38.0), (64.0, 34.0), (63.0, 44.0)], BONE).lit(255).oval(
                56.0,
                34.0,
                2.0,
                2.2,
                [190, 255, 250],
            );
            c.finish(3.5, true)
        }
        "cantor_drowned" => {
            let mut c = Canvas::new(48, 56);
            let robe = [50, 112, 130];
            c.poly(
                &[
                    (16.0, 18.0),
                    (32.0, 18.0),
                    (42.0 + s * 2.0, 46.0),
                    (34.0, 55.0),
                    (26.0 + s * 2.0, 47.0),
                    (18.0, 55.0),
                    (6.0 + s * 2.0, 46.0),
                ],
                robe,
            );
            c.line((32.0, 22.0), (44.0, 14.0 + k * 2.0), 4.0, robe).line(
                (16.0, 22.0),
                (4.0, 14.0 - k * 2.0),
                4.0,
                robe,
            );
            c.oval(24.0, 13.0, 9.0, 10.0, [68, 132, 150]).oval(24.0, 14.0, 6.0, 7.4, [206, 236, 232]);
            c.poly(
                &[(13.0, 6.0), (16.0, 0.0), (20.0, 4.0), (24.0, 0.0), (28.0, 4.0), (32.0, 0.0), (35.0, 6.0)],
                GOLD,
            );
            c.oval(24.0, 18.4, 2.4, 3.0, [16, 36, 56])
                .lit(255)
                .oval(21.4, 12.6, 1.5, 1.8, [160, 255, 250])
                .oval(26.6, 12.6, 1.5, 1.8, [160, 255, 250]);
            c.lit(160).oval(24.0, 30.0, 3.4, 4.4, [150, 240, 236]);
            c.finish(3.5, true)
        }
        "cinderstag" => {
            let mut c = Canvas::new(68, 64);
            let hide = [76, 42, 48];
            for (i, x) in [16.0, 22.0, 42.0, 48.0].iter().enumerate() {
                let d = if i % 2 == 0 { s } else { -s } * 5.0;
                c.line((*x, 40.0), (x + d, 62.0), 4.0, [52, 30, 40]);
            }
            c.oval(32.0, 34.0, 22.0, 11.0, hide).line((48.0, 32.0), (56.0, 20.0), 9.0, hide).oval(
                59.0,
                18.0,
                7.0,
                5.0,
                [92, 52, 54],
            );
            c.lit(240);
            for sgn in [0.0, 5.0] {
                c.line((55.0 + sgn, 14.0), (50.0 + sgn, 2.0), 2.0, [255, 150, 60]).line(
                    (52.0 + sgn, 8.0),
                    (45.0 + sgn, 5.0),
                    1.6,
                    [255, 170, 80],
                );
                c.line((54.0 + sgn, 11.0), (61.0 + sgn, 4.0), 1.6, [255, 170, 80]);
            }
            for i in 0..6 {
                let x = 14.0 + i as f32 * 6.0;
                c.poly(
                    &[(x - 3.0, 26.0), (x - 3.0 - s * 2.0, 14.0 + (i % 2) as f32 * 4.0), (x + 3.0, 25.0)],
                    [255, 130, 46],
                );
            }
            c.oval(61.0, 17.0, 1.8, 1.8, [255, 246, 190]);
            c.finish(3.5, true)
        }
        "silence" => {
            let mut c = Canvas::new(80, 76);
            let ink = [22, 20, 32];
            for i in 0..8 {
                let x = 12.0 + i as f32 * 8.0;
                c.line((40.0, 40.0), (x + (ph + i as f32 * 0.9).sin() * 4.0, 74.0), 5.0, ink);
            }
            c.oval(40.0, 34.0, 28.0, 28.0, ink).oval(40.0, 32.0, 17.0, 20.0, [228, 226, 240]);
            c.oval(33.0, 28.0, 4.0, 6.4, ink).oval(47.0, 28.0, 4.0, 6.4, ink);
            c.rect(30, 43, 20, 2, ink);
            for i in 0..5 {
                c.rect(31 + i * 4, 40, 1, 8, ink);
            }
            c.lit(255).oval(33.0, 28.0 + k, 1.2, 1.6, [255, 255, 255]).oval(
                47.0,
                28.0 + k,
                1.2,
                1.6,
                [255, 255, 255],
            );
            c.finish(6.0, true)
        }
        _ => {
            let mut c = Canvas::new(16, 16);
            c.oval(8.0, 8.0, 6.0, 6.0, [200, 100, 200]);
            c.finish(2.0, true)
        }
    }
}

/// Foliage clump; larger than its tile so neighbours melt together. Climate picks the season.
pub fn leaves(v: i32, climate: u8) -> Canvas {
    let tones: [Rgb; 3] = match climate {
        1 => [[214, 226, 242], [150, 178, 176], [236, 242, 252]],
        2 => [[226, 140, 56], [196, 92, 50], [244, 184, 84]],
        _ => [[84, 148, 72], [58, 118, 74], [126, 178, 86]],
    };
    let mut c = Canvas::new(30, 30);
    let h = |k: i32| hash2(v * 31 + k, 5 + climate as i32);
    c.oval(15.0, 15.0, 11.0, 10.5, tones[1]);
    for k in 0..8 {
        let a = k as f32 * 0.785 + (h(k) % 60) as f32 * 0.01;
        let r = 5.0 + (h(k + 20) % 40) as f32 / 10.0;
        c.oval(15.0 + a.cos() * r, 15.0 + a.sin() * r, 4.6, 3.8, tones[if k % 3 == 0 { 1 } else { 0 }]);
    }
    for k in 0..4 {
        let (x, y) = (9.0 + (h(k + 40) % 12) as f32, 7.0 + (h(k + 50) % 9) as f32);
        c.oval(x, y, 3.2, 2.2, tones[2]);
    }
    let mut c = c.finish(2.2, false);
    for z in &mut c.z {
        *z *= 0.6;
    }
    for y in 0..30 {
        for x in 0..30 {
            let d = (x - 15) * (x - 15) + (y - 15) * (y - 15);
            if d > 90 && hash2(x + v * 7, y).is_multiple_of(3) {
                c.erase(x, y);
            }
        }
    }
    c
}
