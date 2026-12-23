//! Paintings for the endless mountain and the further lands: what grows, stands and lives there.
//! Drawn the same way as everything in `art`, in a file of their own.
use super::canvas::{Canvas, Rgb, mix};
use crate::sim::db::{ItemId, TileId, item, item_def, tile, tile_def};
use crate::sim::rng::hash2;
use std::f32::consts::{FRAC_PI_2, PI};

const INK: Rgb = [30, 22, 38];
const IRON: Rgb = [150, 150, 168];
const OLD_IRON: Rgb = [128, 98, 88];
const PLANK: Rgb = [146, 104, 66];
const TUSK: Rgb = [236, 226, 206];
const BRASS: Rgb = [224, 176, 88];

/// Frames from the fifth on show a creature in its other state: shut, asleep, dressed as
/// something else. How many there are of them.
pub fn rests(name: &str) -> i32 {
    match name {
        "brinewalker" | "stumpling" | "reedback" | "tetherling" => 4,
        "old_sleeper" => 6,
        _ => 0,
    }
}

pub fn object(t: TileId, v: i32) -> Option<Canvas> {
    let col = tile_def(t).color;
    let h = |k: i32| hash2(v * 13 + k, i32::from(t));
    let r = |k: i32, n: u32| (h(k) % n) as f32;
    let one = v == 0;
    let c = match t {
        tile::WEB => {
            let mut c = Canvas::new(18, 18);
            let tone = |k: i32| mix(col, [150, 146, 178], (k % 3) as f32 * 0.25);
            let mid = (8.0 + r(1, 3), 8.0 + r(2, 3));
            let ends: Vec<(f32, f32)> = (0..7)
                .map(|k| {
                    let a = k as f32 * 0.9 + r(3, 9) * 0.1;
                    (9.0 + a.cos() * 11.0, 9.0 + a.sin() * 11.0)
                })
                .collect();
            for (k, e) in ends.iter().enumerate() {
                c.line(mid, *e, 0.8, tone(k as i32));
            }
            for ring in [0.38, 0.72] {
                for k in 0..ends.len() {
                    let at = |e: (f32, f32)| (mid.0 + (e.0 - mid.0) * ring, mid.1 + (e.1 - mid.1) * ring);
                    if !h(k as i32 + 20).is_multiple_of(5) {
                        c.line(at(ends[k]), at(ends[(k + 1) % ends.len()]), 0.7, tone(k as i32 + 1));
                    }
                }
            }
            return Some(c);
        }
        tile::VENT => {
            let mut c = Canvas::new(18, 10);
            c.poly(
                &[(1.0, 10.0), (4.0, 4.0), (7.0, 2.4), (11.5, 2.4), (14.0, 5.0), (17.0, 10.0)],
                [96, 72, 78],
            );
            c.poly(&[(3.4, 10.0), (6.0, 5.0), (8.0, 10.0)], [122, 92, 88]);
            let mut c = c.finish(1.6, true);
            c.lit(230).oval(9.2, 3.2, 2.6, 1.0, [255, 150, 70]).lit(120);
            c.line((9.0, 4.0), (8.0 + r(4, 3), 8.6), 0.8, [220, 96, 50]);
            c
        }
        tile::SALTSPIRE => {
            let mut c = Canvas::new(16, 22);
            for k in 0..3 {
                let x = 3.6 + k as f32 * 4.4;
                let top = [9.0, 2.0, 11.0][k as usize] + r(k, 4);
                let w = 2.2 + (k % 2) as f32;
                let tone = mix(col, [196, 170, 188], (k * 2 % 3) as f32 * 0.3);
                c.poly(
                    &[(x - w, 22.0), (x - w, top + 3.0), (x, top), (x + w, top + 2.0), (x + w, 22.0)],
                    tone,
                );
                c.poly(
                    &[(x - w, 22.0), (x - w, top + 3.0), (x - 0.4, top + 1.4), (x - 0.4, 22.0)],
                    [255, 248, 244],
                );
            }
            c.finish(1.4, true)
        }
        tile::THREADPOD => {
            let mut c = Canvas::new(14, 18);
            c.line((7.0, 0.0), (7.0, 6.0), 1.0, [170, 156, 186]);
            c.lit(70).oval(7.0, 11.0, 4.0 + r(2, 2) * 0.6, 5.4, col).lit(0);
            for k in 0..3 {
                let y = 8.0 + k as f32 * 2.6;
                c.line((3.4, y + 1.0), (10.6, y - 0.6), 0.8, [184, 160, 206]);
            }
            c.finish(1.8, true)
        }
        tile::STONEFERN => {
            let mut c = Canvas::new(18, 16);
            for k in 0..5 {
                let lean = (k as f32 - 2.0) * 3.2 + r(k, 3) - 1.0;
                let tip = (9.0 + lean, 3.0 + (k as f32 - 2.0).abs() * 2.2 + r(k + 5, 3));
                let tone = mix(col, [84, 92, 78], (k % 2) as f32 * 0.4);
                c.line((9.0, 16.0), tip, 1.2, tone);
                for q in 1..4 {
                    let u = q as f32 / 4.0;
                    let p = (9.0 + (tip.0 - 9.0) * u, 16.0 + (tip.1 - 16.0) * u);
                    c.line(
                        (p.0 - 1.8, p.1 - 1.0),
                        (p.0 + 1.8, p.1 - 1.0),
                        0.8,
                        mix(tone, [214, 210, 150], 0.2),
                    );
                }
            }
            return Some(c);
        }
        tile::REED => {
            let mut c = Canvas::new(16, 24);
            for k in 0..6 {
                let x = 2.0 + k as f32 * 2.4 + r(k, 2);
                let top = 3.0 + r(k + 8, 9);
                let tone = mix(col, [98, 104, 62], (k % 3) as f32 * 0.25);
                c.line((x, 24.0), (x + r(k + 3, 4) - 1.5, top), 1.1, tone);
                if k % 2 == 0 {
                    c.line(
                        (x + r(k + 3, 4) - 1.5, top),
                        (x + r(k + 3, 4) - 1.5, top + 4.0),
                        2.2,
                        [112, 70, 48],
                    );
                }
            }
            return Some(c);
        }
        tile::RAIL if v < 2 => {
            let mut c = Canvas::new(16, 5);
            for x in [2, 9] {
                c.rect(x, 3, 4, 2, mix(PLANK, INK, 0.35));
            }
            c.rect(0, 1, 16, 2, OLD_IRON).rect(0, 1, 16, 1, mix(OLD_IRON, [255, 230, 210], 0.35));
            if v == 1 {
                c.rect(6, 1, 2, 2, [92, 62, 58]);
            }
            return Some(c);
        }
        // Full first, then as it stands once somebody has emptied it.
        tile::CART if v < 2 => {
            let mut c = Canvas::new(30, 22);
            if one {
                c.oval(10.0, 7.4, 5.0, 3.6, [112, 104, 122]).oval(18.0, 6.4, 5.4, 4.2, [130, 122, 138]);
                c.oval(14.0, 6.0, 1.6, 1.4, [226, 142, 92]).oval(20.4, 5.6, 1.4, 1.2, [206, 226, 240]);
            }
            c.poly(&[(2.0, 8.0), (28.0, 8.0), (24.6, 17.0), (5.4, 17.0)], OLD_IRON);
            c.rect(2, 8, 26, 2, mix(OLD_IRON, [255, 220, 190], 0.3));
            c.line((10.0, 10.0), (11.0, 16.0), 1.0, [86, 64, 62]).line(
                (20.0, 10.0),
                (19.0, 16.0),
                1.0,
                [86, 64, 62],
            );
            c.oval(9.0, 18.4, 3.0, 3.0, [84, 80, 94]).oval(21.0, 18.4, 3.0, 3.0, [84, 80, 94]);
            c.oval(9.0, 18.4, 1.0, 1.0, IRON).oval(21.0, 18.4, 1.0, 1.0, IRON);
            c.finish(1.8, true)
        }
        // Broken, then mended.
        tile::LIFT if v < 2 => {
            let mut c = Canvas::new(32, 38);
            let beam = mix(PLANK, INK, if one { 0.3 } else { 0.0 });
            c.rect(3, 3, 3, 34, beam).rect(26, 3, 3, 34, beam).rect(2, 2, 28, 3, beam);
            c.oval(16.0, 5.0, 3.4, 3.4, IRON).oval(16.0, 5.0, 1.2, 1.2, INK);
            if one {
                // The deck hangs from what is left of the rope.
                c.line((16.0, 8.0), (14.0, 15.0), 1.0, [170, 140, 90]);
                c.poly(&[(6.0, 35.0), (25.0, 29.0), (26.0, 32.0), (7.0, 38.0)], mix(PLANK, INK, 0.2));
            } else {
                c.line((16.0, 8.0), (7.0, 34.0), 0.9, [214, 186, 124]).line(
                    (16.0, 8.0),
                    (25.0, 34.0),
                    0.9,
                    [214, 186, 124],
                );
                c.rect(5, 33, 22, 4, PLANK).rect(5, 33, 22, 1, mix(PLANK, [255, 226, 180], 0.3));
                c.rect(4, 34, 2, 3, [214, 130, 84]).rect(26, 34, 2, 3, [214, 130, 84]);
            }
            c.finish(1.6, true)
        }
        // Still, then awake.
        tile::CALLSTONE | tile::LIGHTSTONE if v < 2 => {
            let mut c = Canvas::new(18, 26);
            let rock: Rgb = if t == tile::CALLSTONE { [92, 98, 132] } else { [120, 108, 104] };
            c.poly(&[(2.0, 26.0), (3.4, 8.0), (7.0, 1.4), (12.0, 2.4), (15.0, 9.0), (16.0, 26.0)], rock);
            let mut c = c.finish(2.6, true);
            let (lit, ink) = if one { (30, mix(col, rock, 0.55)) } else { (255, col) };
            c.lit(lit);
            if t == tile::CALLSTONE {
                // An ear: ripples round a point.
                for q in [2.0, 4.4] {
                    for a in 0..12 {
                        let (s, k) = (a as f32 * 0.42 - 2.3).sin_cos();
                        c.oval(8.0 + k * q, 12.0 + s * q, 0.6, 0.6, ink);
                    }
                }
                c.oval(8.0, 12.0, 0.9, 0.9, ink);
            } else {
                // An eye, shut until it sees a light.
                c.poly(&[(4.4, 12.0), (9.0, 9.2), (13.6, 12.0), (9.0, 14.8)], ink);
                if one {
                    c.lit(0).line((4.4, 12.0), (13.6, 12.0), 1.4, mix(rock, INK, 0.6));
                } else {
                    c.oval(9.0, 12.0, 1.6, 1.8, [255, 255, 240]);
                }
            }
            c
        }
        tile::SPYGLASS if one => {
            let mut c = Canvas::new(24, 24);
            c.line((11.0, 13.0), (5.0, 24.0), 1.6, PLANK).line((11.0, 13.0), (17.0, 24.0), 1.6, PLANK);
            c.line((11.0, 13.0), (11.0, 23.0), 1.4, mix(PLANK, INK, 0.3));
            c.line((3.0, 14.6), (13.0, 9.6), 3.4, BRASS).line(
                (12.0, 10.0),
                (20.0, 6.0),
                4.8,
                mix(BRASS, INK, 0.12),
            );
            c.line((19.4, 3.8), (21.4, 8.2), 1.6, [255, 226, 150]);
            let mut c = c.finish(1.8, true);
            c.lit(90).line((21.6, 4.8), (22.4, 6.8), 1.2, [170, 226, 255]);
            c
        }
        tile::SKYBLOOM => {
            let mut c = Canvas::new(16, 18);
            for k in 0..2 + v % 2 {
                let x = 4.0 + k as f32 * 4.2;
                let y = 6.0 + r(k, 5);
                c.lit(0).line((x + 1.0, 18.0), (x, y), 1.0, [96, 150, 156]);
                c.lit(190);
                for a in 0..5 {
                    let (s, q) = (a as f32 * 1.257 - FRAC_PI_2).sin_cos();
                    c.oval(x + q * 2.0, y + s * 2.0, 1.4, 1.4, col);
                }
                c.oval(x, y, 1.0, 1.0, [255, 250, 220]);
            }
            return Some(c);
        }
        _ => return None,
    };
    Some(c)
}

pub fn icon(id: ItemId) -> Option<Canvas> {
    let mut c = Canvas::new(16, 16);
    let _ = item_def(id);
    match id {
        item::HARKSTONE => {
            c.lit(120).poly(&[(3.0, 10.0), (6.0, 3.0), (9.0, 1.4), (11.0, 7.0), (8.0, 14.6)], [86, 200, 184]);
            c.poly(&[(8.6, 14.6), (10.6, 6.6), (13.6, 8.0), (12.6, 13.0)], [58, 150, 152]);
            c.poly(&[(6.4, 4.0), (8.6, 2.4), (8.0, 12.0)], [190, 255, 236]);
        }
        item::SALT => {
            c.poly(&[(1.0, 14.0), (5.0, 8.0), (8.0, 6.0), (11.6, 8.6), (15.0, 14.0)], [236, 226, 226]);
            c.rect(5, 9, 3, 3, [255, 252, 248]).rect(9, 11, 3, 2, [212, 196, 206]).rect(
                7,
                6,
                2,
                2,
                [255, 255, 255],
            );
        }
        item::SKYBLOOM => {
            c.line((8.0, 15.0), (8.0, 8.0), 1.2, [96, 150, 156]).lit(150);
            for a in 0..5 {
                let (s, q) = (a as f32 * 1.257 - FRAC_PI_2).sin_cos();
                c.oval(8.0 + q * 3.4, 6.6 + s * 3.4, 2.2, 2.2, [140, 200, 255]);
            }
            c.oval(8.0, 6.6, 1.6, 1.6, [255, 250, 220]);
        }
        item::SALT_MEAT => {
            c.poly(
                &[(2.0, 5.0), (7.0, 2.4), (13.0, 4.6), (14.4, 9.0), (10.0, 13.6), (4.0, 12.6)],
                [176, 84, 72],
            );
            c.line((4.0, 6.4), (11.6, 11.0), 1.4, [232, 190, 170]).line(
                (7.0, 4.4),
                (12.6, 7.6),
                1.0,
                [232, 190, 170],
            );
            for (x, y) in [(5, 9), (8, 5), (11, 9), (8, 11), (12, 6), (4, 6)] {
                c.px(x, y, [255, 252, 248]);
            }
        }
        _ => return None,
    }
    Some(c.finish(1.4, true))
}

/// Creature frames: 0..4 as it moves, from 4 on at rest for those that `rests` names.
pub fn mob(name: &str, f: i32) -> Option<Canvas> {
    let rest = f >= 4;
    let ph = (f % 4) as f32 * FRAC_PI_2;
    let (s, k) = (ph.sin(), ph.cos());
    let legs = |c: &mut Canvas, xs: &[f32], y: f32, bottom: f32, w: f32, col: Rgb| {
        for (i, x) in xs.iter().enumerate() {
            let d = if i % 2 == 0 { s } else { -s } * 2.2;
            c.line((*x, y), (*x + d, bottom), w, col);
        }
    };
    let eye = |c: &mut Canvas, x: f32, y: f32, col: Rgb| {
        c.lit(255).oval(x, y, 1.1, 1.2, col).lit(0);
    };
    let c = match name {
        // A bundle of wound thread with long fingers. At rest it is only a bundle.
        "tetherling" => {
            let mut c = Canvas::new(22, 22);
            let (a, b): (Rgb, Rgb) = ([150, 124, 170], [198, 178, 214]);
            if !rest {
                for i in 0..4 {
                    let side = if i < 2 { -1.0 } else { 1.0 };
                    let y = 11.0 + (i % 2) as f32 * 3.0;
                    let tip = (11.0 + side * (8.6 + s * (i % 2) as f32), y + 6.0 + k * side);
                    c.line((11.0, y), (11.0 + side * 6.4, y - 2.4), 1.3, a);
                    c.line((11.0 + side * 6.4, y - 2.4), tip, 1.2, a);
                }
            }
            c.line((11.0, 0.0), (11.0, 6.0), 1.2, b).oval(11.0, 11.4, 5.4, 6.0, a);
            for i in 0..4 {
                let y = 7.6 + i as f32 * 2.5;
                c.line((6.0, y + 1.4), (16.0, y - 0.8), 1.0, b);
            }
            let mut c = c.finish(2.0, true);
            for (x, y) in [(9.0, 13.0), (13.0, 13.0), (11.0, 15.4)] {
                eye(&mut c, x, y, if rest { [150, 90, 110] } else { [255, 120, 150] });
            }
            c
        }
        // A walking salt block. Shut it is all shell, open it shows what it is made of.
        "brinewalker" => {
            let mut c = Canvas::new(28, 20);
            let (shell, pale): (Rgb, Rgb) = ([206, 178, 188], [246, 232, 230]);
            legs(&mut c, &[7.0, 11.0, 17.0, 21.0], 14.0, 19.4, 1.8, [152, 96, 104]);
            if !rest {
                c.oval(14.0, 13.0, 8.6, 4.4, [206, 90, 92]).oval(20.0, 12.6, 3.8, 3.2, [226, 116, 106]);
                c.line((22.0, 13.0), (26.6, 10.0 + s), 2.0, [226, 116, 106]);
                c.poly(&[(25.0, 11.0 + s), (27.6, 6.6 + s), (28.0, 11.4 + s)], TUSK);
            }
            let lift = if rest { 0.0 } else { 4.4 };
            let roof = |x: f32, y: f32| (x, y - lift * (1.0 - (x - 3.0) / 34.0) * 0.8);
            c.poly(
                &[
                    roof(2.0, 15.0),
                    roof(4.0, 8.0),
                    roof(9.0, 4.6),
                    roof(18.0, 4.6),
                    roof(24.0, 8.4),
                    roof(25.6, 15.0),
                ],
                shell,
            );
            c.poly(
                &[roof(5.0, 8.6), roof(9.4, 5.6), roof(13.0, 5.6), roof(10.0, 14.0), roof(4.6, 14.0)],
                pale,
            );
            c.poly(
                &[roof(15.0, 5.6), roof(18.0, 5.6), roof(21.6, 9.0), roof(17.0, 13.6)],
                mix(shell, pale, 0.5),
            );
            let mut c = c.finish(2.2, true);
            if rest {
                c.line((3.0, 15.4), (25.0, 15.4), 1.0, [110, 70, 84]);
            } else {
                eye(&mut c, 20.6, 11.4, [255, 236, 150]);
                eye(&mut c, 23.0, 12.0, [255, 236, 150]);
            }
            c
        }
        "stumpling" => {
            let mut c = Canvas::new(22, 22);
            let bark: Rgb = [116, 90, 78];
            if rest {
                c.poly(
                    &[(3.0, 22.0), (5.0, 17.0), (5.6, 8.0), (16.4, 8.0), (17.0, 17.0), (19.4, 22.0)],
                    bark,
                );
                c.oval(11.0, 8.0, 5.6, 2.4, [176, 148, 116]);
                let mut c = c.finish(1.8, true);
                c.oval(11.0, 8.0, 3.0, 1.2, [140, 112, 88]).oval(11.0, 8.0, 1.2, 0.5, [112, 86, 70]);
                for (x, y) in [(8, 13), (13, 12), (10, 17), (14, 17)] {
                    c.px(x, y, mix(bark, INK, 0.5));
                }
                return Some(c);
            }
            legs(&mut c, &[6.0, 10.0, 14.0, 17.0], 15.0, 21.6, 1.8, [92, 70, 64]);
            c.poly(&[(4.0, 17.0), (5.0, 5.0 - k * 0.5), (17.0, 5.0 + k * 0.5), (18.4, 17.0)], bark);
            c.oval(11.0, 5.0, 6.0, 2.4, [176, 148, 116]);
            c.poly(&[(6.6, 11.0), (17.8, 11.0), (17.0, 15.4), (12.0, 16.4), (7.0, 15.0)], [46, 26, 34]);
            let mut c = c.finish(1.8, true);
            for i in 0..4 {
                let x = 8.0 + i as f32 * 2.6;
                c.poly(&[(x - 1.0, 11.0), (x + 1.0, 11.0), (x, 13.4)], TUSK);
            }
            eye(&mut c, 12.0, 8.6, [255, 206, 96]);
            eye(&mut c, 16.0, 8.6, [255, 206, 96]);
            c
        }
        "gnawer" => {
            let mut c = Canvas::new(26, 15);
            let fur: Rgb = [122, 92, 80];
            c.line((6.0, 9.0), (0.8, 5.0 + s * 2.0), 1.2, [206, 150, 138]);
            legs(&mut c, &[8.0, 11.0, 16.0, 18.0], 10.0, 14.4, 1.8, [92, 68, 66]);
            c.oval(11.0, 8.6 + k * 0.4, 6.6, 4.2, fur).oval(18.6, 7.6, 4.0, 3.2, mix(fur, TUSK, 0.12));
            c.poly(&[(20.0, 6.0), (25.0, 9.0), (20.0, 10.4)], mix(fur, TUSK, 0.2));
            c.oval(17.0, 3.8, 2.2, 2.4, [206, 150, 138]);
            let mut c = c.finish(1.8, true);
            c.rect(22, 10, 1, 3, TUSK).rect(24, 10, 1, 3, TUSK).rect(24, 8, 1, 1, INK);
            eye(&mut c, 20.0, 6.8, [255, 226, 130]);
            c
        }
        // Your own outline, a little late.
        "latecomer" => {
            let mut c = Canvas::new(20, 32);
            let (dark, rim): (Rgb, Rgb) = ([38, 34, 58], [104, 98, 150]);
            legs(&mut c, &[8.0, 12.0], 20.0, 31.4, 2.6, dark);
            c.poly(&[(5.0, 12.0), (14.6, 11.0), (15.6, 24.0), (12.0, 22.0), (9.6, 25.0), (5.0, 23.0)], dark);
            c.line((13.0, 13.0), (17.4, 20.0 + s * 1.6), 2.0, dark).line(
                (6.4, 13.0),
                (3.6, 20.0 - s * 1.6),
                2.0,
                dark,
            );
            c.oval(10.4, 7.0, 4.6, 5.0, dark);
            let mut c = c.finish(1.8, true);
            c.lit(70).line((14.8, 4.6), (15.2, 9.0), 0.9, rim).line((15.0, 12.0), (15.8, 22.0), 0.8, rim);
            // It carries a light too. It does not help.
            c.lit(255).oval(17.6, 21.6 + s * 1.6, 1.5, 1.8, [186, 206, 255]).oval(
                12.4,
                7.0,
                0.8,
                1.2,
                [220, 230, 255],
            );
            c
        }
        "burrower" => {
            let mut c = Canvas::new(30, 26);
            let (hide, plate): (Rgb, Rgb) = ([150, 104, 84], [196, 150, 112]);
            for i in 0..5 {
                let u = i as f32;
                c.oval(
                    5.0 + u * 3.6,
                    17.0 - u * 1.4 + (ph + u).sin() * 0.8,
                    4.4 + u * 0.5,
                    4.6 + u * 0.5,
                    hide,
                );
                c.line((4.0 + u * 3.6, 13.0 - u * 1.6), (6.6 + u * 3.6, 20.0 - u), 1.6, plate);
            }
            for (dy, open) in [(-1.0, -1.6), (1.0, 1.6)] {
                let o = open * (1.0 + k * 0.4);
                c.poly(
                    &[(20.0, 11.0 + dy * 5.0), (29.0, 11.0 + o * 3.4), (26.0, 11.0 + o), (21.0, 11.0)],
                    plate,
                );
                c.poly(&[(25.0, 11.0 + o * 2.6), (28.8, 11.0 + o * 3.2), (26.4, 11.0 + o * 0.6)], TUSK);
            }
            c.oval(21.0, 11.0, 2.4, 2.8, [84, 30, 44]);
            c.line((9.0, 21.0), (7.0 - s, 25.6), 2.0, plate).line((15.0, 19.0), (15.0 + s, 25.0), 2.0, plate);
            let mut c = c.finish(2.2, true);
            eye(&mut c, 18.0, 7.8, [255, 170, 90]);
            c
        }
        "wayfly" => {
            let mut c = Canvas::new(16, 14);
            let up = [-4.0, 0.0, 3.0, 0.0][(f % 4) as usize];
            c.lit(90).poly(&[(7.0, 7.0), (2.0, 4.0 + up), (4.0, 9.0 + up * 0.4)], [206, 240, 206]);
            c.poly(&[(9.0, 7.0), (14.0, 4.0 + up), (12.0, 9.0 + up * 0.4)], [206, 240, 206]);
            c.lit(0).oval(8.0, 6.6, 1.6, 2.2, [70, 84, 70]).lit(255).oval(
                8.0,
                10.0,
                2.2,
                2.6,
                [190, 255, 150],
            );
            c
        }
        "rustback" => {
            let mut c = Canvas::new(26, 20);
            let (body, plate): (Rgb, Rgb) = ([98, 74, 74], [190, 104, 60]);
            c.line((7.0, 13.0), (4.0 - s, 19.4), 3.2, body).line((18.0, 13.0), (20.0 + s, 19.4), 2.6, body);
            c.oval(12.0, 12.0, 8.6, 5.4, body).oval(21.0, 11.6, 3.8, 3.4, mix(body, TUSK, 0.15));
            for i in 0..4 {
                let x = 5.0 + i as f32 * 4.2;
                let y = 6.6 - (i as f32 - 1.5).abs() * -0.8;
                c.poly(
                    &[(x - 3.0, y + 4.0), (x - 1.0, y - 3.0), (x + 3.0, y - 2.0), (x + 3.4, y + 4.4)],
                    plate,
                );
                c.line((x - 1.0, y - 2.4), (x + 2.6, y - 1.6), 1.0, [240, 170, 110]);
            }
            let mut c = c.finish(2.2, true);
            for (x, y) in [(14, 6), (8, 7), (15, 7)] {
                c.px(x, y, [110, 176, 156]);
            }
            eye(&mut c, 22.0, 10.6, [255, 214, 120]);
            c
        }
        "old_sleeper" => {
            let mut c = Canvas::new(56, 44);
            let (fur, moss): (Rgb, Rgb) = ([104, 94, 96], [98, 132, 82]);
            if rest {
                // One breath from empty to full: the back rises, the head stays where it lies.
                let b = (f - 4) as f32;
                c.oval(27.0, 31.0 - b * 0.5, 24.0, 13.0 + b * 0.5, fur).oval(
                    42.0,
                    34.0,
                    11.0,
                    8.6,
                    mix(fur, TUSK, 0.08),
                );
                c.oval(22.0, 21.0 - b, 15.0, 4.4, moss).oval(
                    33.0,
                    22.4 - b,
                    7.0,
                    3.0,
                    mix(moss, [170, 190, 110], 0.3),
                );
                c.oval(38.0, 41.0, 8.0, 3.0, mix(fur, INK, 0.2)).oval(
                    14.0,
                    41.4,
                    8.0,
                    2.8,
                    mix(fur, INK, 0.2),
                );
                c.poly(&[(47.0, 34.0), (54.0, 27.0), (51.0, 37.0)], TUSK);
                let mut c = c.finish(3.4, true);
                c.line((40.0, 32.0), (44.6, 33.0), 1.4, INK);
                return Some(c);
            }
            c.line((14.0, 28.0), (12.0 + s * 3.0, 43.0), 8.0, mix(fur, INK, 0.25));
            c.line((32.0, 28.0), (34.0 - s * 3.0, 43.0), 8.0, mix(fur, INK, 0.25));
            c.oval(23.0, 21.0 + k * 0.6, 19.0, 14.0, fur).oval(
                42.0,
                19.0 + k,
                11.0,
                9.6,
                mix(fur, TUSK, 0.08),
            );
            c.oval(20.0, 9.0 + k * 0.6, 13.0, 4.4, moss).oval(
                31.0,
                10.6,
                6.0,
                3.0,
                mix(moss, [170, 190, 110], 0.3),
            );
            c.line((36.0, 25.0), (44.0 + s * 2.0, 38.0), 6.4, fur);
            c.poly(&[(38.0, 21.0 + k), (54.0, 20.0 + k), (52.0, 28.0 + k), (41.0, 28.0 + k)], [66, 30, 40]);
            c.poly(&[(48.0, 22.0 + k), (55.6, 11.0 + k), (53.0, 25.0 + k)], TUSK);
            c.poly(&[(36.0, 14.0 + k), (33.0, 6.0 + k), (41.0, 10.0 + k)], fur);
            let mut c = c.finish(3.4, true);
            for i in 0..4 {
                let x = 41.0 + i as f32 * 3.2;
                c.poly(&[(x - 1.2, 21.4 + k), (x + 1.2, 21.4 + k), (x, 24.4 + k)], TUSK);
            }
            c.lit(255).oval(44.6, 15.6 + k, 2.0, 1.6, [255, 176, 80]).lit(0);
            c
        }
        "heathfox" => {
            let mut c = Canvas::new(28, 18);
            let fur: Rgb = [176, 98, 92];
            c.oval(5.4, 7.0 + s, 5.0, 2.8, fur).oval(2.2, 6.0 + s, 2.0, 1.8, TUSK);
            legs(&mut c, &[10.0, 12.6, 18.0, 20.0], 11.0, 17.4, 1.7, [76, 50, 62]);
            c.oval(14.4, 9.8 + k * 0.4, 6.4, 3.6, fur).oval(21.6, 7.0, 3.4, 3.0, fur);
            c.poly(&[(23.0, 6.0), (27.6, 8.6), (22.0, 10.0)], TUSK);
            c.poly(&[(19.0, 5.6), (18.8, 0.6), (21.6, 3.8)], fur)
                .poly(&[(22.0, 4.4), (23.4, 0.4), (24.4, 5.0)], fur);
            let mut c = c.finish(1.8, true);
            c.rect(27, 8, 1, 1, INK).rect(22, 6, 1, 1, [255, 230, 140]).rect(22, 7, 1, 1, INK);
            c
        }
        // Low in the reeds with more of them on its back.
        "reedback" => {
            let mut c = Canvas::new(28, 22);
            let hide: Rgb = [104, 110, 72];
            let sink = if rest { 4.0 } else { 0.0 };
            for i in 0..7 {
                let x = 5.0 + i as f32 * 2.3;
                let top = 2.0 + (i * 5 % 7) as f32 * 0.8 + sink;
                c.line((x, 14.0 + sink), (x + if i % 2 == 0 { 1.0 } else { -1.0 }, top), 1.1, [172, 156, 90]);
                if i % 3 == 0 {
                    c.line((x + 0.6, top), (x + 0.6, top + 3.4), 2.0, [116, 74, 50]);
                }
            }
            if rest {
                c.oval(13.0, 20.6, 11.0, 4.0, [96, 104, 70]);
                c.oval(20.0, 20.0, 4.0, 2.6, [110, 116, 78]);
                return Some(c.finish(1.6, true));
            }
            legs(&mut c, &[7.0, 11.0, 16.0, 19.0], 16.0, 21.6, 2.2, mix(hide, INK, 0.3));
            c.oval(12.0, 15.0, 9.0, 4.4, hide);
            c.poly(&[(17.0, 12.0), (27.4, 13.0 - k * 0.8), (27.0, 15.0), (18.0, 15.6)], hide);
            c.poly(&[(17.0, 15.6), (26.6, 15.6 + k), (25.0, 18.0 + k), (17.0, 18.4)], mix(hide, TUSK, 0.25));
            let mut c = c.finish(1.8, true);
            for i in 0..3 {
                c.rect(20 + i * 2, 14, 1, 2, TUSK);
            }
            eye(&mut c, 19.4, 11.8, [255, 206, 90]);
            c
        }
        "cragram" => {
            let mut c = Canvas::new(28, 24);
            let wool: Rgb = [176, 178, 188];
            legs(&mut c, &[8.0, 11.0, 17.0, 20.0], 15.0, 23.4, 2.0, [82, 76, 90]);
            c.oval(13.0, 12.6 + k * 0.4, 8.0, 5.8, wool).oval(
                8.0,
                11.0,
                4.0,
                3.6,
                mix(wool, [255, 255, 255], 0.25),
            );
            c.oval(21.6, 9.0, 3.6, 4.0, [104, 96, 108]);
            let mut c = c.finish(2.2, true);
            // Horns of banded stone, curled right round.
            for i in 0..11 {
                let a = -2.0 + i as f32 * 0.46;
                let q = 5.0 - i as f32 * 0.22;
                let (y, x) = a.sin_cos();
                c.oval(
                    19.0 + x * q,
                    8.4 + y * q,
                    1.5,
                    1.5,
                    if i % 3 == 2 { [122, 104, 96] } else { [206, 188, 160] },
                );
            }
            eye(&mut c, 23.0, 8.4, [255, 220, 130]);
            c
        }
        "ashling" => {
            let mut c = Canvas::new(18, 20);
            let ash: Rgb = [84, 78, 88];
            legs(&mut c, &[6.0, 11.0], 13.0, 19.4, 2.2, [60, 54, 66]);
            c.oval(9.0, 11.0, 5.6, 5.4, ash);
            for i in 0..4 {
                let x = 4.0 + i as f32 * 3.2;
                let t = [3.0, 0.8, 1.6, 3.4][i as usize] + s * (i % 2) as f32;
                c.poly(&[(x - 1.6, 8.0), (x, t), (x + 1.8, 7.6)], mix(ash, INK, 0.2));
            }
            let mut c = c.finish(2.0, true);
            c.lit(220).line((5.6, 12.0), (8.0, 14.4), 0.9, [255, 130, 60]).line(
                (8.0, 14.4),
                (7.0, 16.0),
                0.9,
                [255, 130, 60],
            );
            c.line((12.0, 14.0), (13.4, 12.0), 0.9, [255, 130, 60]).lit(0);
            eye(&mut c, 9.6, 9.4, [255, 214, 110]);
            eye(&mut c, 13.0, 9.6, [255, 214, 110]);
            c
        }
        _ => return None,
    };
    debug_assert!(ph < PI * 2.0);
    Some(c)
}
