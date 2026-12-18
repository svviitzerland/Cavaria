//! The Cavaria wordmark and icon, painted pixel by pixel.
//!
//! One idea: the word is cut out of the mountain. Each letter is a block of lantern-lit stone,
//! carved deep, and where its top is open to the sky the grass still grows on it.
use super::canvas::{Canvas, Rgb, mix};
use crate::sim::rng::hash2;

/// Letters on a coarse grid; each cell becomes a square of art pixels.
const GLYPHS: [(char, &[&str]); 6] = [
    ('C', &[".####.", "##..##", "##....", "##....", "##....", "##....", "##..##", ".####."]),
    ('A', &[".####.", "##..##", "##..##", "##..##", "######", "##..##", "##..##", "##..##"]),
    ('V', &["##..##", "##..##", "##..##", "##..##", "##..##", "##..##", ".####.", "..##.."]),
    ('R', &["#####.", "##..##", "##..##", "#####.", "####..", "##.##.", "##..##", "##..##"]),
    ('I', &["####", ".##.", ".##.", ".##.", ".##.", ".##.", ".##.", "####"]),
    // The short, wide C of the icon: a cave mouth with room for a fire inside.
    ('c', &[".####.", "##..##", "##....", "##....", "##..##", ".####."]),
];
/// Room above for grass blades, and below and right for the carved depth and outline.
const TOP: i32 = 3;
const SIDE: i32 = 2;

const OUTLINE: Rgb = [28, 14, 24];
const GRASS: [Rgb; 3] = [[176, 222, 104], [104, 176, 72], [58, 116, 58]];

/// Which art pixels a word fills, and its size.
fn mask(word: &str, cell: i32) -> (Vec<bool>, i32, i32) {
    let glyphs: Vec<&[&str]> =
        word.chars().filter_map(|c| GLYPHS.iter().find(|g| g.0 == c).map(|g| g.1)).collect();
    let cols: i32 = glyphs.iter().map(|g| g[0].len() as i32 + 1).sum::<i32>() - 1;
    let rows = glyphs.iter().map(|g| g.len() as i32).max().unwrap_or(0);
    let (w, h) = (cols * cell, rows * cell);
    let mut m = vec![false; (w * h) as usize];
    let mut x0 = 0;
    for g in glyphs {
        let at = |i: i32, j: i32| {
            g.get(j as usize).and_then(|r| r.as_bytes().get(i as usize)).is_some_and(|b| *b == b'#')
        };
        let gw = g[0].len() as i32;
        for j in 0..g.len() as i32 {
            for i in 0..gw {
                if !at(i, j) {
                    continue;
                }
                for y in 0..cell {
                    for x in 0..cell {
                        // Outer corners are knocked off, as a mason would.
                        let (cx, cy) = (
                            if x == 0 { -1 } else { i32::from(x == cell - 1) },
                            if y == 0 { -1 } else { i32::from(y == cell - 1) },
                        );
                        if cx != 0 && cy != 0 && !at(i + cx, j) && !at(i, j + cy) {
                            continue;
                        }
                        m[((j * cell + y) * w + (x0 + i) * cell + x) as usize] = true;
                    }
                }
            }
        }
        x0 += gw + 1;
    }
    (m, w, h)
}

/// Paints a word cut from lit stone with grass on its open tops.
fn carve(word: &str, cell: i32, depth: i32) -> Canvas {
    let (m, mw, mh) = mask(word, cell);
    let (w, h) = (mw + SIDE * 2 + depth, mh + TOP + depth + SIDE);
    let filled = |x: i32, y: i32| {
        let (x, y) = (x - SIDE, y - TOP);
        x >= 0 && y >= 0 && x < mw && y < mh && m[(y * mw + x) as usize]
    };
    let mut c = Canvas::new(w, h);
    // The carved depth: the face pushed down and right, in shadowed stone.
    let deep = |x: i32, y: i32| (1..=depth).any(|d| filled(x - d / 2, y - d)) && !filled(x, y);
    // Grass grows only where nothing of the letter is above.
    let sky = |x: i32, y: i32| y - TOP < cell && (0..y).all(|yy| !filled(x, yy));
    let blade = |x: i32| hash2(x, 77) % 5;
    let grass = |x: i32, y: i32| !filled(x, y) && filled(x, y + 1) && sky(x, y + 1) && blade(x) < 2;
    let body = |x: i32, y: i32| filled(x, y) || deep(x, y) || grass(x, y);
    for y in 0..h {
        for x in 0..w {
            if body(x, y) {
                continue;
            }
            let near = (-1..=1).any(|dy| (-1..=1).any(|dx| body(x + dx, y + dy)));
            if near {
                c.px(x, y, OUTLINE);
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            if deep(x, y) {
                let k = (y - TOP) as f32 / mh as f32;
                c.px(x, y, mix([112, 56, 44], [58, 28, 38], k.clamp(0.0, 1.0)));
            } else if grass(x, y) {
                c.px(x, y, GRASS[1]);
            } else if filled(x, y) {
                let row = y - TOP;
                let k = row as f32 / (mh - 1) as f32;
                // Warm lantern light from above: pale gold at the top, ember at the foot.
                let mut col = if k < 0.5 {
                    mix([255, 232, 158], [250, 182, 92], k * 2.0)
                } else {
                    mix([250, 182, 92], [196, 98, 52], (k - 0.5) * 2.0)
                };
                let open_above = !filled(x, y - 1);
                let open_below = !filled(x, y + 1);
                let open_left = !filled(x - 1, y);
                if open_above && sky(x, y) {
                    // The grass cap: a bright edge, the turf, then the roots.
                    col = GRASS[0];
                } else if filled(x, y - 1) && !filled(x, y - 2) && sky(x, y - 1) {
                    col = GRASS[1];
                } else if filled(x, y - 2) && !filled(x, y - 3) && sky(x, y - 2) {
                    col = if hash2(x + 5000, y).is_multiple_of(3) {
                        GRASS[2]
                    } else {
                        mix(col, [120, 70, 40], 0.35)
                    };
                } else if open_above {
                    col = mix(col, [255, 250, 226], 0.55);
                } else if open_below {
                    col = mix(col, [120, 50, 36], 0.45);
                } else if open_left {
                    col = mix(col, [255, 244, 210], 0.25);
                } else if hash2(x, y + 9000).is_multiple_of(11) {
                    // Tool marks in the stone, only seen up close.
                    col = mix(col, [150, 70, 44], 0.22);
                }
                c.px(x, y, col);
            }
        }
    }
    c
}

/// The wordmark, about 150 by 33 art pixels, transparent around the outline.
pub fn wordmark() -> Canvas {
    carve("CAVARIA", 3, 3)
}

/// The square mark: the carved C on a night-dark tile, the hearth's ember glowing in its mouth.
/// Drawn at 32 pixels; scale up by whole numbers.
pub fn icon() -> Canvas {
    let mut c = Canvas::new(32, 32);
    let ember = (15.0f32, 16.0f32);
    for y in 0..32 {
        for x in 0..32 {
            // A tile with rounded corners and a thin warm rim.
            let (dx, dy) = ((x as f32 - 15.5).abs() - 11.5, (y as f32 - 15.5).abs() - 11.5);
            let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0);
            if d > 4.0 {
                continue;
            }
            let base = mix([52, 34, 60], [22, 13, 28], y as f32 / 31.0);
            let warm = (1.0 - (x as f32 - ember.0).hypot(y as f32 - ember.1) / 13.0).max(0.0);
            let col = if d > 3.0 { [96, 58, 54] } else { mix(base, [150, 70, 44], warm * warm * 0.8) };
            c.px(x, y, col);
        }
    }
    let letter = carve("c", 3, 2);
    let (ox, oy) = ((32 - letter.w) / 2 + 1, (32 - letter.h) / 2);
    for y in 0..letter.h {
        for x in 0..letter.w {
            let p = letter.rgba[(y * letter.w + x) as usize];
            if p[3] > 0 {
                c.px(ox + x, oy + y, [p[0], p[1], p[2]]);
            }
        }
    }
    // The fire in the cave: a small flame on an ember, centred in the mouth.
    let (fx, fy) = (ox + 2 + 6 + 1, oy + 3 + 6 + 1);
    for (x, y, col) in [
        (1, 0, [255, 170, 80]),
        (1, 1, [255, 214, 130]),
        (0, 2, [255, 170, 80]),
        (1, 2, [255, 248, 214]),
        (2, 2, [255, 170, 80]),
        (0, 3, [255, 200, 110]),
        (1, 3, [255, 236, 170]),
        (2, 3, [255, 200, 110]),
        (0, 4, [150, 70, 44]),
        (1, 4, [196, 96, 52]),
        (2, 4, [150, 70, 44]),
    ] {
        c.px(fx + x, fy + y, col);
    }
    c
}

/// The mark redrawn by hand at 16 pixels, where the scaled one would blur into a blob.
pub fn icon_small() -> Canvas {
    const ART: [&str; 16] = [
        "..############..",
        ".#,,,,,,,,,,,,#.",
        "#,,,,,,,,,,,,,,#",
        "#,,,gggggggg,,,#",
        "#,,oSSSSSSSSo,,#",
        "#,,SSSssssSSS,,#",
        "#,,SSsooooss,,,#",
        "#,,SSo,,,,,,,,,#",
        "#,,SSo,,,,,e,,,#",
        "#,,SSo,,,,eEe,,#",
        "#,,DDdoooodd,,,#",
        "#,,DDDddddDDD,,#",
        "#,,oDDDDDDDDo,,#",
        "#,,,oxxxxxxo,,,#",
        ".#,,,,,,,,,,,,#.",
        "..############..",
    ];
    let mut c = Canvas::new(16, 16);
    for (y, row) in ART.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            let col: Rgb = match ch {
                '#' => [96, 58, 54],
                ',' => mix([52, 34, 60], [22, 13, 28], y as f32 / 15.0),
                'o' | 'x' => OUTLINE,
                'g' => GRASS[1],
                'S' => [255, 216, 132],
                's' => [246, 176, 88],
                'D' => [214, 120, 60],
                'd' => [170, 84, 50],
                'E' => [255, 244, 190],
                'e' => [255, 160, 76],
                _ => continue,
            };
            c.px(x as i32, y as i32, col);
        }
    }
    c
}

/// The pixels of a canvas scaled up by a whole number, as RGBA bytes.
pub fn scaled(c: &Canvas, k: usize) -> (Vec<u8>, u32, u32) {
    let (w, h) = (c.w as usize * k, c.h as usize * k);
    let px = (0..w * h).flat_map(|i| c.rgba[(i / w / k) * c.w as usize + (i % w) / k]).collect();
    (px, w as u32, h as u32)
}
