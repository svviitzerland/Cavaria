//! Paintings for machines and what comes off the Mixing Table. Frames are states: `v` 1 is lit, pulled or
//! pressed. Fuse and Wire are drawn as a knot and an arm for every side they join.
use super::canvas::{Canvas, Rgb, mix};
use crate::sim::db::{ItemId, TileId, item, tile, tile_def};

const WOOD: Rgb = [150, 102, 62];
const DARK: Rgb = [84, 60, 48];
const IRON: Rgb = [142, 146, 166];
const BRASS: Rgb = [226, 178, 90];
const HOT: Rgb = [255, 206, 110];

/// Frames of a Belt and of a Drill's bit.
pub const TURNS: i32 = 4;

pub fn object(t: TileId, v: i32) -> Option<Canvas> {
    let col = tile_def(t).color;
    let on = v == 1;
    let mut c = Canvas::new(16, 16);
    let frames = match t {
        tile::FUSE | tile::CHIMEWIRE => 5,
        tile::BELT => TURNS,
        tile::DRILL => TURNS,
        tile::PULSELAMP
        | tile::PULSELAMP_ON
        | tile::FUNNEL
        | tile::SPRING
        | tile::ECHOGATE
        | tile::MIXSTONE => 1,
        tile::BLASTKEG | tile::LEVER | tile::PLATE | tile::EARSTONE | tile::SUNSTONE | tile::MUTER => 2,
        _ => return None,
    };
    if v >= frames {
        return None;
    }
    match t {
        tile::BLASTKEG => {
            // Red sticks in a row, a white band round them that says what it is.
            let red = if on { mix(col, [255, 230, 200], 0.5) } else { col };
            for k in 0..4 {
                c.rect(k * 4, 3, 4, 13, if k % 2 == 0 { red } else { mix(red, [60, 10, 20], 0.22) });
            }
            let mut c = c.finish(1.0, true);
            c.rect(0, 6, 16, 7, [240, 234, 222]);
            for (x, rows) in [(1, [7, 2, 2, 2, 2]), (6, [5, 7, 7, 7, 5]), (11, [7, 2, 2, 2, 2])] {
                for (y, bits) in rows.into_iter().enumerate() {
                    for b in (0..3).filter(|b| bits >> (2 - b) & 1 == 1) {
                        c.px(x + b, 7 + y as i32, [44, 30, 38]);
                    }
                }
            }
            c.line((8.0, 3.0), (9.4, 0.6), 1.2, [206, 184, 140]);
            if on {
                c.lit(255).oval(9.6, 1.2, 1.8, 1.4, HOT);
            }
            return Some(c);
        }
        tile::FUSE | tile::CHIMEWIRE => {
            let (thick, tone) = if t == tile::FUSE { (1.8, col) } else { (1.6, col) };
            let ends = [(8.0, 8.0), (16.0, 8.0), (0.0, 8.0), (8.0, 16.0), (8.0, 0.0)][v as usize];
            if v == 0 {
                c.oval(8.0, 8.0, 1.9, 1.9, tone);
                return Some(c.finish(1.0, true));
            }
            c.line((8.0, 8.0), ends, thick + 1.4, mix(tone, [30, 20, 30], 0.7));
            c.line((8.0, 8.0), ends, thick, tone);
            return Some(c);
        }
        tile::LEVER => {
            c.rect(4, 12, 8, 4, [128, 128, 148]);
            let top = if on { (12.6, 4.0) } else { (3.4, 4.0) };
            c.line((8.0, 12.5), top, 1.8, WOOD).oval(
                top.0,
                top.1,
                1.9,
                1.9,
                if on { HOT } else { [186, 74, 62] },
            );
        }
        tile::PLATE => {
            let y = if on { 14 } else { 13 };
            c.rect(1, 15, 14, 1, [96, 96, 114]).rect(2, y, 12, 2, col);
        }
        tile::EARSTONE => {
            // A stone shaped like an ear.
            c.poly(
                &[(4.0, 16.0), (3.0, 7.0), (6.0, 2.0), (11.0, 1.6), (13.4, 6.0), (11.4, 11.0), (11.0, 16.0)],
                col,
            );
            let mut c = c.finish(1.6, true);
            let inner = if on { [220, 236, 255] } else { mix(col, [30, 30, 70], 0.55) };
            c.lit(if on { 230 } else { 0 });
            c.line((6.0, 9.0), (7.0, 5.0), 1.2, inner).line((7.0, 5.0), (10.4, 5.4), 1.2, inner);
            c.line((10.4, 5.4), (9.0, 9.6), 1.2, inner).line((9.0, 9.6), (8.4, 12.4), 1.2, inner);
            return Some(c);
        }
        tile::SUNSTONE => {
            c.rect(3, 13, 10, 3, [128, 122, 140]).oval(
                8.0,
                7.6,
                4.0,
                4.0,
                if on { col } else { [140, 130, 120] },
            );
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let (s, o) = a.sin_cos();
                c.line((8.0 + o * 5.2, 7.6 + s * 5.2), (8.0 + o * 7.0, 7.6 + s * 7.0), 1.1, BRASS);
            }
            if on {
                c.lit(200).oval(8.0, 7.6, 2.6, 2.6, [255, 240, 190]);
            }
        }
        tile::MUTER => {
            // A horn stopped with felt. The arrow is where the signal goes.
            c.rect(1, 4, 9, 8, col)
                .poly(&[(10.0, 3.0), (15.0, 8.0), (10.0, 13.0)], if on { HOT } else { IRON });
            c.rect(3, 6, 5, 4, mix(col, [30, 24, 40], 0.5));
        }
        tile::PULSELAMP | tile::PULSELAMP_ON => {
            c.rect(5, 0, 6, 2, DARK).rect(4, 13, 8, 2, DARK);
            if t == tile::PULSELAMP_ON {
                c.lit(255).oval(8.0, 7.6, 4.6, 5.4, [255, 236, 178]);
            } else {
                c.oval(8.0, 7.6, 4.6, 5.4, [150, 152, 164]).oval(6.6, 5.6, 1.4, 1.8, [206, 210, 220]);
            }
        }
        tile::DRILL => {
            // Points right. The bit turns with the frames.
            c.rect(0, 3, 9, 10, col).rect(1, 5, 5, 6, mix(col, [60, 40, 40], 0.45));
            c.poly(&[(9.0, 3.0), (16.0, 8.0), (9.0, 13.0)], IRON);
            let mut c = c.finish(1.4, true);
            for k in 0..3 {
                let x = 9.6 + (k as f32 * 2.0 + v as f32 * 0.5) % 6.0;
                let r = (16.0 - x) * 0.62;
                c.line((x, 8.0 - r), (x + 1.0, 8.0 + r), 0.9, [84, 86, 108]);
            }
            let a = v as f32 * 0.4;
            c.oval(3.6, 8.0, 2.2, 2.2, BRASS).line(
                (3.6 - a.cos() * 2.0, 8.0 - a.sin() * 2.0),
                (3.6 + a.cos() * 2.0, 8.0 + a.sin() * 2.0),
                0.9,
                DARK,
            );
            return Some(c);
        }
        tile::BELT => {
            // Runs right.
            c.rect(0, 0, 16, 3, mix(col, [40, 30, 36], 0.35)).rect(0, 5, 16, 1, DARK);
            for k in 0..4 {
                let x = (k * 4 + v) % 16;
                c.rect(x, 0, 1, 2, mix(col, [255, 240, 210], 0.5));
            }
            c.oval(4.0, 4.6, 1.6, 1.6, BRASS).oval(12.0, 4.6, 1.6, 1.6, BRASS);
            return Some(c);
        }
        tile::FUNNEL => {
            c.poly(&[(0.6, 2.0), (15.4, 2.0), (10.4, 10.0), (10.4, 16.0), (5.6, 16.0), (5.6, 10.0)], col);
            c.oval(8.0, 2.4, 7.0, 1.6, mix(col, [40, 26, 30], 0.6)).rect(5, 11, 6, 1, BRASS);
        }
        tile::SPRING => {
            c.rect(2, 14, 12, 2, IRON);
            for k in 0..3 {
                let y = 13.0 - k as f32 * 2.0;
                c.line((4.0, y), (12.0, y - 1.4), 1.1, BRASS);
            }
            c.rect(2, 6, 12, 2, [186, 74, 62]);
        }
        tile::ECHOGATE => {
            // Two standing horns that nearly meet. The scene lights the air between them.
            let mut c = Canvas::new(26, 34);
            c.rect(1, 31, 24, 3, [96, 90, 124]);
            for s in [-1.0f32, 1.0] {
                let x = |d: f32| 13.0 + s * d;
                c.poly(&[(x(12.0), 31.0), (x(7.6), 31.0), (x(8.6), 14.0), (x(12.4), 12.0)], col);
                c.poly(
                    &[
                        (x(12.4), 13.0),
                        (x(8.6), 14.4),
                        (x(6.4), 5.6),
                        (x(2.0), 3.4),
                        (x(3.6), 0.6),
                        (x(9.6), 3.0),
                    ],
                    col,
                );
                c.rect(if s < 0.0 { 1 } else { 19 }, 21, 6, 2, BRASS);
            }
            return Some(c.finish(1.6, true));
        }
        tile::MIXSTONE => {
            let mut c = Canvas::new(20, 14);
            c.poly(&[(3.0, 14.0), (5.6, 6.0), (14.4, 6.0), (17.0, 14.0)], mix(col, [40, 40, 60], 0.25));
            c.poly(&[(0.6, 2.4), (19.4, 2.4), (16.4, 7.0), (3.6, 7.0)], col);
            let mut c = c.finish(1.6, true);
            c.oval(10.0, 3.0, 7.0, 1.5, mix(col, [24, 24, 44], 0.6));
            c.lit(170);
            for x in [6, 9, 13] {
                c.rect(x, 10, 1, 2, [150, 224, 255]);
            }
            return Some(c);
        }
        _ => return None,
    }
    Some(c.finish(1.4, true))
}

/// Things that are not machines themselves.
pub fn icon(id: ItemId) -> Option<Canvas> {
    let mut c = Canvas::new(16, 16);
    let haft = |c: &mut Canvas| {
        c.line((3.0, 13.0), (8.0, 8.0), 2.0, DARK);
    };
    match id {
        // A knot alone says little: a coil says fuse or wire.
        item::FUSE | item::CHIMEWIRE => {
            let col = tile_def(if id == item::FUSE { tile::FUSE } else { tile::CHIMEWIRE }).color;
            let dark = mix(col, [40, 24, 30], 0.45);
            for (r, tone) in [(6.0, col), (4.6, dark), (3.4, col)] {
                c.oval(7.4, 8.6, r, r * 0.86, tone);
            }
            c.oval(7.4, 8.6, 1.8, 1.5, [40, 30, 38]).line((11.6, 5.0), (14.4, 1.8), 1.4, col);
        }
        item::FLINT_STRIKER => {
            c.poly(&[(2.0, 12.6), (4.0, 7.0), (8.6, 8.0), (8.0, 13.6)], [112, 110, 130]);
            c.line((8.4, 9.4), (13.6, 4.4), 2.0, IRON).line((13.6, 4.4), (12.0, 2.0), 1.8, IRON);
            c.lit(255).oval(7.6, 5.4, 1.3, 1.3, HOT).oval(4.8, 3.6, 0.9, 0.9, HOT);
        }
        item::BRASS_GEAR => {
            for k in 0..8 {
                let (s, o) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                c.line((8.0, 8.0), (8.0 + o * 6.4, 8.0 + s * 6.4), 2.4, BRASS);
            }
            c.oval(8.0, 8.0, 4.6, 4.6, BRASS).oval(8.0, 8.0, 1.8, 1.8, DARK);
        }
        item::TORCH_CLUB => {
            haft(&mut c);
            c.line((7.5, 8.5), (11.0, 5.0), 4.0, WOOD);
            c.lit(230).oval(12.0, 4.0, 3.0, 3.0, [255, 150, 60]).oval(12.6, 3.2, 1.5, 1.6, [255, 232, 150]);
        }
        item::THORN_CLUB => {
            haft(&mut c);
            c.line((7.5, 8.5), (12.5, 3.5), 4.0, [104, 112, 66]);
            for (a, b) in [
                ((8.0, 5.6), (6.4, 3.8)),
                ((10.6, 3.2), (9.4, 1.2)),
                ((10.8, 7.8), (12.8, 9.4)),
                ((13.4, 5.2), (15.4, 6.4)),
            ] {
                c.line(a, b, 1.2, [226, 218, 190]);
            }
        }
        item::SALT_DAGGER => {
            c.line((3.0, 13.0), (5.6, 10.4), 2.0, DARK).line((4.0, 9.0), (7.0, 12.0), 1.6, [200, 170, 110]);
            c.poly(&[(5.6, 9.6), (9.4, 5.2), (11.6, 4.4), (10.8, 6.6), (6.4, 10.4)], [236, 232, 240]);
        }
        item::EMBER_SPEAR => {
            c.line((2.0, 14.0), (10.4, 5.6), 1.4, WOOD).line((9.0, 5.0), (11.0, 7.0), 1.2, BRASS);
            c.lit(180).poly(&[(9.6, 6.4), (10.2, 3.2), (14.8, 1.2), (12.8, 5.8)], [255, 130, 58]);
        }
        item::GEAR_BOW => {
            c.line((4.0, 2.0), (11.0, 4.0), 1.8, WOOD).line((11.0, 4.0), (14.0, 12.0), 1.8, WOOD);
            c.line((4.0, 2.0), (14.0, 12.0), 0.7, [226, 220, 206]);
            c.oval(11.2, 4.8, 2.6, 2.6, BRASS).oval(11.2, 4.8, 1.0, 1.0, DARK);
        }
        item::GEAR_PICK => {
            c.line((2.6, 13.4), (10.6, 5.4), 1.8, WOOD);
            c.line((5.6, 2.4), (11.4, 4.6), 2.2, [224, 134, 82]).line(
                (11.4, 4.6),
                (13.6, 10.4),
                2.2,
                [224, 134, 82],
            );
            c.oval(10.8, 5.2, 2.5, 2.5, BRASS).oval(10.8, 5.2, 0.9, 0.9, DARK);
        }
        _ => return None,
    }
    Some(c.finish(1.4, true))
}
