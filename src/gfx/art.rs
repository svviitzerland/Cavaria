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
        "wood" => [200, 160, 108],
        _ => WOOD,
    }
}

/// Objects that live in the tile grid. Canvas is drawn centred on the tile, bottom aligned.
pub fn object(t: TileId, v: i32) -> Option<Canvas> {
    use tile::{
        BANNER, BARLEY, BED, BERRYBUSH, BONES, CAGE, CHEST, CHIME, CRYSTAL, DECOY, DOOR, DOOR_OPEN,
        ECHOSTONE, EMBERBLOOM, FLOWER, FORGE, GLOWCAP, GRAVE, HEARTH, KITCHEN, LANTERN, LEAVES, LOOM,
        MUSHROOM, PLATFORM, ROOTS, ROPE, SAPLING, SEAL_SHRINE, SPIKE, TABLE, TALLGRASS, THORNS, TORCH, TRUNK,
        URN, WAYSTONE, WORKBENCH,
    };
    let col = tile_def(t).color;
    let h = |k: i32| hash2(v * 13 + k, i32::from(t));
    let c = match t {
        TRUNK => {
            let mut c = Canvas::new(16, 16);
            c.rect(4, 0, 8, 16, col);
            for y in 0..16 {
                let d = i32::from(hash2(v, y / 3).is_multiple_of(3));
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
        SEAL_SHRINE => {
            // A gate of old stone, and in it the seal: a round stone with a lock that glows.
            let mut c = Canvas::new(48, 60);
            c.rect(3, 4, 4, 56, [98, 84, 96]).rect(41, 4, 4, 56, [98, 84, 96]).rect(
                1,
                2,
                46,
                5,
                [116, 98, 106],
            );
            c.rect(12, 50, 24, 4, [116, 98, 106]).rect(10, 54, 28, 6, [98, 84, 96]);
            c.lit(26);
            c.oval(24.0, 31.0, 13.0, 14.0, [150, 118, 92]).oval(24.0, 31.0, 10.5, 11.5, [196, 150, 82]);
            c.rect(13, 30, 22, 2, [226, 182, 104]).rect(23, 20, 2, 22, [226, 182, 104]);
            c.lit(200).oval(24.0, 31.0, 3.4, 3.4, [255, 226, 150]).lit(0).rect(23, 33, 2, 4, [90, 64, 52]);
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
        _ => {
            let far = || super::far_art::object(t, v);
            return super::works_art::object(t, v).or_else(|| furniture(t, v)).or_else(far);
        }
    };
    Some(c)
}

/// The 0.2 furniture and plants. Canvas is drawn centred on the tile, bottom aligned.
fn furniture(t: TileId, v: i32) -> Option<Canvas> {
    use tile::{
        BARREL, BOOKCASE, CACTUS, CAMPFIRE, CHAIR, CLOCK, LADDER, LAMPPOST, PAINTING, PAPERLAMP, RUG, SHELF,
        STATUE, STORECHEST, STUMP, TROPHY, TURRET, VASE,
    };
    let col = tile_def(t).color;
    let h = |k: i32| hash2(v * 13 + k, i32::from(t));
    let c = match t {
        STUMP => {
            if v > 0 {
                return None;
            }
            let mut c = Canvas::new(18, 12);
            c.poly(&[(1.0, 12.0), (3.0, 9.0), (3.6, 4.0), (14.4, 4.0), (15.0, 9.0), (17.0, 12.0)], col);
            c.oval(9.0, 4.0, 5.4, 2.4, [196, 152, 104]);
            let mut c = c.finish(1.4, true);
            c.oval(9.0, 4.0, 3.4, 1.4, [176, 132, 88]).oval(9.0, 4.0, 1.6, 0.7, [150, 108, 70]);
            for (x, y) in [(5, 7), (12, 8), (8, 9), (10, 6)] {
                c.px(x, y, mix(col, [40, 26, 40], 0.45));
            }
            c
        }
        LADDER => {
            if v > 0 {
                return None;
            }
            let mut c = Canvas::new(16, 16);
            c.rect(2, 0, 2, 16, col).rect(12, 0, 2, 16, col);
            for y in [3, 11] {
                c.rect(4, y, 8, 2, mix(col, [70, 50, 40], 0.2));
            }
            return Some(flat_sides(c));
        }
        BARREL => {
            if v > 1 {
                return None;
            }
            let mut c = Canvas::new(14, 16);
            c.poly(&[(2.0, 1.0), (12.0, 1.0), (13.6, 8.0), (12.0, 16.0), (2.0, 16.0), (0.4, 8.0)], col);
            for y in [3, 12] {
                c.rect(0, y, 14, 1, METAL);
            }
            c.oval(7.0, 1.6, 5.0, 1.2, mix(col, [255, 240, 210], 0.2));
            let mut c = c.finish(1.4, true);
            for x in [4, 7, 10] {
                c.line((x as f32 + 0.5, 4.0), (x as f32 + 0.5, 11.0), 0.5, mix(col, [40, 26, 40], 0.4));
            }
            if v == 1 {
                c.rect(5, 6, 4, 4, [214, 206, 180]).rect(6, 7, 2, 2, [176, 62, 74]);
            }
            c
        }
        STORECHEST => {
            if v > 0 {
                return None;
            }
            // Plain boards and iron bands: a working chest, not a treasure.
            let mut c = Canvas::new(22, 16);
            c.rect(1, 5, 20, 11, col).rect(1, 2, 20, 4, mix(col, [255, 240, 210], 0.15));
            c.rect(1, 5, 20, 1, DARKWOOD).rect(4, 2, 2, 14, METAL).rect(16, 2, 2, 14, METAL);
            c.rect(10, 6, 2, 3, METAL);
            let mut c = c.finish(1.4, true);
            for y in [9, 12] {
                c.line((2.0, y as f32 + 0.5), (20.0, y as f32 + 0.5), 0.4, mix(col, [40, 26, 40], 0.35));
            }
            c
        }
        CHAIR => {
            if v > 0 {
                return None;
            }
            let mut c = Canvas::new(16, 16);
            c.rect(3, 1, 2, 15, col).rect(11, 9, 2, 7, mix(col, [40, 30, 40], 0.2));
            c.rect(3, 8, 11, 2, mix(col, [255, 240, 210], 0.15)).rect(3, 3, 2, 2, DARKWOOD);
            c.rect(5, 6, 8, 2, CLOTH);
            c.finish(1.0, true)
        }
        SHELF => {
            if v > 1 {
                return None;
            }
            let mut c = Canvas::new(16, 16);
            c.poly(&[(2.0, 10.0), (5.0, 10.0), (2.0, 14.0)], DARKWOOD)
                .poly(&[(11.0, 10.0), (14.0, 10.0), (14.0, 14.0)], DARKWOOD);
            c.rect(0, 8, 16, 2, col);
            if v == 0 {
                c.rect(1, 3, 2, 5, [84, 122, 178]).rect(3, 2, 2, 6, CLOTH).rect(5, 4, 2, 4, [112, 150, 86]);
                c.oval(11.0, 6.0, 2.6, 2.2, [196, 140, 100]).rect(10, 2, 2, 2, [196, 140, 100]);
            } else {
                c.oval(4.0, 6.0, 2.4, 2.2, [220, 214, 204]).rect(8, 4, 3, 4, [120, 160, 180]);
                c.oval(13.0, 6.4, 2.0, 1.8, [222, 60, 96]);
            }
            c.finish(1.0, true)
        }
        RUG => {
            if v > 2 {
                return None;
            }
            let tint = [col, [70, 108, 160], [150, 120, 70]][v as usize];
            let mut c = Canvas::new(16, 3);
            c.rect(0, 0, 16, 3, tint);
            for x in (1..16).step_by(4) {
                c.px(x, 1, mix(tint, GOLD, 0.7));
                c.px(x + 1, 1, mix(tint, [255, 240, 220], 0.3));
            }
            for x in 0..16 {
                if x % 4 == 0 {
                    c.px(x, 0, mix(tint, [255, 240, 220], 0.4));
                }
            }
            return Some(c);
        }
        LAMPPOST => {
            if v > 0 {
                return None;
            }
            let mut c = Canvas::new(16, 34);
            c.rect(7, 10, 2, 22, [70, 66, 84]).rect(5, 31, 6, 3, [84, 80, 100]).rect(
                4,
                5,
                8,
                2,
                [84, 80, 100],
            );
            c.poly(&[(5.0, 5.0), (8.0, 1.0), (11.0, 5.0)], [70, 66, 84]).rect(6, 13, 4, 1, [84, 80, 100]);
            c.rect(5, 10, 6, 1, [84, 80, 100]);
            c.lit(250).rect(5, 6, 6, 4, [255, 214, 140]);
            c.finish(1.0, true)
        }
        STATUE => {
            if v > 0 {
                return None;
            }
            // A stone miner on a plinth, pick on the shoulder, lamp on the cap.
            let s = [150, 150, 170];
            let mut c = Canvas::new(20, 30);
            c.rect(2, 25, 16, 5, [118, 118, 138]).rect(3, 23, 14, 2, [134, 134, 154]);
            c.rect(6, 16, 3, 7, s).rect(11, 16, 3, 7, s);
            c.poly(&[(5.0, 8.0), (15.0, 8.0), (16.0, 17.0), (4.0, 17.0)], s);
            c.oval(10.0, 5.6, 3.6, 3.4, mix(s, [255, 255, 255], 0.1));
            c.poly(&[(5.6, 4.6), (10.0, 0.8), (14.4, 4.6)], mix(s, [80, 80, 100], 0.2)).rect(5, 4, 10, 1, s);
            c.oval(10.0, 2.6, 1.2, 1.2, [200, 200, 214]);
            c.line((15.0, 10.0), (6.0, 2.0), 1.4, mix(s, [60, 60, 80], 0.2));
            c.poly(&[(3.0, 4.0), (6.0, 0.6), (8.4, 2.2)], mix(s, [60, 60, 80], 0.1));
            c.finish(1.6, true)
        }
        TURRET => {
            let f = v % 2;
            if v > 1 {
                return None;
            }
            // A crossbow on a post, a bolt ready in the groove.
            let mut c = Canvas::new(22, 22);
            c.rect(9, 10, 4, 12, col).rect(6, 19, 10, 3, DARKWOOD).rect(7, 9, 8, 2, DARKWOOD);
            c.rect(3, 6, 16, 3, WOOD);
            c.line((15.0, 0.8), (17.0, 7.0), 1.6, METAL).line((17.0, 8.0), (15.0, 14.0), 1.6, METAL);
            let mut c = c.finish(1.2, true);
            c.line((15.0, 1.0), (4.0 + f as f32 * 2.0, 7.4), 0.6, [230, 226, 214]);
            c.line((4.0 + f as f32 * 2.0, 7.4), (15.0, 13.8), 0.6, [230, 226, 214]);
            if f == 0 {
                c.line((5.0, 6.6), (21.0, 6.6), 0.9, [200, 196, 210]);
            }
            c
        }
        CACTUS => {
            if v > 3 {
                return None;
            }
            // Column segments: flat ends so stacked tiles join, ribs, spines, and an arm on some.
            let green = col;
            let mut arm = Canvas::new(16, 16);
            if v >= 2 {
                let (x0, x1) = if v == 2 { (8.0, 2.2) } else { (8.0, 13.8) };
                arm.line((x0, 10.0), (x1, 10.0), 3.0, green).line((x1, 10.0), (x1, 4.0), 3.0, green);
            }
            let mut c = arm.finish(1.2, true);
            let mut trunk = Canvas::new(16, 16);
            for y in 0..16 {
                for x in 4..12 {
                    let rib = x == 6 || x == 9;
                    trunk.px(x, y, if rib { mix(green, [30, 50, 40], 0.3) } else { green });
                }
            }
            let trunk = flat_sides(trunk);
            for (i, p) in trunk.rgba.iter().enumerate() {
                if p[3] > 0 {
                    c.rgba[i] = *p;
                    c.z[i] = trunk.z[i];
                }
            }
            for k in 0..6 {
                let y = (h(k) % 15) as i32;
                let x = [4, 7, 10][(h(k + 9) % 3) as usize] + (k % 2);
                c.px(x, y, [236, 230, 190]);
            }
            return Some(c);
        }
        CAMPFIRE => {
            let mut c = Canvas::new(22, 16);
            for k in 0..5 {
                c.oval(3.0 + k as f32 * 4.0, 14.4, 2.6, 2.0, [124, 118, 136]);
            }
            c.line((4.0, 13.0), (17.0, 9.6), 2.6, DARKWOOD).line((18.0, 13.0), (5.0, 9.6), 2.6, WOOD);
            let mut c = c.finish(1.6, true);
            let f = (v % 4) as f32 * 1.571;
            c.lit(255);
            c.oval(11.0, 10.0, 5.2, 3.4, [255, 112, 40]);
            c.oval(11.0 + f.sin() * 0.8, 6.6, 3.4, 5.0, [255, 150, 54]);
            c.oval(8.0 + f.cos() * 0.6, 8.4, 1.8, 3.2 + f.sin() * 0.6, [255, 138, 48]);
            c.oval(14.0 - f.cos() * 0.6, 8.4, 1.8, 3.2 - f.sin() * 0.6, [255, 138, 48]);
            c.oval(11.0 - f.sin() * 0.5, 8.0, 2.4, 3.6, FLAME).oval(11.0, 10.0, 1.8, 1.6, [255, 246, 214]);
            c.lit(200).px(9 + (v % 3), 1 + (v % 2), [255, 200, 110]);
            c
        }
        CLOCK => {
            if v > 0 {
                return None;
            }
            let mut c = Canvas::new(14, 30);
            c.rect(2, 4, 10, 26, col).poly(&[(1.0, 5.0), (7.0, 0.5), (13.0, 5.0)], DARKWOOD);
            c.rect(1, 27, 12, 3, DARKWOOD).oval(7.0, 8.5, 3.8, 3.8, GOLD).oval(
                7.0,
                8.5,
                3.0,
                3.0,
                [236, 228, 206],
            );
            c.rect(4, 14, 6, 11, [70, 46, 40]);
            c.line((7.0, 14.0), (8.0, 21.0), 0.8, GOLD).oval(8.0, 22.0, 1.6, 1.6, GOLD);
            let mut c = c.finish(1.2, true);
            c.line((7.0, 8.5), (7.0, 6.4), 0.6, [40, 30, 40]).line((7.0, 8.5), (8.6, 9.2), 0.6, [40, 30, 40]);
            c
        }
        BOOKCASE => {
            if v > 1 {
                return None;
            }
            let mut c = Canvas::new(20, 28);
            c.rect(0, 0, 20, 28, col).rect(2, 2, 16, 24, [70, 46, 40]);
            let books: [Rgb; 6] =
                [CLOTH, [70, 108, 160], [92, 138, 92], [200, 170, 100], [120, 80, 140], [180, 120, 70]];
            for (row, y) in [2, 10, 18].iter().enumerate() {
                let mut x = 2;
                let mut k = row as i32 * 3 + v * 5;
                while x < 18 {
                    let w = 2 + (hash2(k, i32::from(t)) % 2) as i32;
                    let ht = 5 + (hash2(k, 3) % 2) as i32;
                    if !hash2(k, 9 + v).is_multiple_of(7) {
                        c.rect(x, y + 7 - ht, w.min(18 - x), ht, books[(hash2(k, 5) % 6) as usize]);
                    }
                    x += w;
                    k += 1;
                }
                c.rect(1, y + 7, 18, 1, mix(col, [255, 240, 210], 0.15));
            }
            c.finish(1.0, true)
        }
        VASE => {
            if v > 1 {
                return None;
            }
            let mut c = Canvas::new(12, 16);
            c.line((6.0, 8.0), (5.0 + v as f32 * 2.0, 1.0), 0.8, [84, 140, 78]);
            c.lit(30)
                .oval(5.0 + v as f32 * 2.0, 1.6, 1.6, 1.6, [[236, 200, 90], [222, 60, 96]][v as usize])
                .lit(0);
            c.oval(6.0, 12.0, 4.6, 4.0, col).rect(4, 5, 4, 4, col).rect(
                3,
                5,
                6,
                1,
                mix(col, [255, 240, 220], 0.3),
            );
            c.rect(2, 11, 8, 1, [230, 220, 200]);
            c.finish(1.4, true)
        }
        PAINTING => {
            if v > 1 {
                return None;
            }
            let mut c = Canvas::new(16, 14);
            c.rect(0, 0, 16, 14, col);
            let mut c = c.finish(1.0, true);
            let sky = if v == 0 { [150, 196, 226] } else { [236, 170, 120] };
            for y in 2..12 {
                for x in 2..14 {
                    let hill = 8.0 - ((x as f32 - 7.0 - v as f32 * 2.0) / 3.6).cos() * 3.0;
                    let p = if y as f32 > hill + 2.0 {
                        [70, 120, 70]
                    } else if y as f32 > hill {
                        [104, 160, 84]
                    } else {
                        sky
                    };
                    c.px(x, y, p);
                }
            }
            c.px(4 + v * 6, 3, [255, 240, 200]);
            c
        }
        TROPHY => {
            if v > 0 {
                return None;
            }
            // The Thunderhog's head on a plaque, tusks up.
            let mut c = Canvas::new(16, 16);
            c.poly(&[(2.0, 2.0), (14.0, 2.0), (14.0, 10.0), (8.0, 15.0), (2.0, 10.0)], DARKWOOD);
            c.oval(8.0, 8.0, 4.4, 4.0, [110, 76, 62]).oval(8.0, 10.6, 2.6, 2.0, [150, 104, 90]);
            c.poly(&[(3.6, 5.4), (2.6, 2.0), (5.6, 4.4)], [110, 76, 62])
                .poly(&[(12.4, 5.4), (13.4, 2.0), (10.4, 4.4)], [110, 76, 62]);
            c.line((5.6, 11.0), (3.4, 6.0), 1.4, BONE).line((10.4, 11.0), (12.6, 6.0), 1.4, BONE);
            let mut c = c.finish(1.2, true);
            c.px(6, 7, [255, 200, 110]);
            c.px(10, 7, [255, 200, 110]);
            c.px(7, 11, [50, 30, 40]);
            c.px(9, 11, [50, 30, 40]);
            c
        }
        PAPERLAMP => {
            if v > 1 {
                return None;
            }
            let paper = [[255, 150, 110], [255, 200, 120]][v as usize];
            let mut c = Canvas::new(16, 16);
            c.line((8.0, 0.0), (8.0, 4.0), 0.8, [60, 50, 50]);
            c.rect(5, 3, 6, 2, [60, 50, 56]).rect(5, 13, 6, 2, [60, 50, 56]);
            c.lit(230).oval(8.0, 9.0, 6.0, 4.6, paper);
            let mut c = c.finish(1.2, true);
            for y in [7, 9, 11] {
                c.line((3.0, y as f32 + 0.5), (13.0, y as f32 + 0.5), 0.5, mix(paper, [150, 60, 50], 0.35));
            }
            c.lit(0).line((8.0, 15.0), (8.0, 16.0), 0.8, CLOTH);
            c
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

/// Something this game has no picture for, since only a server of a later version knows it: a
/// small chest of its colour.
pub fn unknown(col: Rgb) -> Canvas {
    let mut c = Canvas::new(16, 16);
    c.rect(2, 4, 12, 12, col).rect(2, 4, 12, 2, mix(col, [255, 246, 220], 0.4));
    c.rect(4, 8, 8, 6, mix(col, [30, 20, 50], 0.35)).rect(7, 9, 2, 2, GOLD).rect(7, 12, 2, 1, GOLD);
    c.finish(2.0, true)
}

/// 16 px inventory icon; tools point up and to the right so they can be swung.
pub fn icon(id: ItemId) -> Canvas {
    if let Some(c) = super::far_art::icon(id).or_else(|| super::works_art::icon(id)) {
        return c;
    }
    let d = item_def(id);
    if id as usize >= item::NAMES.len() && d.tile.is_none() {
        // Of a later version: its colour comes from its name, so that two are told apart.
        let h = d.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
        return unknown([90 + (h % 130) as u8, 90 + (h / 131 % 130) as u8, 90 + (h / 17_161 % 130) as u8]);
    }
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
                if tl as usize >= tile::NAMES.len() {
                    return unknown(tile_def(tl).color);
                }
            }
            c
        }
        ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. } => tool(id, &d.kind, t),
        ItemKind::Rod(_) => rod(id),
        ItemKind::Auger => super::season::auger_icon(),
        ItemKind::Clothes { .. } => super::clothes::icon(id),
        ItemKind::Use(_) => usable(id),
        ItemKind::Blade { .. } => blade(id, t),
        ItemKind::Bow { .. } => bow(id, t),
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
        ItemKind::Garb(_) if matches!(id, item::GARB_MINER | item::GARB_MOTH) => garb(id),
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
        ItemKind::Charm(_) if id >= item::CHARM_DELVER => charm(id),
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
        ItemKind::Throw(_) if id == item::FIREPOT => {
            c.oval(7.5, 10.4, 5.2, 4.6, [150, 66, 50]).rect(5, 4, 5, 3, [176, 84, 60]);
            c.rect(3, 8, 9, 2, [214, 170, 96]).rect(4, 4, 7, 1, [200, 160, 110]);
            let mut c = c.finish(2.0, true);
            c.lit(255).oval(7.5, 2.6, 2.6, 2.6, [255, 120, 44]).oval(7.8, 1.8, 1.3, 1.8, FLAME);
            c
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

/// Maps points given along a tool's shaft (u from the grip end, v across it, positive to the lower
/// right) onto the icon, for a shaft that runs from the lower left up to the upper right.
fn along(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let k = std::f32::consts::FRAC_1_SQRT_2;
    pts.iter().map(|(u, v)| (2.5 + (u + v) * k, 13.5 + (v - u) * k)).collect()
}
fn at(u: f32, v: f32) -> (f32, f32) {
    along(&[(u, v)])[0]
}

/// Picks, axes and shovels: the head's shape names the tool, its colour names the tier.
fn tool(id: ItemId, kind: &ItemKind, t: Rgb) -> Canvas {
    let mut c = Canvas::new(16, 16);
    match kind {
        ItemKind::Axe { .. } => {
            c.line(at(0.0, 0.0), at(13.0, 0.0), 1.9, WOOD);
            c.poly(&along(&[(9.0, -1.8), (12.4, -1.8), (12.4, 0.0), (9.0, 0.0)]), mix(t, [40, 30, 50], 0.3));
            c.poly(
                &along(&[
                    (9.4, 0.4),
                    (12.2, 0.4),
                    (13.8, 3.0),
                    (13.6, 5.6),
                    (11.0, 5.0),
                    (8.2, 5.6),
                    (7.6, 3.0),
                ]),
                t,
            );
        }
        ItemKind::Shovel { .. } => {
            c.line(at(0.6, 0.0), at(9.0, 0.0), 1.8, WOOD);
            c.line(at(0.6, -2.2), at(0.6, 2.2), 1.7, DARKWOOD);
            c.line(at(6.8, 0.0), at(8.8, 0.0), 2.4, mix(t, [40, 30, 50], 0.35));
            c.poly(
                &along(&[
                    (8.4, -1.4),
                    (9.2, -3.0),
                    (13.2, -3.0),
                    (15.6, 0.0),
                    (13.2, 3.0),
                    (9.2, 3.0),
                    (8.4, 1.4),
                ]),
                t,
            );
        }
        _ if id == item::MAW_PICK => {
            // A jawbone on a stick, teeth outward.
            c.line((3.0, 13.5), (11.0, 5.0), 1.9, DARKWOOD);
            let jaw = [150, 74, 70];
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
                jaw,
            );
            for (x, y, dx, dy) in
                [(5.4, 2.6, -1.6, -2.2), (8.6, 1.4, 0.0, -1.6), (12.0, 2.6, 2.0, -1.4), (14.0, 6.0, 2.0, 0.4)]
            {
                c.poly(&[(x - 1.0, y + 0.6), (x + dx, y + dy), (x + 1.0, y + 0.4)], BONE);
            }
            c.poly(&[(12.0, 10.4), (13.6, 13.8), (13.4, 9.8)], BONE)
                .poly(&[(4.6, 3.0), (2.0, 3.4), (4.4, 4.6)], BONE);
        }
        _ => {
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
        }
    }
    if matches!(item_def(id).name.rsplit('_').next(), Some("ember" | "heart")) {
        // Bright tiers glow a little, as their bars do.
        let mut c = c.finish(1.2, true);
        for (g, p) in c.glow.iter_mut().zip(&c.rgba) {
            if p[3] > 0 && p[0] > 200 && (p[1] < 160 || p[2] > 150) {
                *g = 60;
            }
        }
        return c;
    }
    c.finish(1.2, true)
}

/// Fishing rods: a long whippy pole, a reel and a float hanging from the tip.
fn rod(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    let (pole, glow) = match id {
        item::ROD_SILVER => ([190, 222, 240], 0),
        item::ROD_EMBER => ([255, 138, 64], 120),
        _ => ([196, 164, 104], 0),
    };
    c.lit(glow).line((3.0, 13.0), (13.6, 1.6), 1.2, pole).lit(0);
    c.line((1.8, 14.4), (4.6, 11.2), 2.2, [96, 64, 52]);
    c.oval(5.8, 11.6, 1.7, 1.7, METAL);
    let mut c = c.finish(1.0, true);
    c.line((13.8, 2.0), (13.8, 10.0), 0.7, [236, 232, 220]);
    c.oval(13.8, 11.2, 1.6, 1.9, [236, 236, 236]).rect(12, 9, 4, 2, [222, 58, 58]);
    c
}

/// Things you click to use: salvage, maps and the boss lures.
fn usable(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    match id {
        item::CRATE => {
            let wet = [118, 108, 84];
            c.rect(1, 4, 14, 11, wet);
            for y in [6, 9, 12] {
                c.rect(1, y, 14, 1, mix(wet, [40, 40, 40], 0.4));
            }
            c.rect(1, 4, 2, 11, [96, 86, 70]).rect(13, 4, 2, 11, [96, 86, 70]);
            c.line((3.0, 13.5), (13.0, 5.0), 1.4, [96, 86, 70]);
            for (x, y) in [(4.0, 5.0), (6.0, 4.6), (11.6, 13.0), (13.4, 11.6), (2.6, 10.0)] {
                c.oval(x, y, 1.3, 1.1, [206, 206, 196]);
            }
            c.line((10.0, 4.0), (9.0, 1.0), 1.1, [92, 150, 96]).line(
                (11.0, 4.0),
                (12.5, 0.8),
                1.1,
                [78, 132, 86],
            );
            let mut c = c.finish(1.4, true);
            for (x, y) in [(4, 5), (6, 5), (12, 13), (13, 12), (3, 10)] {
                c.px(x, y, [70, 70, 80]);
            }
            return c;
        }
        item::OLD_MAP => {
            let paper = [226, 204, 150];
            c.poly(&[(3.0, 3.5), (13.0, 2.5), (13.0, 12.5), (3.0, 13.5)], paper);
            c.oval(3.0, 8.5, 2.2, 5.6, mix(paper, [180, 140, 90], 0.3));
            c.oval(13.0, 7.5, 2.2, 5.6, mix(paper, [200, 160, 100], 0.2));
            let mut c = c.finish(1.2, true);
            for k in 0..4 {
                c.px(6 + k, 10 - k % 2 - k / 2, [150, 96, 70]);
            }
            c.line((9.6, 4.6), (11.4, 6.4), 0.8, [196, 40, 50]).line(
                (11.4, 4.6),
                (9.6, 6.4),
                0.8,
                [196, 40, 50],
            );
            c.px(5, 6, [120, 140, 90]);
            c.px(6, 5, [120, 140, 90]);
            return c;
        }
        item::LURE_HOG => {
            // A truffle tart: crumbly crust, dark knobbly truffles.
            c.poly(&[(1.5, 9.0), (14.5, 9.0), (12.6, 14.0), (3.4, 14.0)], [210, 156, 86]);
            c.oval(8.0, 9.0, 6.6, 2.6, [120, 80, 58]);
            for (x, y) in [(5.2, 8.2), (8.4, 7.4), (11.0, 8.6), (7.4, 9.6)] {
                c.oval(x, y, 1.8, 1.6, [70, 50, 48]);
            }
            c.oval(9.6, 5.0, 2.6, 2.4, [86, 60, 54]);
            c.line((10.0, 3.0), (12.0, 1.2), 1.0, [100, 160, 80]);
        }
        item::LURE_WOLF => {
            let brass = [204, 164, 92];
            c.line((8.0, 1.0), (8.0, 3.0), 1.6, [150, 40, 50]);
            c.poly(&[(5.0, 4.0), (11.0, 4.0), (12.0, 10.0), (14.0, 13.0), (2.0, 13.0), (4.0, 10.0)], brass);
            c.oval(8.0, 14.0, 1.6, 1.4, [120, 90, 60]);
            let mut c = c.finish(1.6, true);
            for (x, y) in [(5, 9), (6, 10), (6, 11), (5, 12), (10, 6), (11, 7), (11, 11), (9, 12), (10, 12)] {
                c.px(x, y, [170, 30, 44]);
            }
            return c;
        }
        item::LURE_MAW => {
            // A thumping post, with the dull rings it sends into the sand.
            c.rect(6, 2, 4, 13, WOOD).rect(5, 2, 6, 3, DARKWOOD).rect(5, 8, 6, 1, METAL);
            c.poly(&[(6.0, 15.0), (8.0, 16.0), (10.0, 15.0)], WOOD);
            let mut c = c.finish(1.2, true);
            for (x0, y0, d) in [(3.0, 4.0, -1.0), (13.0, 4.0, 1.0)] {
                c.line((x0, y0), (x0 + d, y0 + 2.0), 0.8, [236, 206, 140]);
                c.line((x0 + d, y0 + 4.0), (x0 + d * 2.0, y0 + 6.0), 0.8, [236, 206, 140]);
            }
            return c;
        }
        item::LURE_MOTH => {
            c.rect(3, 6, 10, 9, [232, 220, 196]).rect(2, 13, 12, 2, [200, 170, 120]);
            c.oval(5.0, 9.0, 0.9, 2.0, [246, 238, 220]);
            let mut c = c.finish(1.4, true);
            for k in 0..5 {
                let x = 4 + k * 2;
                c.px(x, 5, [40, 30, 30]);
                c.lit(255).oval(x as f32 + 0.5, 3.4 - (k % 2) as f32, 0.9, 1.4, FLAME);
                c.lit(0);
            }
            return c;
        }
        _ => {}
    }
    c.finish(1.6, true)
}

/// Swords, daggers, spears, hammers and the boss weapons.
fn blade(id: ItemId, t: Rgb) -> Canvas {
    let mut c = Canvas::new(16, 16);
    let grip = |c: &mut Canvas, guard: Rgb| {
        c.line((2.0, 14.0), (4.5, 11.5), 2.0, DARKWOOD).line((3.0, 9.4), (6.6, 13.0), 1.8, guard);
    };
    match id {
        item::CLUB => {
            c.line((3.0, 13.0), (8.0, 8.0), 2.0, DARKWOOD).line((7.5, 8.5), (12.5, 3.5), 4.4, WOOD);
        }
        item::BLADE_STEEL => {
            c.line((2.5, 13.5), (10.0, 6.0), 2.0, WOOD)
                .poly(&[(6.0, 4.0), (10.0, 0.8), (15.2, 6.0), (12.0, 10.0)], t);
        }
        item::DAGGER_FLINT => {
            c.line((3.0, 13.0), (5.6, 10.4), 2.0, DARKWOOD).line(
                (4.0, 9.0),
                (7.0, 12.0),
                1.6,
                [200, 170, 110],
            );
            c.poly(&[(5.6, 9.6), (9.4, 5.2), (11.6, 4.4), (10.8, 6.6), (6.4, 10.4)], t);
        }
        item::SPEAR_FLINT | item::SPEAR_COPPER | item::SPEAR_STEEL => {
            c.line(at(-0.6, 0.0), at(11.0, 0.0), 1.4, WOOD);
            c.line(at(9.8, -1.2), at(9.8, 1.2), 1.2, [200, 170, 110]);
            c.poly(&along(&[(10.2, 0.0), (11.8, -1.8), (15.4, 0.0), (11.8, 1.8)]), t);
        }
        item::HAMMER_COPPER | item::HAMMER_SILVER => {
            c.line(at(0.0, 0.0), at(10.0, 0.0), 1.9, WOOD);
            c.poly(&along(&[(8.6, -4.2), (13.4, -4.2), (13.4, 4.2), (8.6, 4.2)]), t);
            c.poly(
                &along(&[(9.6, -4.2), (10.6, -4.2), (10.6, 4.2), (9.6, 4.2)]),
                mix(t, [255, 246, 220], 0.35),
            );
        }
        item::HOOK_SNUFF => {
            // A long snuffer: a pole ending in a hook and a little cone.
            let iron = [96, 92, 112];
            c.line(at(-0.6, 0.0), at(12.0, 0.0), 1.5, [74, 58, 60]);
            c.line((11.0, 5.0), (12.6, 1.6), 1.4, iron).line((12.6, 1.6), (15.0, 2.6), 1.4, iron);
            c.line((15.0, 2.6), (14.6, 5.0), 1.3, iron);
            c.poly(&[(9.0, 7.0), (12.4, 6.2), (11.2, 10.4)], [200, 160, 96]);
        }
        item::TUSK_MAUL => {
            // A whole tusk with a leather grip: thick and curved at the business end.
            c.line((1.6, 14.4), (5.0, 11.0), 2.4, [110, 70, 52]);
            c.poly(
                &[
                    (4.0, 12.6),
                    (3.6, 10.0),
                    (6.0, 6.0),
                    (10.0, 2.6),
                    (14.6, 1.0),
                    (13.2, 3.4),
                    (12.6, 7.6),
                    (8.4, 11.0),
                ],
                [236, 224, 190],
            );
            c.line((4.0, 10.6), (6.6, 12.6), 1.2, [150, 100, 70]);
        }
        item::FANG_BLADE => {
            grip(&mut c, [120, 150, 190]);
            c.lit(60).poly(
                &[(4.8, 9.8), (8.0, 5.0), (12.4, 1.4), (15.0, 0.8), (12.6, 5.0), (6.4, 11.4)],
                [196, 232, 255],
            );
            c.lit(0);
            let mut c = c.finish(1.2, true);
            c.line((6.4, 9.6), (13.0, 2.4), 0.7, [244, 252, 255]);
            return c;
        }
        item::FALCHION_BRASS => {
            let brass = [214, 172, 86];
            c.line((2.0, 14.0), (4.5, 11.5), 2.0, DARKWOOD).line((2.6, 9.6), (6.4, 13.4), 2.0, brass);
            c.poly(
                &[(4.8, 10.0), (10.4, 3.4), (14.8, 0.8), (14.6, 4.4), (11.8, 8.6), (6.2, 11.6)],
                [226, 214, 196],
            );
            c.line((5.6, 10.0), (11.0, 4.2), 0.8, brass);
        }
        _ => {
            grip(&mut c, GOLD);
            c.poly(&[(4.6, 10.0), (11.6, 2.4), (14.4, 1.6), (13.6, 4.4), (6.0, 11.4)], t);
        }
    }
    c.finish(1.2, true)
}

fn bow(id: ItemId, t: Rgb) -> Canvas {
    let mut c = Canvas::new(16, 16);
    match id {
        item::CROSSBOW => {
            c.line((2.0, 14.0), (11.6, 4.4), 2.4, WOOD);
            c.line((1.6, 14.4), (4.0, 12.0), 3.0, DARKWOOD);
            let mut c = c.finish(1.0, true);
            c.line((6.0, 9.8), (7.4, 11.2), 1.0, [230, 226, 214]).line(
                (6.0, 9.8),
                (4.6, 8.4),
                1.0,
                [230, 226, 214],
            );
            c.line((4.6, 1.4), (14.6, 11.4), 0.8, [230, 226, 214]);
            let mut c2 = Canvas::new(16, 16);
            c2.line((5.0, 2.0), (9.0, 3.4), 1.7, METAL).line((9.0, 3.4), (12.6, 7.0), 1.8, METAL);
            c2.line((12.6, 7.0), (14.0, 11.0), 1.7, METAL).rect(10, 3, 3, 3, DARKWOOD);
            let c2 = c2.finish(1.0, true);
            for (i, p) in c2.rgba.iter().enumerate() {
                if p[3] > 0 {
                    c.rgba[i] = *p;
                    c.z[i] = c2.z[i];
                }
            }
            c.line((10.4, 5.6), (15.0, 1.0), 0.9, [200, 196, 210]);
            return c;
        }
        item::BOW_LARK => {
            let w = [222, 196, 140];
            c.line((1.4, 4.0), (7.0, 1.6), 1.6, w).line((7.0, 1.6), (12.6, 3.0), 1.9, w);
            c.line((12.6, 3.0), (14.2, 8.6), 1.9, w).line((14.2, 8.6), (12.4, 14.6), 1.6, w);
            c.line((11.4, 2.6), (13.8, 5.0), 2.2, [80, 128, 92]);
            let mut c = c.finish(1.0, true);
            c.line((1.6, 4.4), (12.2, 14.2), 0.9, [230, 226, 214]);
            c.poly(&[(1.0, 5.0), (2.4, 4.2), (0.6, 8.0)], [170, 126, 84]);
            return c;
        }
        _ => {}
    }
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

fn garb(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    if id == item::GARB_MOTH {
        // A mantle that spreads like a moth's wings, eye spots on each wing, a gold clasp.
        let dusk = [150, 132, 196];
        c.poly(
            &[
                (6.0, 2.0),
                (10.0, 2.0),
                (15.6, 4.0),
                (14.6, 10.0),
                (11.0, 14.6),
                (8.0, 12.0),
                (5.0, 14.6),
                (1.4, 10.0),
                (0.4, 4.0),
            ],
            dusk,
        );
        c.poly(&[(6.0, 2.0), (10.0, 2.0), (9.0, 12.0), (7.0, 12.0)], mix(dusk, [60, 40, 90], 0.3));
        c.lit(120)
            .oval(3.6, 7.0, 1.7, 1.7, [255, 214, 140])
            .oval(12.4, 7.0, 1.7, 1.7, [255, 214, 140])
            .lit(0);
        c.oval(8.0, 3.0, 1.4, 1.2, GOLD);
        let mut c = c.finish(1.4, true);
        c.px(3, 7, [70, 50, 90]);
        c.px(12, 7, [70, 50, 90]);
        return c;
    }
    let leather = [146, 98, 64];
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
        leather,
    );
    c.poly(&[(6.0, 2.0), (10.0, 2.0), (8.0, 5.0)], [60, 44, 50]);
    c.rect(4, 9, 3, 3, [118, 78, 54]).rect(9, 9, 3, 3, [118, 78, 54]).rect(4, 6, 2, 2, [118, 78, 54]);
    c.rect(4, 12, 8, 2, [226, 160, 70]);
    c.finish(1.8, true)
}

/// The later charms are each a small object of their own.
fn charm(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    match id {
        item::CHARM_DELVER => {
            // A work glove, fingers spread, with a stitched cuff.
            let l = [186, 132, 80];
            c.rect(4, 7, 8, 6, l);
            for (k, top) in [3.0, 1.6, 2.0, 3.6].iter().enumerate() {
                let x = 4.9 + k as f32 * 2.1;
                c.line((x, 8.0), (x, *top), 1.9, l);
            }
            c.line((4.6, 10.6), (1.8, 7.0), 2.0, l);
            c.rect(3, 12, 10, 3, [120, 84, 60]);
            let mut c = c.finish(1.2, true);
            for x in [4, 6, 8, 10] {
                c.px(x, 13, [226, 196, 140]);
            }
            for x in [6, 8, 10] {
                c.line((x as f32, 3.0), (x as f32, 7.0), 0.5, [120, 80, 54]);
            }
            return c;
        }
        item::CHARM_FEATHER => {
            // A soft sole with a little white wing rising from the heel.
            c.poly(
                &[(1.0, 12.0), (4.0, 10.4), (13.0, 10.6), (15.4, 12.6), (14.0, 14.8), (1.6, 14.8)],
                [150, 104, 70],
            );
            c.rect(1, 13, 15, 2, [96, 70, 56]);
            for (k, tip) in [(8.0, 1.6), (11.6, 4.0), (13.6, 7.6)].iter().enumerate() {
                c.line((2.6 + k as f32, 10.0), *tip, 2.2 - k as f32 * 0.3, [236, 236, 246]);
            }
        }
        item::CHARM_BRAMBLE => {
            c.oval(8.0, 8.0, 6.4, 6.4, GOLD).oval(8.0, 8.0, 4.2, 4.2, [70, 110, 70]);
            for k in 0..6 {
                let a = k as f32 * 1.047;
                let (x, y) = (8.0 + a.cos() * 6.6, 8.0 + a.sin() * 6.6);
                c.poly(
                    &[
                        (x - a.sin(), y + a.cos()),
                        (8.0 + a.cos() * 8.4, 8.0 + a.sin() * 8.4),
                        (x + a.sin(), y - a.cos()),
                    ],
                    [96, 140, 80],
                );
            }
            c.oval(8.0, 8.0, 2.0, 2.0, [210, 40, 64]);
        }
        item::CHARM_REED => {
            c.line((8.0, 0.6), (8.0, 4.0), 1.0, [60, 50, 50]);
            c.oval(8.0, 8.0, 4.4, 5.2, [236, 232, 224]);
            c.poly(&[(3.6, 7.0), (12.4, 7.0), (11.0, 4.0), (8.0, 2.8), (5.0, 4.0)], [222, 54, 54]);
            c.rect(3, 7, 10, 1, [40, 40, 50]);
            c.line((8.0, 13.0), (8.0, 15.6), 1.0, [60, 50, 50]);
        }
        item::CHARM_PLAIT => {
            let (a, b) = ([226, 196, 130], [170, 120, 80]);
            for k in 0..6 {
                let y = 1.6 + k as f32 * 2.2;
                let tone = if k % 2 == 0 { a } else { b };
                c.line((5.4, y), (10.4, y + 2.0), 2.0, tone);
            }
            c.line((10.4, 13.4), (12.6, 15.0), 1.2, b).line((5.4, 13.6), (3.6, 15.2), 1.2, a);
        }
        _ => {
            // The lark's feather: a speckled quill, down from bottom left to top right.
            let f = [170, 140, 110];
            c.poly(&[(3.0, 13.0), (6.0, 7.0), (11.0, 2.0), (14.6, 1.0), (13.0, 5.0), (8.0, 11.0)], f);
            let mut c = c.finish(1.2, true);
            c.line((2.0, 14.6), (13.0, 2.6), 0.6, [240, 230, 210]);
            for (x, y) in [(7, 9), (10, 5), (11, 7), (8, 6), (12, 3)] {
                c.px(x, y, [90, 70, 60]);
            }
            return c;
        }
    }
    c.finish(1.2, true)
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
        item::CACTUS_FRUIT => {
            c.oval(8.0, 9.4, 4.8, 5.4, [214, 70, 110]).oval(8.0, 3.6, 3.0, 1.4, [96, 150, 84]);
            let mut c = c.finish(1.8, true);
            for (x, y) in [(6, 7), (10, 8), (7, 11), (10, 12), (5, 10), (8, 9)] {
                c.px(x, y, [255, 214, 170]);
            }
            return c;
        }
        item::JAM => {
            c.rect(3, 5, 10, 10, [180, 36, 70]).rect(2, 2, 12, 4, [236, 226, 206]);
            c.rect(2, 5, 12, 1, [190, 60, 60]).oval(6.0, 9.0, 1.2, 2.6, [236, 120, 150]);
            c.rect(5, 10, 6, 3, [236, 214, 160]);
        }
        item::MEAT_PIE => {
            c.poly(&[(1.5, 10.0), (14.5, 10.0), (12.6, 14.6), (3.4, 14.6)], [186, 124, 66]);
            c.oval(8.0, 9.0, 6.6, 4.6, [222, 164, 88]);
            let mut c = c.finish(1.8, true);
            for k in 0..3 {
                let x = 5.0 + k as f32 * 3.0;
                c.line((x, 7.0), (x + 1.2, 9.0), 0.8, [120, 62, 40]);
            }
            return c;
        }
        item::FISH_SKEWER => {
            c.line((1.5, 14.5), (14.5, 1.5), 1.1, [200, 170, 120]);
            c.oval(7.6, 8.0, 5.2, 3.0, [196, 128, 66]);
            c.poly(&[(12.0, 8.0), (15.4, 5.0), (14.4, 8.0), (15.4, 11.0)], [160, 96, 52]);
            let mut c = c.finish(1.6, true);
            c.px(4, 7, [30, 20, 30]);
            for k in 0..3 {
                c.px(6 + k * 2, 7, [120, 62, 36]);
                c.px(7 + k * 2, 8, [120, 62, 36]);
            }
            c.line((1.5, 14.5), (3.6, 12.4), 1.0, [200, 170, 120]).line(
                (11.6, 4.4),
                (14.5, 1.5),
                1.0,
                [200, 170, 120],
            );
            return c;
        }
        item::TEA => {
            c.poly(&[(2.0, 7.0), (12.0, 7.0), (11.0, 13.0), (3.0, 13.0)], [226, 222, 236]);
            c.oval(13.0, 9.6, 2.2, 2.2, [226, 222, 236]).rect(1, 13, 13, 2, [196, 190, 206]);
            c.lit(170).oval(7.0, 7.4, 4.6, 1.2, [90, 240, 200]).lit(0);
            let mut c = c.finish(1.6, true);
            c.erase(13, 10);
            c.line((5.0, 5.0), (6.0, 1.0), 0.6, [210, 220, 230]).line(
                (8.6, 5.0),
                (8.0, 2.0),
                0.6,
                [210, 220, 230],
            );
            return c;
        }
        item::TONIC_RED | item::TONIC_STONE | item::TONIC_SIGHT | item::TONIC_SWIFT | item::TONIC_MIGHT => {
            return tonic(id);
        }
        item::TROUT
        | item::MUDCAT
        | item::GLOWFIN
        | item::EMBERLING
        | item::TROUT_ROAST
        | item::SMELT
        | item::BURBOT
        | item::RIME_PIKE => return fish(id),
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
            let soup = match id {
                item::SOUP => [104, 176, 196],
                item::CHOWDER => [236, 226, 200],
                _ => [186, 122, 76],
            };
            let bowl = if id == item::CHOWDER { [92, 110, 140] } else { [126, 92, 78] };
            c.poly(&[(1.5, 7.0), (14.5, 7.0), (12.0, 14.0), (4.0, 14.0)], bowl)
                .oval(8.0, 7.0, 6.4, 2.2, soup);
            if id == item::CHOWDER {
                c.oval(5.6, 6.8, 1.4, 0.9, [240, 150, 90]).oval(9.4, 7.2, 1.6, 0.9, [214, 180, 140]);
                c.oval(11.6, 6.6, 1.0, 0.7, [110, 170, 90]);
            } else {
                c.oval(6.0, 6.8, 1.4, 0.9, [240, 220, 180]).oval(10.0, 7.2, 1.2, 0.8, [220, 120, 90]);
            }
        }
    }
    c.finish(1.8, true)
}

/// Tonics: a different bottle for each, so they are told apart by shape as well as colour.
fn tonic(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    let glass = [206, 226, 236];
    let cork = [170, 120, 80];
    match id {
        item::TONIC_RED => {
            c.rect(6, 1, 4, 3, cork).rect(6, 3, 4, 4, glass).oval(8.0, 10.6, 5.2, 4.8, glass);
            c.oval(8.0, 11.4, 4.4, 3.6, [222, 40, 60]);
        }
        item::TONIC_STONE => {
            c.rect(5, 1, 6, 2, cork).rect(3, 3, 10, 12, [150, 140, 128]);
            c.rect(4, 7, 8, 6, [196, 188, 170]).oval(8.0, 10.0, 2.0, 1.6, [110, 104, 100]);
        }
        item::TONIC_SIGHT => {
            c.rect(6, 0, 4, 2, cork).rect(5, 2, 6, 13, glass);
            c.lit(140).rect(6, 6, 4, 8, [170, 120, 255]).lit(0);
        }
        item::TONIC_SWIFT => {
            c.rect(6, 1, 4, 3, cork)
                .poly(&[(6.0, 4.0), (10.0, 4.0), (13.0, 12.0), (8.0, 15.0), (3.0, 12.0)], glass);
            c.poly(&[(4.4, 10.0), (11.6, 10.0), (12.4, 12.2), (8.0, 14.4), (3.6, 12.2)], [130, 230, 150]);
            c.poly(&[(10.6, 6.0), (15.4, 3.6), (13.4, 8.0)], [240, 244, 250]);
        }
        _ => {
            c.oval(12.6, 9.0, 2.6, 3.2, [176, 110, 70]).rect(4, 1, 6, 3, cork);
            c.poly(
                &[(4.0, 4.0), (10.0, 4.0), (13.0, 8.0), (12.0, 15.0), (2.0, 15.0), (1.0, 8.0)],
                [196, 120, 70],
            );
            c.rect(2, 9, 10, 3, [255, 150, 60]);
        }
    }
    let mut c = c.finish(1.4, true);
    if id == item::TONIC_SIGHT {
        for (x, y) in [(7, 8), (8, 11), (6, 12)] {
            c.lit(255);
            c.px(x, y, [255, 240, 180]);
        }
    }
    if id == item::TONIC_STONE {
        c.erase(13, 10);
    }
    c
}

/// Fish face left, like the deepfish.
fn fish(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    let (body, fin, glow): (Rgb, Rgb, u8) = match id {
        item::TROUT => ([150, 160, 110], [120, 130, 96], 0),
        item::MUDCAT => ([120, 96, 70], [96, 76, 60], 0),
        item::GLOWFIN => ([52, 60, 96], [110, 250, 230], 220),
        item::EMBERLING => ([255, 120, 56], [255, 200, 90], 150),
        item::SMELT => ([186, 208, 218], [140, 164, 178], 0),
        item::BURBOT => ([116, 110, 74], [78, 78, 56], 0),
        item::RIME_PIKE => ([130, 166, 164], [176, 112, 98], 0),
        _ => ([190, 120, 62], [150, 90, 50], 0),
    };
    if id == item::TROUT_ROAST {
        c.oval(8.0, 12.6, 7.4, 2.4, [214, 214, 226]);
    }
    let y = if id == item::TROUT_ROAST { 9.0 } else { 8.5 };
    let (len, ht) = match id {
        item::MUDCAT => (6.0, 3.8),
        item::EMBERLING => (4.4, 3.0),
        item::SMELT => (5.2, 1.8),
        item::BURBOT | item::RIME_PIKE => (6.4, 2.6),
        _ => (5.8, 3.0),
    };
    c.lit(glow).poly(&[(10.4, y), (15.4, y - 4.0), (14.4, y), (15.4, y + 4.0)], fin);
    c.poly(&[(5.0, y - 2.0), (9.0, y - 5.0), (10.0, y - 2.0)], fin).lit(if id == item::EMBERLING {
        150
    } else {
        0
    });
    c.oval(7.0, y, len, ht, body);
    if id == item::TROUT {
        c.line((2.0, y + 0.4), (12.0, y + 0.4), 1.0, [226, 140, 150]);
    }
    let mut c = c.finish(1.6, true);
    let e = if id == item::TROUT_ROAST { [60, 40, 30] } else { [20, 16, 30] };
    c.px(3, y as i32 - 1, e);
    match id {
        item::TROUT => {
            for (x, yy) in [(6, 7), (8, 6), (10, 7), (7, 10), (9, 9)] {
                c.px(x, yy, [70, 72, 50]);
            }
        }
        item::MUDCAT => {
            c.line((1.6, 9.6), (0.2, 12.0), 0.6, [60, 46, 40]).line(
                (2.4, 10.0),
                (2.0, 13.0),
                0.6,
                [60, 46, 40],
            );
        }
        item::SMELT => {
            c.line((4.0, 8.0), (11.0, 8.0), 0.6, [240, 248, 250]);
        }
        // One barb under the chin.
        item::BURBOT => {
            c.line((1.8, 10.0), (1.4, 12.4), 0.6, [58, 60, 44]);
            for (x, yy) in [(5, 7), (7, 8), (9, 7), (11, 8)] {
                c.px(x, yy, [70, 70, 48]);
            }
        }
        // Teeth, and bars down the flank.
        item::RIME_PIKE => {
            for x in [1, 3] {
                c.px(x, 10, [244, 248, 246]);
            }
            for x in [6, 8, 10] {
                c.px(x, 8, [72, 100, 104]);
                c.px(x, 9, [72, 100, 104]);
            }
        }
        item::TROUT_ROAST => {
            for k in 0..3 {
                c.px(5 + k * 2, 8, [120, 62, 36]);
                c.px(6 + k * 2, 9, [120, 62, 36]);
            }
            c.lit(0).oval(12.4, 12.4, 1.4, 1.0, [120, 180, 80]);
        }
        _ => {}
    }
    c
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
        item::EMBERGLASS | item::HEARTSTONE | item::QUARTZ | item::AMBER => {
            let col = match id {
                item::EMBERGLASS => [255, 122, 56],
                item::HEARTSTONE => [255, 120, 190],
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
        item::GARNET => {
            // A rough dodecahedron, still with a little rock on it.
            let red = [206, 40, 70];
            c.poly(&[(3.0, 14.0), (2.0, 11.0), (6.0, 10.0), (8.0, 13.0), (6.0, 15.0)], [120, 112, 126]);
            c.lit(50)
                .poly(&[(8.0, 2.0), (13.6, 5.0), (13.6, 10.6), (8.0, 13.6), (3.4, 10.6), (3.4, 5.0)], red);
            c.poly(&[(8.0, 2.0), (13.6, 5.0), (8.0, 7.0), (3.4, 5.0)], mix(red, [255, 210, 220], 0.4));
            c.poly(&[(8.0, 7.0), (13.6, 5.0), (13.6, 10.6), (8.0, 13.6)], mix(red, [60, 0, 30], 0.35));
            return c.finish(1.0, true);
        }
        item::SAPPHIRE => {
            let blue = [60, 110, 236];
            c.poly(&[(9.0, 15.0), (10.0, 11.0), (14.0, 12.0), (14.6, 15.0)], [120, 112, 126]);
            c.lit(60)
                .poly(&[(5.0, 3.0), (11.0, 1.0), (13.0, 4.0), (11.0, 13.0), (5.0, 15.0), (3.0, 12.0)], blue);
            c.poly(&[(5.0, 3.0), (11.0, 1.0), (13.0, 4.0), (7.0, 6.0)], mix(blue, [230, 240, 255], 0.5));
            c.poly(&[(7.0, 6.0), (13.0, 4.0), (11.0, 13.0), (5.0, 15.0)], mix(blue, [20, 20, 80], 0.25));
            return c.finish(1.0, true);
        }
        item::SNUFF_CAP => {
            let iron = [80, 76, 96];
            c.oval(8.0, 13.0, 7.0, 2.0, iron).poly(&[(3.6, 13.0), (8.0, 2.0), (12.4, 13.0)], [100, 96, 116]);
            c.oval(9.4, 1.8, 1.4, 1.4, [180, 150, 90]).rect(4, 10, 8, 1, [150, 60, 60]);
        }
        item::RAG => {
            let cl = [176, 168, 150];
            c.poly(
                &[
                    (2.0, 4.0),
                    (6.0, 3.0),
                    (9.0, 4.6),
                    (14.0, 3.0),
                    (13.0, 8.0),
                    (14.6, 12.0),
                    (11.0, 11.0),
                    (10.0, 14.0),
                    (6.6, 12.0),
                    (3.0, 14.0),
                    (3.6, 9.0),
                ],
                cl,
            );
            c.line((4.0, 7.0), (12.0, 6.0), 0.8, mix(cl, [60, 50, 50], 0.3));
            c.oval(9.0, 9.4, 1.6, 1.2, [120, 110, 100]);
        }
        item::OLD_BOOT => {
            let l = [110, 80, 60];
            c.poly(
                &[(4.0, 2.0), (10.0, 2.0), (10.0, 9.0), (15.0, 11.0), (15.0, 14.6), (2.0, 14.6), (3.0, 8.0)],
                l,
            );
            c.rect(2, 13, 14, 2, [64, 50, 48]).rect(3, 2, 8, 2, mix(l, [255, 240, 220], 0.15));
            let mut c = c.finish(1.6, true);
            c.erase(12, 13);
            c.px(13, 13, [30, 20, 30]);
            c.px(7, 6, [40, 30, 40]);
            c.px(7, 8, [40, 30, 40]);
            c.lit(80).oval(4.0, 1.0, 0.8, 1.0, [150, 200, 240]);
            return c;
        }
        item::TUSK => {
            c.poly(
                &[
                    (2.0, 14.0),
                    (2.0, 9.0),
                    (5.0, 5.0),
                    (10.0, 2.2),
                    (15.0, 1.6),
                    (11.0, 4.6),
                    (7.0, 9.0),
                    (5.6, 14.6),
                ],
                BONE,
            );
            c.rect(1, 12, 5, 3, [176, 150, 110]);
        }
        item::RIME_FANG => {
            c.lit(80).poly(&[(4.0, 2.0), (12.0, 2.0), (11.0, 6.0), (8.6, 15.0), (6.0, 7.0)], [196, 232, 255]);
            c.lit(0).rect(3, 1, 10, 3, [150, 170, 200]);
            let mut c = c.finish(1.2, true);
            c.line((7.0, 5.0), (8.4, 12.0), 0.6, [250, 254, 255]);
            return c;
        }
        item::MAW_TOOTH => {
            // A grinding molar with long roots.
            let t = [232, 214, 170];
            c.poly(
                &[
                    (2.0, 3.0),
                    (4.0, 1.0),
                    (6.0, 2.6),
                    (8.0, 1.0),
                    (10.0, 2.6),
                    (12.0, 1.0),
                    (14.0, 3.0),
                    (13.0, 9.0),
                    (3.0, 9.0),
                ],
                t,
            );
            c.poly(&[(3.0, 8.0), (7.0, 8.0), (5.0, 15.0), (3.6, 14.0)], mix(t, [150, 110, 80], 0.3));
            c.poly(&[(9.0, 8.0), (13.0, 8.0), (12.4, 14.0), (11.0, 15.0)], mix(t, [150, 110, 80], 0.3));
        }
        item::REGENT_SCALE => {
            let bands = [[255, 220, 140], [255, 150, 90], [220, 110, 170], [140, 110, 220]];
            for (k, b) in bands.iter().enumerate() {
                let s = 1.0 - k as f32 * 0.22;
                c.lit(90).poly(
                    &[(8.0, 1.0 + k as f32 * 2.6), (8.0 + 6.0 * s, 9.0), (8.0, 15.0), (8.0 - 6.0 * s, 9.0)],
                    *b,
                );
            }
        }
        item::RESIN => {
            // A drop of tree gum with the light in it.
            c.lit(50).poly(
                &[(8.4, 1.0), (11.4, 6.6), (13.0, 10.6), (11.0, 14.0), (6.4, 14.4), (3.6, 11.4), (5.4, 6.8)],
                [206, 126, 44],
            );
            c.lit(130).oval(6.8, 10.4, 1.4, 2.0, [255, 212, 124]);
        }
        item::KEY_ROOT | item::KEY_VEIN | item::KEY_DEEP | item::KEY_EMBER | item::KEY_HEART => {
            // The metal of its layer, a stone in the grip, and a bit cut for one seal only.
            let (metal, stone, bit): (Rgb, Rgb, &[(f32, f32)]) = match id {
                item::KEY_ROOT => (tier_color("copper"), [150, 206, 110], &[(12.6, 3.4)]),
                item::KEY_VEIN => (tier_color("silver"), [170, 150, 255], &[(12.6, 3.4), (10.4, 2.4)]),
                item::KEY_DEEP => (tier_color("steel"), [220, 240, 240], &[(13.0, 2.4), (10.4, 3.6)]),
                item::KEY_EMBER => {
                    (tier_color("ember"), [90, 40, 60], &[(13.2, 3.4), (11.2, 2.0), (9.4, 3.4)])
                }
                _ => (tier_color("heart"), [255, 240, 250], &[(13.2, 2.4), (11.2, 3.8), (9.2, 2.4)]),
            };
            c.line((5.0, 5.0), (13.6, 13.6), 2.0, metal);
            for (at, long) in bit {
                c.line((*at, *at), (at + long, at - long), 1.6, metal);
            }
            c.oval(4.8, 4.8, 4.2, 4.2, metal).lit(110).oval(4.8, 4.8, 1.9, 1.9, stone);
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

/// Light grey, tinted per person (clothes, hats, hair).
const G: Rgb = [214, 210, 206];
/// Near white, tinted by skin tone.
const SKIN: Rgb = [250, 246, 242];
const LEATHER: Rgb = [112, 76, 56];
const BOOT: Rgb = [84, 58, 48];
const IRON: Rgb = [92, 92, 110];
const TEAL: Rgb = [42, 138, 142];

/// Parts are light grey where they will be tinted per person. `k_` parts dress the Kin, `p_` the Lantern bearer,
/// `g_` and `pg_` are worn garb laid over them.
pub const PARTS: [&str; 70] = [
    "k_sword",
    "k_head",
    "k_head_soot",
    "k_hair",
    "k_beard0",
    "k_beard1",
    "k_beard2",
    "k_hardhat",
    "k_lamp",
    "k_straw",
    "k_helmet",
    "k_knit",
    "k_shirt",
    "k_overalls",
    "k_belt",
    "k_apron",
    "k_hammer",
    "k_brig",
    "k_scarf",
    "k_pack",
    "k_roll",
    "k_basket",
    "k_shield",
    "k_sleeve",
    "k_arm",
    "k_leg",
    "k_boot",
    "g_vest",
    "g_plate",
    "g_mantle",
    "p_head",
    "p_coat",
    "p_coat2",
    "p_pack",
    "p_arm",
    "p_leg",
    "pg_vest",
    "pg_plate",
    "pg_mantle",
    "k_glove",
    "egg",
    "egg_crack",
    "egg_hi",
    "egg_lo",
    "k_shut",
    "k_wide",
    "k_big",
    "k_cross",
    "k_sad",
    "k_pain",
    "k_grin",
    "k_us",
    "k_us_hair",
    "k_us_beard",
    "k_us_lamp",
    "k_us_open",
    "k_us_big",
    "k_us_down",
    "k_us_shut",
    "k_us_glad",
    "k_us_pinch",
    "k_us_brow",
    "k_us_brow_up",
    "k_us_brow_in",
    "k_us_brow_x",
    "k_us_lip",
    "k_us_oh",
    "k_us_jaw",
    "k_us_teeth",
    "k_us_frown",
];

/// The pod a newcomer arrives in: a speckled egg, whole, cracked, or as its two halves.
fn egg(name: &str) -> Canvas {
    let mut c = Canvas::new(16, 16);
    c.oval(8.0, 9.2, 5.4, 6.6, [242, 232, 210]);
    for (x, y, r, col) in [
        (6.0, 6.0, 1.1, [204, 156, 112]),
        (10.4, 9.4, 1.3, [128, 178, 136]),
        (6.4, 12.4, 0.9, [204, 156, 112]),
        (10.0, 4.6, 0.7, [128, 178, 136]),
        (9.0, 13.0, 0.7, [204, 156, 112]),
    ] {
        c.oval(x, y, r, r, col);
    }
    let mut c = c.finish(2.0, true);
    // The zigzag where the shell splits.
    let zig = |x: i32| 9 + if (x / 2) % 2 == 0 { -1 } else { 1 };
    match name {
        "egg_crack" => {
            for x in 4..13 {
                if c.rgba[(zig(x) * 16 + x) as usize][3] > 0 {
                    c.px(x, zig(x), [96, 72, 64]);
                }
            }
        }
        "egg_hi" | "egg_lo" => {
            let top = name == "egg_hi";
            for y in 0..16 {
                for x in 0..16 {
                    if (y < zig(x)) != top {
                        c.erase(x, y);
                    }
                }
            }
        }
        _ => {}
    }
    c
}

/// Clips a hat's crown so it sits on the brow instead of covering the face.
pub(super) fn clip_below(c: &mut Canvas, y0: i32) {
    for y in y0..c.h {
        for x in 0..c.w {
            c.erase(x, y);
        }
    }
}

/// The sword of the film: longer, slimmer and brighter than a blade in a pack is, so that nobody takes it for a tool. Upright
/// like all that is held (`held`), the grip 5 px above the bottom.
fn sword() -> Canvas {
    let mut c = Canvas::new(13, 34);
    c.line((6.5, 32.0), (6.5, 25.0), 2.1, [104, 62, 48]).rect(5, 32, 3, 2, GOLD);
    c.rect(2, 23, 9, 2, GOLD).rect(1, 22, 2, 2, GOLD).rect(10, 22, 2, 2, GOLD);
    c.lit(56).poly(&[(5.0, 23.0), (8.0, 23.0), (8.0, 4.0), (6.5, 0.2), (5.0, 4.0)], [198, 226, 250]);
    let mut c = c.finish(0.6, true);
    // The light runs down the middle of it.
    c.lit(150).rect(6, 3, 1, 19, [255, 255, 255]);
    c
}

/// One of `PARTS`.
pub fn part(name: &str) -> Canvas {
    if name.starts_with("egg") {
        return egg(name);
    }
    if name == "k_sword" {
        return sword();
    }
    let mut c = Canvas::new(16, 16);
    match name {
        // Kin heads are drawn round the centre of a 16 px cell; the face looks right.
        "k_head" | "k_head_soot" => {
            c.oval(8.0, 9.0, 4.6, 4.2, SKIN).oval(12.4, 10.0, 1.7, 1.5, mix(SKIN, [255, 170, 150], 0.25));
            c.oval(5.4, 9.6, 1.1, 1.4, mix(SKIN, [200, 160, 150], 0.3));
            if name == "k_head_soot" {
                c.oval(9.6, 12.0, 1.8, 0.8, [150, 140, 146]).oval(6.2, 7.6, 1.2, 0.7, [160, 150, 156]);
            }
            let mut c = c.finish(2.2, true);
            c.px(10, 8, [34, 22, 40]);
            c.px(10, 9, [34, 22, 40]);
            c.px(9, 7, [120, 90, 90]);
            c.px(10, 7, [120, 90, 90]);
            return c;
        }
        // Laid over a Kin head: eyes shut (a lid and a lash line), or the mouth open wide.
        "k_shut" => {
            c.px(10, 8, SKIN);
            c.px(10, 9, [60, 40, 52]);
            c.px(9, 9, [60, 40, 52]);
            return c;
        }
        "k_wide" => {
            c.px(10, 11, [92, 36, 44]);
            c.px(11, 11, [92, 36, 44]);
            c.px(10, 12, [150, 60, 66]);
            c.px(11, 12, [92, 36, 44]);
            return c;
        }
        // life: big round eyes, brows down, brows up with a small mouth, squeezed shut, and glad.
        "k_big" => {
            for y in 7..=9 {
                c.px(9, y, [250, 248, 240]);
                c.px(10, y, [250, 248, 240]);
                c.px(11, y, [250, 248, 240]);
            }
            c.px(11, 8, [34, 22, 40]);
            c.px(10, 6, [90, 60, 66]);
            c.px(11, 6, [90, 60, 66]);
            return c;
        }
        "k_cross" => {
            c.px(8, 6, [70, 40, 48]);
            c.px(9, 7, [70, 40, 48]);
            c.px(10, 7, [70, 40, 48]);
            c.px(11, 8, [70, 40, 48]);
            c.px(10, 12, [110, 50, 56]);
            c.px(11, 12, [110, 50, 56]);
            return c;
        }
        "k_sad" => {
            c.px(8, 8, [90, 60, 66]);
            c.px(9, 7, [90, 60, 66]);
            c.px(10, 6, [90, 60, 66]);
            c.px(10, 8, SKIN);
            c.px(9, 9, [60, 40, 52]);
            c.px(9, 12, [110, 50, 56]);
            c.px(10, 11, [110, 50, 56]);
            c.px(11, 12, [110, 50, 56]);
            return c;
        }
        "k_pain" => {
            c.px(10, 8, SKIN);
            c.px(10, 9, SKIN);
            c.px(9, 8, [60, 40, 52]);
            c.px(10, 9, [60, 40, 52]);
            c.px(9, 10, [60, 40, 52]);
            c.px(9, 12, [110, 50, 56]);
            c.px(10, 12, [110, 50, 56]);
            c.px(11, 11, [110, 50, 56]);
            return c;
        }
        "k_grin" => {
            c.px(10, 8, [60, 40, 52]);
            c.px(9, 9, [60, 40, 52]);
            c.px(11, 9, [60, 40, 52]);
            c.px(10, 9, SKIN);
            c.px(9, 11, [92, 36, 44]);
            c.px(10, 12, [250, 240, 230]);
            c.px(11, 12, [250, 240, 230]);
            c.px(12, 11, [92, 36, 44]);
            return c;
        }
        // The same head from the front: somebody looks out of the picture, at us. Hats fit both ways.
        "k_us" => {
            let ear = mix(SKIN, [200, 160, 150], 0.3);
            c.oval(3.4, 9.6, 1.1, 1.4, ear).oval(12.6, 9.6, 1.1, 1.4, ear);
            c.oval(8.0, 9.0, 4.7, 4.3, SKIN).oval(8.0, 10.4, 1.6, 1.3, mix(SKIN, [255, 170, 150], 0.35));
            return c.finish(2.2, true);
        }
        "k_us_hair" => {
            // A round head of hair that will not lie flat.
            c.oval(8.0, 6.4, 5.4, 4.2, G);
            clip_below(&mut c, 7);
            c.poly(&[(6.4, 3.4), (7.4, 0.8), (8.8, 3.2)], G).poly(&[(9.4, 3.2), (11.0, 1.6), (11.2, 4.2)], G);
            c.poly(&[(2.8, 6.4), (4.6, 6.4), (4.2, 10.6), (2.8, 10.2)], G);
            c.poly(&[(13.2, 6.4), (11.4, 6.4), (11.8, 10.6), (13.2, 10.2)], G);
        }
        "k_us_beard" => {
            c.poly(&[(3.6, 10.8), (12.4, 10.8), (11.8, 13.6), (8.0, 16.0), (4.2, 13.6)], G);
            let light = mix(G, [255, 255, 255], 0.3);
            c.oval(6.2, 11.7, 2.1, 0.9, light).oval(9.8, 11.7, 2.1, 0.9, light);
        }
        "k_us_lamp" => {
            c.rect(6, 2, 4, 3, IRON);
            let mut c = c.finish(1.0, true);
            c.lit(250).rect(7, 2, 2, 2, [255, 244, 190]).px(7, 3, [255, 230, 150]);
            return c;
        }
        n if n.starts_with("k_us_") => {
            // Two clear eyes, brows that move and a small mouth, a letter a pixel, from column 3 and row 6 on. Read from far
            // away, on a small screen: white, ink, and nothing in between.
            let rows: [&str; 9] = match n {
                "k_us_open" => ["", "", ".www..www.", ".wkw..wkw.", ".wkw..wkw.", "", "", "", ""],
                "k_us_big" => ["", "wwww..wwww", "wwww..wwww", "wwkw..wkww", "wwww..wwww", "", "", "", ""],
                "k_us_down" => ["", "", ".www..www.", ".www..www.", ".wkw..wkw.", "", "", "", ""],
                "k_us_shut" => ["", "", "", "", ".lll..lll.", "", "", "", ""],
                "k_us_glad" => ["", "", "", "..l....l..", ".l.l..l.l.", "", "", "", ""],
                "k_us_pinch" => ["", "", ".l......l.", "..ll..ll..", ".l......l.", "", "", "", ""],
                "k_us_brow" => ["", ".bbb..bbb.", "", "", "", "", "", "", ""],
                "k_us_brow_up" => [".bbb..bbb.", "", "", "", "", "", "", "", ""],
                "k_us_brow_in" => ["..bb..bb..", "bb......bb", "", "", "", "", "", "", ""],
                "k_us_brow_x" => ["bb......bb", ".bbb..bbb.", "", "", "", "", "", "", ""],
                "k_us_lip" => ["", "", "", "", "", "", "....mm....", "", ""],
                "k_us_oh" => ["", "", "", "", "", "", "....mm....", "....mm....", ""],
                "k_us_jaw" => ["", "", "", "", "", "...mmmm...", "...mmmm...", "...mttm...", "....mm...."],
                "k_us_teeth" => ["", "", "", "", "", "..m....m..", "..mwwwwm..", "...mmmm...", ""],
                _ => ["", "", "", "", "", "", "....mm....", "...m..m...", ""],
            };
            for (y, row) in rows.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    let color = match ch {
                        'w' => [252, 250, 244],
                        'k' => [30, 20, 36],
                        'l' => [60, 40, 52],
                        'b' => [150, 138, 134],
                        'm' => [92, 34, 44],
                        't' => [214, 104, 108],
                        _ => continue,
                    };
                    c.px(x as i32 + 3, y as i32 + 6, color);
                }
            }
            return c;
        }
        "k_hair" => {
            c.oval(4.4, 9.2, 2.2, 3.2, G).oval(6.2, 6.6, 3.4, 1.4, G);
        }
        "k_beard0" => {
            c.poly(&[(6.4, 10.4), (13.6, 10.4), (12.6, 14.0), (9.6, 15.8), (7.0, 13.6)], G);
        }
        "k_beard1" => {
            c.oval(11.0, 11.2, 2.8, 1.1, G).oval(10.4, 12.8, 1.8, 1.3, G);
        }
        "k_beard2" => {
            c.poly(&[(6.0, 10.0), (13.8, 10.0), (13.0, 13.0), (10.4, 15.8), (8.2, 15.0), (6.4, 13.0)], G);
            c.oval(12.2, 11.0, 2.0, 1.0, mix(G, [255, 255, 255], 0.3));
        }
        "k_hardhat" => {
            // Dome, ridge and a short peak; the lamp is a separate untinted part.
            c.oval(7.6, 6.6, 5.0, 4.6, G);
            clip_below(&mut c, 6);
            c.line((7.4, 2.6), (8.6, 5.6), 1.2, mix(G, [255, 255, 255], 0.45));
            c.rect(2, 5, 12, 2, mix(G, [90, 80, 90], 0.22)).rect(12, 5, 3, 1, mix(G, [90, 80, 90], 0.22));
        }
        "k_lamp" => {
            c.rect(10, 3, 3, 3, IRON).rect(9, 4, 1, 1, LEATHER);
            let mut c = c.finish(1.0, true);
            c.lit(250).rect(13, 3, 1, 3, [255, 244, 190]).px(12, 4, [255, 230, 150]);
            return c;
        }
        "k_straw" => {
            let straw = [228, 196, 116];
            c.oval(8.0, 6.6, 7.6, 1.6, straw);
            c.poly(&[(4.4, 6.4), (5.0, 2.6), (7.6, 1.6), (10.8, 2.4), (11.6, 6.4)], straw);
            c.rect(4, 4, 8, 2, [184, 70, 58]);
            let mut c = c.finish(1.4, true);
            for k in 0..5 {
                c.px(2 + k * 3, 6 + k % 2, [196, 160, 90]);
            }
            return c;
        }
        "k_helmet" => {
            // A kettle helmet with a broad sloped brim and a red crest.
            c.oval(7.8, 6.6, 4.6, 4.4, METAL);
            clip_below(&mut c, 6);
            c.poly(&[(2.0, 7.2), (14.0, 7.2), (12.4, 5.4), (3.4, 5.4)], mix(METAL, [60, 60, 80], 0.15));
            c.line((6.0, 2.0), (9.6, 2.0), 1.4, [196, 58, 56]);
        }
        "k_knit" => {
            // A soft flat cap with a short peak.
            c.oval(7.4, 6.2, 5.0, 3.6, G);
            clip_below(&mut c, 6);
            c.poly(&[(9.0, 5.0), (14.6, 5.6), (14.0, 6.8), (9.0, 6.8)], mix(G, [60, 50, 70], 0.2));
            c.rect(3, 5, 7, 1, mix(G, [60, 50, 70], 0.12));
        }
        "k_shirt" => {
            c.poly(&[(4.6, 2.0), (11.0, 2.0), (12.4, 10.6), (3.6, 10.6)], G);
            c.poly(&[(8.0, 2.0), (10.4, 2.0), (9.0, 3.6)], mix(G, [80, 70, 90], 0.3));
        }
        "k_overalls" => {
            c.poly(&[(5.6, 5.2), (10.8, 5.2), (11.4, 8.0), (12.6, 11.0), (3.6, 11.0), (4.6, 8.0)], G);
            c.line((5.2, 1.8), (6.0, 5.6), 1.3, G).line((10.6, 1.8), (10.2, 5.6), 1.3, G);
            c.rect(7, 6, 3, 2, mix(G, [60, 50, 80], 0.25));
            let mut c = c.finish(1.6, true);
            c.px(6, 6, [250, 240, 210]);
            c.px(10, 6, [250, 240, 210]);
            return c;
        }
        "k_belt" => {
            c.rect(3, 8, 10, 2, [92, 62, 48]).rect(8, 8, 2, 2, GOLD);
        }
        "k_apron" => {
            let hide = [164, 112, 70];
            c.line((5.6, 1.2), (10.4, 1.2), 1.0, mix(hide, [60, 40, 40], 0.3));
            c.poly(&[(5.0, 3.6), (11.2, 3.6), (12.8, 13.4), (3.6, 13.4)], hide);
            c.rect(6, 7, 5, 3, mix(hide, [70, 40, 40], 0.3));
            c.line((7.0, 7.0), (6.6, 5.4), 0.9, [230, 220, 200]).line(
                (9.4, 7.0),
                (9.8, 5.2),
                0.9,
                [200, 120, 70],
            );
        }
        "k_hammer" => {
            c.line((3.6, 8.6), (3.0, 14.8), 1.3, WOOD).rect(1, 8, 5, 2, METAL).rect(
                1,
                8,
                1,
                2,
                [120, 120, 140],
            );
        }
        "k_brig" => {
            let red = [150, 52, 58];
            c.poly(&[(4.4, 2.4), (11.4, 2.4), (12.2, 9.8), (3.8, 9.8)], red);
            c.rect(3, 8, 10, 2, [80, 56, 46]).rect(8, 8, 2, 2, GOLD);
            let mut c = c.finish(1.6, true);
            for (x, y) in [(5, 4), (8, 4), (11, 4), (6, 6), (9, 6)] {
                c.px(x, y, [236, 210, 150]);
            }
            return c;
        }
        "k_scarf" => {
            c.oval(8.6, 2.4, 3.8, 1.6, G).line((5.4, 2.6), (4.0, 6.2), 1.8, mix(G, [60, 50, 70], 0.15));
        }
        "k_pack" => {
            // Rucksack with a bedroll on top and a pick strapped across it.
            c.line((3.0, 14.6), (11.0, 1.4), 1.3, WOOD);
            c.poly(&[(9.0, 0.6), (12.6, 1.8), (14.6, 4.8), (12.0, 2.8), (9.4, 2.2)], [150, 150, 166]);
            c.rect(3, 5, 9, 9, [132, 96, 66]).rect(4, 9, 7, 3, [116, 82, 58]);
            c.oval(7.4, 4.0, 5.2, 2.0, [168, 72, 62]);
            c.rect(5, 5, 1, 9, [80, 56, 46]).rect(9, 5, 1, 9, [80, 56, 46]);
        }
        "k_roll" => {
            c.oval(7.0, 5.0, 5.4, 2.2, [132, 118, 94]).line((4.0, 4.0), (10.4, 11.0), 1.0, [84, 60, 48]);
            c.rect(3, 4, 1, 3, [84, 60, 48]).rect(10, 4, 1, 3, [84, 60, 48]);
        }
        "k_basket" => {
            for k in 0..4 {
                let x = 4.0 + k as f32 * 2.2;
                c.line((x, 6.0), (x + (k as f32 - 1.5) * 1.4, 1.6 + (k % 2) as f32), 1.4, [96, 160, 80]);
            }
            c.oval(7.4, 2.4, 1.6, 1.6, [226, 90, 70]);
            c.poly(&[(2.6, 5.4), (12.0, 5.4), (11.0, 13.6), (3.6, 13.6)], [196, 156, 92]);
            c.rect(3, 8, 9, 1, [150, 112, 64]).rect(3, 11, 9, 1, [150, 112, 64]);
        }
        "k_shield" => {
            c.oval(8.0, 8.0, 4.4, 5.0, [150, 104, 64]).oval(8.0, 8.0, 3.4, 4.0, [176, 64, 62]);
            c.line((8.0, 4.2), (8.0, 11.8), 1.2, [236, 196, 110]).line(
                (4.6, 8.0),
                (11.4, 8.0),
                1.2,
                [236, 196, 110],
            );
            c.oval(8.0, 8.0, 1.6, 1.6, METAL);
        }
        "k_sleeve" => {
            c.line((8.0, 2.6), (8.0, 5.2), 3.3, G).oval(8.0, 5.6, 1.9, 1.0, mix(G, [255, 255, 255], 0.3));
        }
        "k_arm" => {
            c.line((8.0, 5.6), (8.0, 8.2), 2.4, SKIN).oval(8.0, 9.2, 1.7, 1.6, SKIN);
        }
        "k_glove" => {
            c.oval(8.0, 9.2, 1.8, 1.7, [150, 106, 72]);
        }
        "k_leg" => {
            c.line((8.0, 1.6), (8.0, 4.6), 3.1, G);
        }
        "k_boot" => {
            c.poly(&[(6.4, 3.8), (9.8, 3.8), (10.2, 4.8), (11.8, 5.4), (11.8, 7.0), (6.2, 7.0)], BOOT);
            c.rect(6, 6, 6, 1, [56, 40, 40]).rect(11, 5, 1, 1, [150, 110, 80]);
        }
        "g_vest" => {
            c.poly(&[(4.4, 2.2), (7.0, 2.2), (7.6, 10.2), (3.8, 10.2)], G);
            c.poly(&[(9.6, 2.2), (11.4, 2.2), (12.2, 10.2), (9.6, 10.2)], G);
            c.oval(5.4, 2.6, 2.4, 1.6, mix(G, [255, 255, 255], 0.2));
        }
        "g_plate" => {
            c.poly(&[(4.8, 3.2), (11.2, 3.2), (11.8, 8.6), (8.0, 9.6), (4.2, 8.6)], G);
            c.oval(5.0, 2.8, 2.8, 2.0, mix(G, [255, 255, 255], 0.15));
            c.line((5.2, 6.0), (11.4, 6.0), 0.9, mix(G, [50, 40, 60], 0.35));
        }
        "g_mantle" => {
            c.poly(
                &[(3.0, 2.0), (12.6, 2.0), (13.6, 6.6), (10.4, 5.4), (8.0, 7.6), (5.4, 5.4), (2.0, 7.0)],
                G,
            );
            c.oval(8.0, 2.0, 4.4, 1.4, mix(G, [255, 255, 255], 0.3));
        }
        // The Lantern bearer: lead miner in a brimmed lantern-hat and a long teal coat.
        "p_head" => {
            let face = [240, 196, 160];
            c.oval(8.0, 6.0, 4.6, 4.8, [126, 84, 60]);
            clip_below(&mut c, 7);
            c.oval(4.6, 10.6, 2.2, 3.0, [70, 48, 46]);
            c.oval(8.4, 10.2, 3.9, 3.7, face).oval(12.2, 11.0, 1.5, 1.3, [236, 170, 140]);
            c.poly(&[(6.0, 12.6), (11.4, 12.6), (10.6, 14.6), (7.0, 14.4)], [110, 70, 56]);
            c.rect(3, 5, 10, 2, TEAL);
            c.poly(
                &[(0.0, 8.4), (2.0, 6.8), (14.0, 6.6), (16.0, 7.4), (15.0, 8.6), (1.6, 9.2)],
                [84, 54, 44],
            );
            c.rect(11, 2, 4, 4, GOLD);
            let mut c = c.finish(2.0, true);
            c.px(10, 10, [30, 20, 40]);
            c.px(10, 11, [30, 20, 40]);
            c.px(11, 12, [180, 110, 90]);
            c.lit(255).rect(12, 3, 3, 2, [255, 244, 200]);
            return c;
        }
        "p_coat" | "p_coat2" => {
            let s = if name == "p_coat" { 0.0 } else { 1.6 };
            let coat = mix(TEAL, [20, 30, 60], 0.12);
            c.poly(
                &[(5.0, 0.6), (11.2, 0.6), (12.4, 8.0), (13.0, 12.8), (3.0 - s, 13.4 - s * 0.6), (3.8, 8.0)],
                coat,
            );
            c.poly(&[(7.4, 1.0), (10.8, 1.0), (10.6, 8.0), (8.2, 8.0)], [208, 182, 140]);
            c.line((9.6, 8.6), (10.6, 12.6), 1.0, mix(coat, [20, 20, 40], 0.4));
            c.rect(4, 7, 9, 2, [92, 60, 46]).rect(8, 7, 2, 2, GOLD);
            c.rect(11, 9, 2, 2, mix(coat, [20, 20, 40], 0.3));
            // The red scarf and its gold clasp.
            c.oval(8.6, 1.4, 4.2, 1.7, [226, 84, 62]).line(
                (5.6, 2.0),
                (2.8 - s, 6.2 - s * 0.6),
                2.2,
                [204, 66, 56],
            );
            c.lit(230).oval(9.8, 4.6, 1.5, 1.6, [255, 206, 110]);
        }
        "p_pack" => {
            c.oval(7.0, 9.0, 4.6, 5.2, [128, 92, 64]).rect(4, 9, 6, 1, [92, 64, 48]);
            c.oval(7.0, 3.6, 5.2, 2.2, [176, 150, 98]);
            c.oval(7.0, 3.6, 3.2, 1.1, [140, 116, 74]);
        }
        "p_arm" => {
            c.line((8.0, 2.4), (8.0, 7.4), 3.4, mix(TEAL, [20, 30, 60], 0.12));
            c.rect(6, 7, 4, 1, [208, 182, 140]).oval(8.0, 9.6, 1.8, 1.7, [126, 86, 60]);
        }
        "p_leg" => {
            c.line((8.0, 1.0), (8.0, 5.4), 3.1, [78, 68, 88]);
            c.poly(&[(6.2, 4.8), (9.8, 4.8), (10.2, 5.8), (12.2, 6.4), (12.2, 8.4), (5.8, 8.4)], BOOT);
            c.rect(6, 8, 7, 1, [52, 36, 36]).rect(11, 6, 1, 1, [160, 120, 84]);
        }
        "pg_vest" => {
            c.poly(&[(5.0, 1.0), (7.4, 1.0), (7.8, 9.0), (4.0, 9.0)], G);
            c.poly(&[(10.6, 1.0), (11.4, 1.0), (12.4, 9.0), (10.2, 9.0)], G);
        }
        "pg_plate" => {
            c.poly(&[(5.0, 2.2), (11.6, 2.2), (12.0, 7.4), (8.4, 8.6), (4.4, 7.4)], G);
            c.oval(5.4, 1.8, 3.0, 2.0, mix(G, [255, 255, 255], 0.15));
            c.line((5.4, 5.0), (11.6, 5.0), 0.9, mix(G, [50, 40, 60], 0.35));
        }
        "pg_mantle" => {
            c.poly(
                &[(3.0, 0.6), (13.0, 0.6), (14.0, 6.0), (10.6, 4.6), (8.0, 7.2), (5.4, 4.6), (2.0, 6.4)],
                G,
            );
        }
        _ => {}
    }
    c.finish(1.8, true)
}

/// How a held thing is carried and swung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Pick,
    Axe,
    Shovel,
    Blade,
    Spear,
    Hammer,
    Bow,
    Torch,
    Rod,
    Horn,
    Auger,
    Other,
}

pub fn hold(id: ItemId) -> Hold {
    let d = item_def(id);
    let n = d.name.as_str();
    match &d.kind {
        ItemKind::Pick { .. } => Hold::Pick,
        ItemKind::Axe { .. } => Hold::Axe,
        ItemKind::Shovel { .. } => Hold::Shovel,
        ItemKind::Bow { .. } => Hold::Bow,
        ItemKind::Rod(_) => Hold::Rod,
        ItemKind::Auger => Hold::Auger,
        ItemKind::Horn { .. } => Hold::Horn,
        ItemKind::Blade { .. } if n.starts_with("spear") => Hold::Spear,
        ItemKind::Blade { .. }
            if n.starts_with("hammer") || n.ends_with("maul") || n == "club" || n == "blade_steel" =>
        {
            Hold::Hammer
        }
        ItemKind::Blade { .. } => Hold::Blade,
        _ if id == item::TORCH || id == item::LANTERN => Hold::Torch,
        _ => Hold::Other,
    }
}

/// Colour of a held thing's working end.
fn held_color(id: ItemId) -> Rgb {
    let n = item_def(id).name.as_str();
    match n {
        "maw_pick" | "tusk_maul" => BONE,
        "fang_blade" => [196, 230, 255],
        "hook_snuff" => [96, 92, 104],
        "falchion_brass" => [222, 176, 92],
        "crossbow" | "club" => WOOD,
        _ if n.ends_with("_wood") => [176, 128, 84],
        _ => tier_color(n),
    }
}

/// A tool or weapon as it is held, drawn upright: grip 5 px above the bottom, business end at the top.
pub fn held(id: ItemId) -> Option<Canvas> {
    let h = hold(id);
    let t = held_color(id);
    let n = item_def(id).name.clone();
    let hot = n.ends_with("_ember") || n.ends_with("_heart");
    let edge = |c: &mut Canvas| {
        if hot {
            c.lit(70);
        }
    };
    let c = match h {
        Hold::Pick => {
            let mut c = Canvas::new(20, 22);
            c.line((10.0, 21.0), (10.0, 4.0), 2.0, WOOD);
            edge(&mut c);
            c.poly(
                &[
                    (1.0, 7.6),
                    (4.6, 4.0),
                    (10.0, 2.4),
                    (15.4, 3.6),
                    (19.6, 8.6),
                    (14.8, 5.8),
                    (10.0, 5.0),
                    (5.0, 5.8),
                ],
                t,
            );
            c.lit(0).rect(9, 2, 2, 4, mix(t, [40, 30, 50], 0.35));
            // A bright upper edge and a leather wrap where the hand goes.
            c.line((5.0, 4.0), (9.0, 2.6), 0.8, mix(t, [255, 255, 255], 0.45));
            c.line((11.0, 2.6), (15.2, 3.8), 0.8, mix(t, [255, 255, 255], 0.45));
            c.rect(9, 15, 2, 3, LEATHER);
            c.finish(1.2, true)
        }
        Hold::Axe => {
            let mut c = Canvas::new(16, 22);
            c.line((7.0, 21.0), (7.0, 2.0), 2.0, WOOD);
            edge(&mut c);
            c.poly(&[(7.0, 3.0), (12.0, 1.0), (15.4, 3.0), (15.4, 10.6), (12.0, 9.6), (7.0, 8.0)], t);
            c.lit(0).rect(4, 3, 3, 4, mix(t, [40, 30, 50], 0.3));
            // The honed edge catches the light.
            c.line((15.0, 3.2), (15.0, 10.0), 0.9, mix(t, [255, 255, 255], 0.55));
            c.rect(6, 15, 2, 3, LEATHER);
            c.finish(1.2, true)
        }
        Hold::Shovel => {
            let mut c = Canvas::new(14, 24);
            c.line((7.0, 23.0), (7.0, 8.0), 1.8, WOOD).rect(4, 21, 6, 2, DARKWOOD);
            edge(&mut c);
            c.poly(&[(3.4, 9.6), (3.6, 3.0), (7.0, 0.4), (10.4, 3.0), (10.6, 9.6)], t);
            c.lit(0).rect(6, 8, 2, 3, mix(t, [40, 30, 50], 0.3));
            c.line((4.2, 3.4), (6.6, 1.2), 0.8, mix(t, [255, 255, 255], 0.45));
            c.finish(1.2, true)
        }
        Hold::Spear => {
            let mut c = Canvas::new(10, 32);
            c.line((5.0, 31.0), (5.0, 7.0), 1.6, WOOD).rect(4, 8, 2, 2, [196, 160, 110]);
            edge(&mut c);
            c.poly(&[(5.0, 0.4), (7.4, 5.0), (5.6, 9.0), (4.4, 9.0), (2.6, 5.0)], t);
            c.finish(1.0, true)
        }
        Hold::Hammer => {
            let big = n.ends_with("maul") || n == "blade_steel";
            let mut c = Canvas::new(16, if big { 22 } else { 18 });
            let top = 2.0;
            if n == "club" {
                c.line((8.0, c.h as f32 - 1.0), (8.0, 10.0), 2.2, DARKWOOD).line(
                    (8.0, 11.0),
                    (8.0, 2.4),
                    4.4,
                    WOOD,
                );
            } else {
                c.line((8.0, c.h as f32 - 1.0), (8.0, top + 2.0), 1.8, WOOD);
                edge(&mut c);
                let (w, hh) = if big { (12, 7) } else { (9, 4) };
                c.rect(8 - w / 2, top as i32, w, hh, t);
                c.lit(0).rect(8 - w / 2, top as i32, 1, hh, mix(t, [255, 255, 255], 0.3));
            }
            c.finish(1.2, true)
        }
        Hold::Blade => {
            let mut c = Canvas::new(12, 24);
            c.line((6.0, 23.0), (6.0, 18.0), 1.8, DARKWOOD).line((2.0, 17.0), (10.0, 17.0), 1.6, GOLD);
            edge(&mut c);
            match n.as_str() {
                "dagger_flint" => {
                    c.poly(&[(4.6, 16.4), (7.4, 16.4), (7.0, 10.0), (6.0, 8.0), (5.0, 10.0)], t)
                }
                "hook_snuff" => c
                    .line((6.0, 16.0), (6.0, 4.0), 1.6, t)
                    .line((6.0, 4.0), (9.0, 1.6), 1.6, t)
                    .line((9.0, 1.6), (10.6, 4.4), 1.4, t),
                "falchion_brass" | "fang_blade" => {
                    c.poly(&[(4.4, 16.4), (7.6, 16.4), (10.6, 6.0), (8.4, 0.6), (5.0, 5.0)], t)
                }
                _ => c.poly(&[(4.6, 16.4), (7.4, 16.4), (7.2, 3.0), (6.0, 0.4), (4.8, 3.0)], t),
            };
            c.lit(0).line((6.0, 15.4), (6.0, 4.0), 0.7, mix(t, [255, 255, 255], 0.45));
            c.finish(1.0, true)
        }
        Hold::Bow => {
            let mut c = Canvas::new(12, 24);
            let w = if id == item::BOW_WOOD || n == "bow_lark" { WOOD } else { t };
            if n == "crossbow" {
                c.line((6.0, 22.0), (6.0, 4.0), 2.2, WOOD).line((0.6, 6.0), (11.4, 6.0), 1.6, METAL);
                return Some(c.finish(1.0, true));
            }
            c.line((3.0, 1.0), (7.0, 4.0), 1.8, w).line((7.0, 4.0), (8.6, 12.0), 2.0, w);
            c.line((8.6, 12.0), (7.0, 20.0), 2.0, w).line((7.0, 20.0), (3.0, 23.0), 1.8, w);
            c.rect(7, 10, 3, 4, LEATHER);
            let mut c = c.finish(1.0, true);
            c.line((3.0, 1.4), (3.0, 22.6), 0.8, [232, 228, 214]);
            c
        }
        Hold::Torch => {
            let mut c = Canvas::new(10, 18);
            if id == item::LANTERN {
                c.line((5.0, 17.0), (5.0, 6.0), 1.0, METAL).rect(2, 1, 6, 2, METAL).rect(2, 9, 6, 2, METAL);
                c.lit(250).rect(3, 3, 4, 6, [214, 240, 255]);
                return Some(c.finish(1.0, true));
            }
            c.line((5.0, 17.0), (5.0, 6.0), 2.0, WOOD).rect(3, 6, 4, 2, [90, 70, 60]);
            let mut c = c.finish(1.0, true);
            c.lit(255).oval(5.0, 4.4, 2.6, 2.8, [255, 140, 52]).oval(5.0, 2.6, 1.5, 2.4, FLAME);
            c.oval(5.0, 4.6, 1.2, 1.4, [255, 244, 206]);
            c
        }
        Hold::Auger => super::season::auger_held(),
        Hold::Rod | Hold::Horn | Hold::Other => return None,
    };
    Some(c)
}

/// Which garb overlay a worn item uses, and its colour.
pub fn garb_look(id: ItemId) -> (&'static str, Rgb) {
    let n = item_def(id).name.as_str();
    match n {
        "garb_hide" => ("vest", [176, 124, 84]),
        "garb_miner" => ("vest", [150, 104, 70]),
        "garb_moth" => ("mantle", [214, 196, 240]),
        "garb_heart" => ("mantle", [255, 150, 200]),
        _ => ("plate", tier_color(n)),
    }
}

/// A soft cone of lamp light: apex at the left middle, widening to the right.
pub fn beam() -> Canvas {
    let (w, h) = (64, 40);
    let mut c = Canvas::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = (y as f32 + 0.5 - h as f32 * 0.5) / (h as f32 * 0.5);
            let spread = 0.1 + u * 0.9;
            let across = (1.0 - (v / spread).abs()).max(0.0);
            let along = (1.0 - u).powf(1.4) * (u * 8.0).min(1.0);
            let a = (across.powf(1.5) * along * 255.0) as u8;
            c.rgba[(y * w + x) as usize] = [255, 255, 255, a];
        }
    }
    c
}

// ---- creatures -----------------------------------------------------------------------------------

/// Creature frame 0..4, facing right.
pub fn mob(name: &str, f: i32) -> Canvas {
    if let Some(c) = super::far_art::mob(name, f).or_else(|| folk_mob(name, f)) {
        return c;
    }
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
        "drowned_keeper" | "bonecaller" | "shade" => {
            let (robe, face, e): (Rgb, Rgb, Rgb) = match name {
                "drowned_keeper" => ([60, 124, 140], [190, 226, 226], [190, 255, 250]),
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
            if name == "drowned_keeper" {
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
        "drowned_lord" => {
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

/// The ragged body every Dimmer shares: hood, rags and the snuffer-cone hat. `x` shifts it right.
fn dimmer_base(c: &mut Canvas, s: f32, x: f32, sack: bool) {
    let rag = [78, 66, 86];
    c.line((x + 8.0, 19.0), (x + 8.0 + s * 2.0, 25.0), 2.2, [50, 44, 58]);
    c.line((x + 12.0, 19.0), (x + 12.0 - s * 2.0, 25.0), 2.2, [50, 44, 58]);
    if sack {
        c.oval(x + 4.0, 14.0, 3.4, 3.8, [138, 112, 78]).line(
            (x + 5.4, 10.6),
            (x + 3.4, 11.4),
            1.2,
            [96, 76, 56],
        );
    }
    c.poly(
        &[
            (x + 6.0, 10.0),
            (x + 14.0, 10.0),
            (x + 16.0 + s * 0.6, 20.0),
            (x + 14.6, 19.0),
            (x + 13.4, 21.2),
            (x + 11.6, 19.2),
            (x + 10.0, 21.4),
            (x + 8.4, 19.0),
            (x + 6.6, 21.0),
            (x + 4.4 + s * 0.6, 19.6),
        ],
        rag,
    );
    c.rect(x as i32 + 8, 14, 3, 2, [112, 96, 86]).rect(x as i32 + 6, 17, 9, 1, [58, 48, 60]);
    c.oval(x + 10.4, 9.6, 4.6, 4.4, [62, 54, 74]).oval(x + 12.2, 10.6, 2.6, 2.8, [24, 18, 32]);
    // The candle-snuffer: a dented iron cone with a brass rim and a little ring on top.
    c.poly(
        &[(x + 4.6, 7.8), (x + 15.8, 7.8), (x + 11.8, 1.4), (x + 10.4, 0.8), (x + 9.0, 1.6)],
        [112, 106, 112],
    );
    c.rect(x as i32 + 4, 7, 12, 2, [170, 132, 72]).line(
        (x + 9.8, 3.6),
        (x + 12.0, 6.6),
        1.0,
        [150, 144, 150],
    );
}

fn dimmer_eyes(c: &mut Canvas, x: f32, y: f32) {
    c.lit(255).rect(x as i32, y as i32, 1, 1, [255, 214, 120]).rect(
        x as i32 + 2,
        y as i32,
        1,
        1,
        [255, 214, 120],
    );
    c.lit(0);
}

/// The Dimmers, the new wildlife and the regional bosses. Frame `f` 0..4, facing right.
fn folk_mob(name: &str, f: i32) -> Option<Canvas> {
    let ph = f as f32 * std::f32::consts::FRAC_PI_2;
    let (s, k) = (ph.sin(), ph.cos());
    let legs = |c: &mut Canvas, xs: &[f32], y: f32, bottom: f32, w: f32, col: Rgb| {
        for (i, x) in xs.iter().enumerate() {
            let d = if i % 2 == 0 { s } else { -s } * 2.0;
            c.line((*x, y), (*x + d, bottom), w, col);
        }
    };
    let c = match name {
        "dimmer" => {
            let mut c = Canvas::new(20, 26);
            dimmer_base(&mut c, s, 0.0, true);
            c.line((12.0, 12.6), (16.4, 15.0 + s), 2.0, [78, 66, 86]).oval(
                16.6,
                15.4 + s,
                1.3,
                1.3,
                [150, 136, 136],
            );
            let mut c = c.finish(2.0, true);
            dimmer_eyes(&mut c, 12.0, 10.0);
            c
        }
        "dimmer_slinger" => {
            let mut c = Canvas::new(26, 26);
            dimmer_base(&mut c, s, 0.0, false);
            c.oval(7.0, 17.4, 2.0, 1.6, [120, 96, 70]);
            let hand = (17.0, 4.6);
            let a = ph * 1.0 + 0.6;
            let pouch = (hand.0 + a.cos() * 5.0, hand.1 + 1.0 + a.sin() * 3.0);
            c.line((12.4, 12.0), hand, 2.0, [78, 66, 86]).oval(hand.0, hand.1, 1.3, 1.3, [150, 136, 136]);
            c.line(hand, pouch, 0.8, [200, 180, 140]).oval(pouch.0, pouch.1, 1.8, 1.4, [120, 90, 66]);
            let mut c = c.finish(2.0, true);
            c.px(pouch.0 as i32, pouch.1 as i32 - 1, [170, 170, 180]);
            dimmer_eyes(&mut c, 12.0, 10.0);
            c
        }
        "dimmer_sapper" => {
            let mut c = Canvas::new(22, 26);
            dimmer_base(&mut c, s, 2.0, false);
            // Powder keg on the back, fuse already smouldering.
            c.oval(5.0, 13.6, 4.2, 5.0, [140, 92, 56]);
            c.rect(1, 10, 8, 1, [70, 60, 62]).rect(1, 16, 8, 1, [70, 60, 62]);
            c.line((14.0, 12.6), (18.4, 15.0 + s), 2.0, [78, 66, 86]).oval(
                18.6,
                15.4 + s,
                1.3,
                1.3,
                [150, 136, 136],
            );
            c.oval(11.8, 9.4, 1.4, 1.2, [196, 150, 80]);
            let mut c = c.finish(2.0, true);
            c.line((4.0, 8.8), (2.4, 5.6), 0.8, [60, 50, 50]);
            c.lit(255).oval(2.2, 5.0, 1.2 + (f % 2) as f32 * 0.4, 1.2, [255, 200, 90]);
            dimmer_eyes(&mut c, 14.0, 10.0);
            c
        }
        "dimmer_brute" => {
            let mut c = Canvas::new(34, 34);
            let rag = [70, 60, 80];
            c.line((13.0, 24.0), (12.0 + s * 2.5, 33.0), 4.0, [48, 42, 56]);
            c.line((20.0, 24.0), (21.0 - s * 2.5, 33.0), 4.0, [48, 42, 56]);
            c.line((10.0, 15.0), (7.0, 24.0 - k), 3.6, rag);
            c.oval(16.0, 18.4, 10.0, 8.6, rag);
            c.poly(
                &[
                    (7.0, 20.0),
                    (25.0, 20.0),
                    (25.0, 27.0),
                    (22.0, 26.0),
                    (19.0, 28.0),
                    (16.0, 26.0),
                    (12.0, 28.0),
                    (8.0, 26.0),
                ],
                rag,
            );
            c.rect(9, 21, 15, 2, [92, 70, 54]).rect(15, 21, 2, 2, [160, 150, 150]);
            c.oval(13.0, 15.0, 3.0, 2.0, [104, 92, 90]);
            c.oval(22.0, 10.6, 5.0, 4.6, [62, 54, 74]).oval(24.0, 11.6, 2.8, 3.0, [24, 18, 32]);
            c.poly(&[(17.6, 8.4), (27.0, 8.4), (23.6, 2.6), (22.0, 2.0)], [112, 106, 112]);
            c.rect(17, 7, 11, 2, [170, 132, 72]);
            // The cudgel, raised and bobbing.
            let hand = (28.0, 18.0 + s);
            let tip = (31.0 - k * 3.0, 3.0 + s);
            c.line((23.0, 14.0), hand, 3.6, rag).line(hand, tip, 3.4, DARKWOOD).oval(
                tip.0,
                tip.1 + 1.4,
                3.2,
                3.6,
                WOOD,
            );
            c.oval(hand.0, hand.1, 1.8, 1.8, [150, 136, 136]);
            let mut c = c.finish(2.4, true);
            for d in [(-1.6, 0.0), (1.4, 1.6), (0.0, 3.4)] {
                c.px((tip.0 + d.0) as i32, (tip.1 + d.1) as i32, [190, 190, 206]);
            }
            dimmer_eyes(&mut c, 24.0, 11.0);
            c
        }
        "madam_snuff" => {
            let mut c = Canvas::new(30, 42);
            let coat = [96, 40, 78];
            c.line((13.0, 33.0), (13.0 + s * 1.6, 40.0), 2.2, [40, 32, 44]);
            c.line((17.0, 33.0), (17.0 - s * 1.6, 40.0), 2.2, [40, 32, 44]);
            c.line((12.0, 17.0), (9.0, 26.0 - k), 2.8, mix(coat, [20, 10, 30], 0.3));
            c.poly(
                &[
                    (10.6, 14.0),
                    (19.4, 14.0),
                    (20.4, 24.0),
                    (23.6 + s, 36.0),
                    (18.0, 34.4),
                    (14.0, 37.4),
                    (10.0, 34.6),
                    (6.4 - s, 36.6),
                    (9.6, 24.0),
                ],
                coat,
            );
            c.poly(&[(14.0, 14.0), (17.4, 14.0), (16.6, 22.0), (15.0, 23.0)], [140, 64, 106]);
            c.poly(&[(14.0, 13.6), (17.6, 13.6), (15.8, 18.0)], [236, 230, 222]);
            c.rect(9, 23, 12, 2, [50, 30, 44]).rect(14, 23, 2, 2, GOLD);
            c.oval(15.4, 10.8, 3.4, 3.6, [206, 198, 210])
                .poly(&[(18.0, 10.0), (20.8, 12.0), (18.0, 12.4)], [196, 186, 200]);
            // Arm ending in the hook.
            let h = (22.0, 22.0 + s);
            c.line((18.0, 16.0), h, 2.6, coat).rect(h.0 as i32 - 1, h.1 as i32 - 1, 3, 2, [236, 230, 222]);
            c.line(h, (23.0, 26.0 + s), 1.4, [150, 150, 168]).line(
                (23.0, 26.0 + s),
                (26.0, 25.0 + s),
                1.4,
                [150, 150, 168],
            );
            c.line((26.0, 25.0 + s), (25.6, 22.4 + s), 1.2, [150, 150, 168]);
            // The great snuffer hat: tall, curled at the tip, banded in brass.
            c.poly(
                &[(4.0, 8.0), (27.0, 8.0), (19.6, 2.4), (17.4, 0.4), (15.6, 0.6), (13.6, 2.4)],
                [76, 70, 88],
            );
            c.rect(3, 7, 25, 2, [56, 52, 66]).rect(9, 5, 13, 2, [196, 150, 80]);
            let mut c = c.finish(2.4, true);
            c.px(16, 13, [120, 60, 80]);
            c.px(17, 13, [120, 60, 80]);
            c.lit(255).rect(17, 10, 1, 1, [255, 230, 160]).rect(15, 10, 1, 1, [255, 230, 160]);
            c.lit(0);
            for i in 0..3 {
                let y = -1.0 + (i as f32 * 2.6 - f as f32 * 0.8).rem_euclid(6.0);
                c.px(17 + (i % 2), y as i32, [150, 146, 160]);
            }
            c
        }
        "hare" => {
            let mut c = Canvas::new(18, 14);
            let fur = [172, 144, 112];
            let dy = -(s.abs()) * 1.6;
            c.line((5.0, 10.0 + dy), (3.0 - s * 1.6, 13.4), 2.0, mix(fur, [60, 40, 50], 0.2));
            c.line((12.4, 10.6 + dy), (13.0 + s, 13.4), 1.4, mix(fur, [60, 40, 50], 0.2));
            c.oval(8.0, 9.0 + dy, 5.0, 3.4, fur).oval(8.6, 10.4 + dy, 3.4, 1.6, [222, 206, 184]);
            c.oval(13.0, 7.0 + dy, 3.0, 2.6, fur);
            c.line((11.8, 5.4 + dy), (10.0 - k, 0.6), 1.6, fur).line(
                (13.0, 5.4 + dy),
                (12.8 - k * 0.5, 0.4),
                1.6,
                fur,
            );
            c.oval(3.0, 8.0 + dy, 1.7, 1.7, [244, 240, 232]);
            let mut c = c.finish(1.6, true);
            c.px(14, (6.0 + dy) as i32, [30, 20, 30]);
            c.px(16, (7.0 + dy) as i32, [220, 140, 140]);
            c
        }
        "boar" => {
            let mut c = Canvas::new(30, 20);
            let hide = [112, 78, 60];
            legs(&mut c, &[8.0, 11.0, 19.0, 22.0], 13.0, 19.0, 2.4, [70, 48, 40]);
            c.line((5.0, 9.0), (2.4, 11.0 + s), 1.0, hide);
            c.oval(14.0, 10.8, 10.0, 5.4, hide).oval(14.0, 13.6, 7.0, 2.2, [132, 96, 74]);
            for i in 0..6 {
                let x = 8.0 + i as f32 * 2.6;
                c.poly(
                    &[(x - 1.6, 7.0), (x - 0.4 - s * 0.4, 2.4 + (i % 2) as f32 * 1.4), (x + 1.4, 6.6)],
                    [70, 48, 42],
                );
            }
            c.oval(10.0, 6.0, 1.8, 1.2, [96, 146, 74]).oval(14.4, 5.4, 1.6, 1.1, [110, 160, 84]);
            c.line((14.4, 5.0), (15.6, 2.6), 0.9, [120, 90, 60]);
            c.oval(23.0, 11.0, 4.6, 3.8, [122, 86, 64]).oval(27.4, 12.4, 1.6, 1.8, [214, 150, 140]);
            c.poly(&[(20.0, 8.0), (20.6, 4.4), (22.8, 7.4)], [84, 58, 46]);
            c.poly(&[(24.4, 14.2), (26.6, 10.6), (27.4, 11.2), (25.8, 14.8)], BONE);
            let mut c = c.finish(2.0, true);
            c.px(24, 9, [30, 20, 26]);
            c.px(28, 12, [120, 70, 70]);
            c
        }
        "frostwolf" => {
            let mut c = Canvas::new(32, 20);
            let fur = [214, 226, 240];
            legs(&mut c, &[9.0, 12.0, 20.0, 23.0], 11.0, 19.0, 2.0, [150, 170, 196]);
            c.poly(&[(6.0, 7.6), (1.0, 2.4 + s), (0.6, 6.0 + s), (4.6, 10.6)], [196, 212, 232]);
            c.oval(14.0, 10.0, 9.4, 4.4, fur).oval(13.0, 7.6, 8.0, 2.2, [160, 182, 212]);
            c.oval(22.0, 9.0, 3.6, 4.2, [240, 246, 252]);
            c.oval(25.0, 7.0, 3.4, 3.0, fur).poly(&[(25.0, 5.6), (31.0, 8.4), (30.4, 9.4), (25.4, 9.8)], fur);
            c.poly(&[(22.4, 5.4), (23.0, 1.0), (25.0, 4.6)], [170, 190, 216]);
            let mut c = c.finish(1.8, true);
            c.px(31, 8, [40, 40, 60]);
            c.lit(255).rect(26, 6, 1, 1, [130, 220, 255]);
            c
        }
        "scuttler" => {
            let mut c = Canvas::new(26, 14);
            let shell = [214, 176, 112];
            c.oval(12.0, 9.4, 8.6, 7.4, shell);
            clip_below(&mut c, 10);
            for i in 0..3 {
                let x = 7.0 + i as f32 * 4.6;
                let d = if i % 2 == 0 { s } else { -s } * 1.4;
                c.line((x, 9.6), (x - 2.6 + d, 13.6), 1.4, [120, 84, 52]);
            }
            c.rect(4, 10, 16, 1, [168, 128, 78]);
            c.line((8.0, 5.4), (8.6, 10.0), 1.0, [180, 140, 86]).line(
                (13.0, 4.4),
                (13.0, 10.0),
                1.0,
                [180, 140, 86],
            );
            c.oval(20.4, 9.6, 2.6, 2.0, [190, 150, 96]);
            c.line((20.0, 8.6), (21.0, 5.0), 0.9, [150, 112, 70]).line(
                (21.6, 8.6),
                (23.0, 5.4),
                0.9,
                [150, 112, 70],
            );
            c.line((21.0, 11.0), (24.0, 10.0 + s * 0.6), 1.6, [190, 150, 96]);
            c.poly(
                &[(23.4, 9.0 + s * 0.6), (25.8, 8.0), (25.6, 10.0), (24.4, 11.4 + s * 0.6)],
                [204, 160, 100],
            );
            let mut c = c.finish(1.4, true);
            c.px(21, 4, [30, 20, 30]);
            c.px(23, 5, [30, 20, 30]);
            c
        }
        "thunderhog" => {
            let mut c = Canvas::new(80, 52);
            let hide = [98, 66, 56];
            for (i, x) in [20.0, 28.0, 50.0, 58.0].iter().enumerate() {
                let d = if i % 2 == 0 { s } else { -s } * 3.0;
                c.line((*x, 36.0), (x + d * 0.6, 49.0), 6.0, [70, 48, 44]).rect(
                    (x + d * 0.6) as i32 - 2,
                    48,
                    6,
                    3,
                    [40, 30, 34],
                );
                c.oval(*x, 37.0, 6.4, 7.0, [88, 60, 52]);
            }
            c.line((12.0, 24.0), (6.0, 21.0 + s * 2.0), 1.8, hide).oval(5.0, 20.0 + s * 2.0, 2.0, 2.0, hide);
            c.oval(37.0, 29.0 + k * 0.6, 26.0, 14.0, hide).oval(37.0, 36.0, 20.0, 6.0, [124, 88, 70]);
            for i in 0..9 {
                let x = 18.0 + i as f32 * 4.4;
                c.poly(
                    &[(x - 3.0, 20.0), (x - 1.0 - s, 8.0 + (i % 3) as f32 * 2.6), (x + 3.0, 19.0)],
                    [58, 40, 40],
                );
            }
            c.oval(65.0, 30.0, 11.0, 10.0, [110, 74, 62]).oval(75.0, 34.0, 4.4, 4.8, [200, 140, 130]);
            c.poly(&[(57.0, 22.0), (58.0, 13.0), (63.0, 21.0)], [76, 52, 46]);
            c.poly(
                &[(66.0, 38.0), (72.0, 30.0), (74.0, 22.0), (76.0, 23.6), (75.0, 32.0), (69.0, 40.6)],
                BONE,
            );
            c.poly(
                &[(60.0, 39.0), (63.0, 32.0), (64.0, 27.0), (65.6, 28.0), (65.6, 34.0), (62.6, 40.6)],
                BONE,
            );
            let mut c = c.finish(3.5, true);
            c.lit(230);
            let zig = |c: &mut Canvas, x: f32, y: f32, off: f32| {
                let pts = [(x, y), (x + 3.0, y - 4.0 + off), (x + 1.0, y - 5.0), (x + 4.0, y - 10.0 - off)];
                for w in pts.windows(2) {
                    c.line(w[0], w[1], 1.2, [180, 220, 255]);
                }
            };
            zig(&mut c, 22.0 + (f * 9) as f32, 18.0, s);
            zig(&mut c, 44.0 - (f * 5) as f32, 17.0, k);
            c.rect(65, 26, 2, 2, [255, 200, 120]);
            c.lit(0);
            c.px(75, 33, [110, 60, 60]);
            c.px(77, 34, [110, 60, 60]);
            c
        }
        "rime_mother" => {
            let mut c = Canvas::new(78, 50);
            let fur = [236, 240, 248];
            for (i, x) in [20.0, 27.0, 50.0, 57.0].iter().enumerate() {
                let d = if i % 2 == 0 { s } else { -s } * 3.0;
                c.line((*x, 30.0), (x + d, 47.0), 5.0, [196, 210, 228]).oval(
                    x + d + 1.0,
                    47.4,
                    3.6,
                    2.0,
                    [180, 196, 220],
                );
                c.oval(*x, 31.0, 5.4, 6.4, [226, 234, 246]);
            }
            c.poly(
                &[(14.0, 22.0), (2.0, 9.0 + s * 2.0), (1.0, 17.0 + s * 2.0), (6.0, 25.0), (12.0, 30.0)],
                [214, 226, 242],
            );
            c.oval(35.0, 25.0, 22.0, 10.6, fur).oval(33.0, 19.6, 18.0, 4.0, [196, 212, 234]);
            c.oval(53.0, 22.0, 8.0, 10.0, [248, 250, 255]);
            c.oval(62.0, 16.0, 7.0, 6.0, fur)
                .poly(&[(62.0, 12.0), (76.0, 18.0), (75.0, 21.4), (62.0, 23.0)], fur);
            c.poly(&[(57.0, 12.0), (58.0, 2.0), (62.6, 10.0)], [200, 216, 236])
                .poly(&[(62.0, 11.0), (64.4, 3.0), (66.0, 11.0)], [214, 226, 242]);
            c.lit(70);
            for i in 0..7 {
                let x = 18.0 + i as f32 * 5.4;
                c.poly(
                    &[(x - 2.4, 17.0), (x - 0.6 + s * 0.4, 7.0 + (i % 2) as f32 * 3.6), (x + 2.4, 16.4)],
                    [176, 220, 252],
                );
            }
            c.lit(0);
            let mut c = c.finish(3.2, true);
            c.px(76, 18, [40, 40, 60]);
            for x in [68, 71] {
                c.px(x, 22, BONE);
            }
            c.lit(255).rect(64, 14, 2, 2, [150, 230, 255]);
            c
        }
        "dune_maw" => {
            let mut c = Canvas::new(60, 76);
            let sand = [222, 190, 128];
            let open = 0.55 + 0.45 * s.abs();
            for i in 0..7 {
                let y = 66.0 - i as f32 * 7.4;
                let x = 26.0 + (i as f32 * 0.7 + ph).sin() * 2.4 + i as f32 * 0.6;
                let col = if i % 2 == 0 { [198, 150, 96] } else { [176, 128, 82] };
                c.oval(x, y, 13.0 - i as f32 * 0.5, 5.4, col);
            }
            let hx = 31.0 + (5.0 * 0.7 + ph).sin() * 2.0;
            c.oval(hx, 18.0, 15.0, 13.0, [208, 162, 104]);
            for i in 0..5 {
                let a = 2.2 + i as f32 * 0.42;
                c.poly(
                    &[
                        (hx + a.cos() * 13.0, 18.0 + a.sin() * 11.0),
                        (hx + (a + 0.18).cos() * 20.0, 18.0 + (a + 0.18).sin() * 17.0),
                        (hx + (a + 0.36).cos() * 13.0, 18.0 + (a + 0.36).sin() * 11.0),
                    ],
                    [168, 118, 78],
                );
            }
            // The maw gapes upward and forward, ringed with teeth.
            let (mx, my) = (hx + 3.0, 10.0);
            let (rx, ry) = (11.0, 4.0 + 5.0 * open);
            c.oval(mx, my, rx + 2.0, ry + 2.0, [176, 112, 84]);
            c.oval(mx, my, rx, ry, [58, 18, 28]);
            c.lit(60).oval(mx + 2.0, my + ry * 0.4, 5.0, ry * 0.4, [150, 56, 60]).lit(0);
            for i in 0..14 {
                let a = i as f32 / 14.0 * std::f32::consts::TAU;
                let (x, y) = (mx + a.cos() * rx, my + a.sin() * ry);
                let (ix, iy) = (mx + a.cos() * rx * 0.55, my + a.sin() * ry * 0.55);
                let (tx, ty) = (-a.sin() * 1.4, a.cos() * 1.4);
                c.poly(&[(x + tx, y + ty), (ix, iy), (x - tx, y - ty)], BONE);
            }
            c.oval(30.0, 72.0, 29.0, 5.0, sand);
            let mut c = c.finish(3.0, true);
            for i in 0..14 {
                let h = hash2(i, 41);
                c.px(4 + (h % 52) as i32, 69 + (h >> 8 & 5) as i32, [184, 150, 96]);
            }
            c
        }
        "moth_regent" => {
            let mut c = Canvas::new(92, 66);
            let up = [-8.0, -2.0, 6.0, -2.0][f as usize];
            let (wing, edge) = ([86, 50, 84], [212, 158, 92]);
            for m in [-1.0f32, 1.0] {
                let x = |v: f32| 46.0 + m * v;
                // Hind wing, then the great fore wing with a pale scalloped edge.
                c.oval(x(15.0), 46.0 + up * 0.2, 14.0, 11.0, mix(wing, edge, 0.5));
                c.oval(x(14.0), 45.0 + up * 0.2, 11.0, 8.6, mix(wing, [60, 30, 50], 0.2));
                c.poly(
                    &[
                        (x(3.0), 24.0),
                        (x(26.0), 10.0 + up),
                        (x(45.0), 4.0 + up * 1.3),
                        (x(42.0), 22.0 + up * 0.8),
                        (x(30.0), 36.0 + up * 0.3),
                        (x(3.0), 36.0),
                    ],
                    edge,
                );
                c.poly(
                    &[
                        (x(4.0), 25.0),
                        (x(26.0), 12.6 + up),
                        (x(42.0), 7.6 + up * 1.3),
                        (x(39.6), 22.0 + up * 0.8),
                        (x(28.6), 33.6 + up * 0.3),
                        (x(4.0), 34.4),
                    ],
                    wing,
                );
                c.line((x(6.0), 28.0), (x(36.0), 20.0 + up * 0.9), 1.0, mix(wing, edge, 0.4));
            }
            c.oval(46.0, 30.0, 5.4, 8.0, [150, 116, 86]).oval(46.0, 45.0, 4.0, 9.0, [130, 98, 74]);
            for i in 0..3 {
                c.rect(42, 40 + i * 4, 9, 1, [100, 74, 60]);
            }
            c.oval(46.0, 20.0, 4.6, 4.0, [140, 106, 80]);
            c.line((44.0, 17.0), (36.0, 5.0), 1.0, [176, 140, 100]).line(
                (48.0, 17.0),
                (56.0, 5.0),
                1.0,
                [176, 140, 100],
            );
            for i in 0..4 {
                let t = 7.0 + i as f32 * 2.6;
                let (ax, bx) = (36.0 + (t - 5.0) * 0.66, 56.0 - (t - 5.0) * 0.66);
                c.line((ax, t), (ax - 2.0, t - 1.6), 0.8, [176, 140, 100]).line(
                    (bx, t),
                    (bx + 2.0, t - 1.6),
                    0.8,
                    [176, 140, 100],
                );
            }
            // Wax stubs on the wings and a crown of three candles.
            for m in [-1.0f32, 1.0] {
                for (dx, dy) in [(14.0, 26.0), (24.0, 21.0), (33.0, 17.0)] {
                    let y = dy + up * (dx / 45.0);
                    c.rect((46.0 + m * dx) as i32 - 1, y as i32, 3, 4, [236, 226, 200]);
                }
            }
            for dx in [-3, 0, 3] {
                c.rect(45 + dx, 13 - i32::from(dx == 0), 2, 3, [236, 226, 200]);
            }
            let mut c = c.finish(3.0, true);
            c.lit(240);
            let flame = |c: &mut Canvas, x: f32, y: f32, r: f32| {
                c.oval(x, y - r * 0.6, r * 0.9, r * 1.5, [255, 150, 60]).oval(
                    x,
                    y - r * 0.4,
                    r * 0.45,
                    r * 0.8,
                    [255, 240, 190],
                );
            };
            for m in [-1.0f32, 1.0] {
                for (dx, dy) in [(14.0, 26.0), (24.0, 21.0), (33.0, 17.0)] {
                    let y = dy + up * (dx / 45.0);
                    flame(&mut c, 46.0 + m * dx + 0.5, y, 2.8 + (f % 2) as f32 * 0.4);
                }
                // A great flame eyespot on each hind wing.
                flame(&mut c, 46.0 + m * 14.0, 50.0 + up * 0.2, 4.6 + (f % 2) as f32 * 0.5);
                {}
            }
            for dx in [-3.0, 0.0, 3.0] {
                flame(&mut c, 46.0 + dx, 12.6 - if dx == 0.0 { 1.0 } else { 0.0 }, 1.2);
            }
            c.oval(44.0, 20.6, 1.4, 1.4, [255, 220, 150]).oval(48.0, 20.6, 1.4, 1.4, [255, 220, 150]);
            c
        }
        _ => return None,
    };
    Some(c)
}

/// Foliage clump; larger than its tile so neighbours melt together. Climate picks the season.
pub fn leaves(v: i32, climate: u8) -> Canvas {
    let tones: [Rgb; 3] = match climate {
        1 => [[214, 226, 242], [150, 178, 176], [236, 242, 252]],
        2 => [[226, 140, 56], [196, 92, 50], [244, 184, 84]],
        _ => [[84, 148, 72], [58, 118, 74], [126, 178, 86]],
    };
    let mut c = Canvas::new(30, 30);
    let h = |k: i32| hash2(v * 31 + k, 5 + i32::from(climate));
    c.oval(15.0, 15.0, 11.0, 10.5, tones[1]);
    for k in 0..8 {
        let a = k as f32 * 0.785 + (h(k) % 60) as f32 * 0.01;
        let r = 5.0 + (h(k + 20) % 40) as f32 / 10.0;
        c.oval(15.0 + a.cos() * r, 15.0 + a.sin() * r, 4.6, 3.8, tones[usize::from(k % 3 == 0)]);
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
