//! The plan of the high peaks: which mountains stand there, of which rock, where ice runs and where clouds lie. A land of
//! rock and air, high over the last woods.

use super::base::{Rgb, lerp, rgb};
use super::brink::{Brink, Gap};
use super::brush::Canvas;
use super::crag::Build;
use super::crest::{Crest, Face, Peak, Stream};
use super::firn::{Firn, Old, Rock};
use super::plan::{chain, downs, swell};
use super::relief::{Mass, Range, Wear, apart};
use super::tree::Dice;
use super::vale::Lake;
use super::{Place, W};
use std::f32::consts::TAU;

/// What stands at the end of the heights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    /// One great horn that nothing comes near.
    Horn,
    /// A row of slender needles.
    Needles,
    /// A long upright face.
    Wall,
    /// A stream of ice between two walls.
    Glacier,
    /// Peaks like islands in a sea of clouds.
    Islands,
    /// One broad mountain under a cap of old snow.
    Dome,
    /// Two great flanks, and far ranges in the gap between them.
    Gate,
}
use Height::{Dome, Gate, Glacier, Horn, Islands, Needles, Wall};

impl Height {
    pub const ALL: [Self; 7] = [Horn, Wall, Islands, Needles, Glacier, Gate, Dome];
    /// No two stretches of a world side by side have the same one, and over seven stretches each comes up once.
    pub fn of(place: Place) -> Self {
        let mut dice = Dice::new(Place { stretch: 0, ..place }.salt() ^ 0x2B7E_1516);
        let (first, step) = ((dice.roll() * 7.0) as i64, 1 + (dice.roll() * 6.0) as i64);
        Self::ALL[(first + i64::from(place.stretch) * step).rem_euclid(7) as usize]
    }
}

/// Rock from its darkest to its palest layer: granite, slate, limestone, gneiss, dark schist. The sun up here is warm, so
/// they keep to the cool side.
const ROCKS: [[Rgb; 2]; 5] = [
    [rgb(98, 104, 114), rgb(162, 164, 168)],
    [rgb(80, 94, 114), rgb(132, 144, 160)],
    [rgb(114, 120, 130), rgb(174, 178, 182)],
    [rgb(98, 96, 102), rgb(156, 150, 150)],
    [rgb(74, 82, 96), rgb(126, 132, 142)],
];

/// How far the two farthest strips reach from front to back.
const FAR: usize = 288;
const NEAR: usize = 208;

/// What all layers of a stretch have in common.
pub struct Look {
    kind: Height,
    pub build: Build,
    /// How much snow there is.
    white: f32,
    /// Which way the wind blows most, and how hard.
    wind: f32,
    salt: u32,
}

impl Look {
    pub fn new(place: Place) -> Self {
        let salt = place.salt();
        let mut dice = Dice::new(salt);
        let dip = dice.from(0.30, 0.80) * if dice.roll() < 0.5 { -1.0 } else { 1.0 };
        let build = Build {
            own: ROCKS[(dice.roll() * 5.0) as usize],
            dip,
            thick: dice.from(4.0, 8.0),
            moss: dice.from(0.2, 1.0),
            ledge: 0.0,
        };
        let wind = dice.from(0.5, 1.0) * if dice.roll() < 0.5 { -1.0 } else { 1.0 };
        Self { kind: Height::of(place), build, white: dice.from(0.38, 0.62), wind, salt }
    }
}

pub fn paint(place: Place, layer: usize) -> Canvas {
    let look = Look::new(place);
    let mut dice = Dice::new(look.salt ^ (layer as u32 + 1).wrapping_mul(0x9E37_79B9));
    match layer {
        0 => super::crest::paint(&far(&look, &mut dice)),
        1 => super::crest::paint(&near(&look, &mut dice)),
        2 => super::firn::paint(&middle(&look, &mut dice)),
        3 => super::firn::paint(&slopes(&look, &mut dice)),
        _ => super::brink::paint(&brink(&look, &mut dice)),
    }
}

/// A land without anything on it yet.
fn plain(look: &Look, deep: usize) -> Crest {
    let far = deep > 250;
    Crest {
        range: None,
        deep,
        needles: Vec::new(),
        peaks: Vec::new(),
        faces: Vec::new(),
        ice: Vec::new(),
        rise: if far { 0.13 } else { 0.17 },
        relief: (1.25, 12.0),
        build: look.build,
        snow: look.white,
        low: 24.0,
        cap: 0.0,
        mist: (0.6, 14.0),
        seed: look.salt.wrapping_add(if far { 9 } else { 29 }),
    }
}
/// Mountains that water has worn since they rose.
const fn worn(look: &Look, masses: Vec<Mass>, high: f32) -> (Range, f32) {
    (
        Range {
            masses,
            deep: FAR,
            ages: 60,
            water: Wear { bite: 0.10, spring: 12.0, steep: 0.85 },
            high,
            round: 0.8,
            seed: look.salt.wrapping_add(5),
        },
        0.85,
    )
}

/// One peak with slopes of its own on both sides.
fn peak(dice: &mut Dice, x: f32, z: f32, wide: f32, high: f32) -> Peak {
    let lean = dice.from(0.78, 1.28);
    Peak {
        x,
        z,
        west: wide * lean,
        east: wide / lean,
        high,
        edges: if dice.roll() < 0.6 { 3 } else { 4 },
        turn: dice.from(0.0, TAU),
        hollow: dice.from(1.25, 1.65),
    }
}

/// Peaks at uneven steps. One leads, and the others rise towards it. `gap` is the step from one to the next in widths.
fn ranks(dice: &mut Dice, wide: (f32, f32), high: (f32, f32), gap: (f32, f32), z: f32) -> Vec<Peak> {
    let lead = dice.from(0.0, W as f32);
    let first = wide.1 * dice.from(0.95, 1.15);
    let mut all = vec![peak(dice, lead, z, first, high.1)];
    let mut x = first * dice.from(gap.0, gap.1);
    while x < W as f32 - wide.0 * 0.7 {
        let w = lerp(wide.0, wide.1, dice.roll());
        let near = 1.0 - (apart(0.0, x).abs() / (W as f32 * 0.5)).min(1.0);
        let tall = lerp(high.0, high.1 * 0.92, dice.roll() * lerp(0.55, 1.0, near));
        let back = z * dice.from(0.72, 1.24);
        all.push(peak(dice, (lead + x) % W as f32, back, w, tall));
        x += w * dice.from(gap.0, gap.1);
    }
    all
}

/// Fins of needles at uneven steps. The highest leads.
fn fins(dice: &mut Dice, top: (f32, f32), z: f32) -> Vec<Rock> {
    let from = dice.from(0.0, W as f32);
    let (mut all, mut x) = (Vec::new(), 0.0);
    while x < W as f32 - 170.0 {
        let tall = if all.is_empty() { top.1 } else { lerp(top.0, top.1 * 0.94, dice.roll().powi(2)) };
        let wide = tall * dice.from(1.4, 3.0);
        all.push(Rock { x: from + x + wide * 0.5, z: z * dice.from(0.9, 1.1), wide, tall });
        x += wide * dice.from(1.0, 2.1);
    }
    all
}

/// The end of the land: strip 0.
fn far(look: &Look, dice: &mut Dice) -> Crest {
    let plain = plain(look, FAR);
    match look.kind {
        Horn => {
            let (x, wide, tall) =
                (dice.from(0.0, W as f32), dice.from(200.0, 270.0), dice.from(150.0, 168.0));
            let mut peaks = ranks(dice, (110.0, 220.0), (30.0, 80.0), (0.7, 1.5), 170.0);
            peaks.retain(|p| apart(x, p.x).abs() > wide * 0.5);
            // It stands alone on broad shoulders.
            peaks.push(Peak { hollow: 1.45, ..peak(dice, x, 150.0, wide, tall) });
            for side in [-1.0, 1.0] {
                let (off, w) = (side * wide * dice.from(0.42, 0.66), wide * dice.from(0.45, 0.65));
                let up = tall * dice.from(0.32, 0.52);
                peaks.push(peak(dice, x + off, 140.0, w, up));
            }
            Crest { peaks, ..plain }
        }
        Needles => {
            let top = dice.from(126.0, 150.0);
            let needles = fins(dice, (52.0, top), 170.0);
            let peaks = ranks(dice, (120.0, 240.0), (30.0, 64.0), (0.6, 1.2), 180.0);
            Crest { needles, peaks, ..plain }
        }
        Wall => {
            let top = dice.from(80.0, 110.0);
            let peaks = ranks(dice, (120.0, 260.0), (30.0, top), (0.5, 1.2), 170.0);
            Crest { peaks, ..plain }
        }
        Dome => {
            // One broad white back with shoulders, and low sharp ranks on both sides of it.
            let (x, wide, tall) =
                (dice.from(0.0, W as f32), dice.from(330.0, 460.0), dice.from(122.0, 148.0));
            let mut peaks = ranks(dice, (100.0, 210.0), (30.0, 74.0), (0.6, 1.2), 150.0);
            peaks.retain(|p| apart(x, p.x).abs() > wide * 0.6);
            peaks.push(Peak { hollow: dice.from(0.58, 0.74), ..peak(dice, x, 150.0, wide, tall) });
            for side in [-1.0, 1.0] {
                let (off, w) = (side * wide * dice.from(0.40, 0.78), wide * dice.from(0.42, 0.66));
                let up = tall * dice.from(0.46, 0.84);
                peaks.push(Peak { hollow: dice.from(0.64, 1.10), ..peak(dice, x + off, 138.0, w, up) });
            }
            Crest { peaks, snow: look.white + 0.10, cap: 1.1, ..plain }
        }
        Glacier => {
            let mut masses = chain(dice, (260.0, 460.0), (0.30, 0.76), (0.7, 1.4));
            swell(dice, &mut masses);
            let high = dice.from(128.0, 156.0);
            Crest { range: Some(worn(look, masses, high)), snow: look.white + 0.08, ..plain }
        }
        Islands => {
            let top = dice.from(88.0, 124.0);
            let peaks = ranks(dice, (90.0, 210.0), (44.0, top), (0.9, 2.2), 170.0);
            Crest { peaks, mist: (1.0, 24.0), ..plain }
        }
        Gate => {
            let top = dice.from(76.0, 104.0);
            let peaks = ranks(dice, (120.0, 240.0), (36.0, top), (0.5, 1.1), 170.0);
            Crest { peaks, ..plain }
        }
    }
}

/// What stands before it: strip 1.
fn near(look: &Look, dice: &mut Dice) -> Crest {
    let plain = plain(look, NEAR);
    match look.kind {
        Wall => {
            let (x, half, high) =
                (dice.from(0.0, W as f32), dice.from(420.0, 640.0), dice.from(122.0, 150.0));
            // Sharp tops stand on the brim of the wall.
            let mut peaks = Vec::new();
            let mut at = -half * 0.85;
            while at < half * 0.8 {
                let w = dice.from(60.0, 130.0);
                let up = high * dice.from(0.86, 1.10);
                peaks.push(peak(dice, x + at, 166.0, w * 1.4, up));
                at += w * dice.from(0.8, 1.7);
            }
            let scree = dice.from(24.0, 38.0);
            let mut faces = vec![Face { x, half, z: 128.0, high, scree }];
            // Lower steps stand before it, and on the other side of the land another wall, not as high.
            for k in 0..3 {
                let (off, wide) =
                    (dice.from(-0.35, 0.35) * half + (k as f32 - 1.0) * half * 0.55, dice.from(70.0, 190.0));
                faces.push(Face {
                    x: x + off,
                    half: wide,
                    z: dice.from(84.0, 104.0),
                    high: high * dice.from(0.30, 0.62),
                    scree,
                });
            }
            let (off, wide) = (W as f32 * 0.5 + dice.from(-120.0, 120.0), dice.from(120.0, 260.0));
            faces.push(Face {
                x: x + off,
                half: wide,
                z: 120.0,
                high: high * dice.from(0.4, 0.7),
                scree: 22.0,
            });
            Crest { faces, peaks, relief: (1.0, 10.0), ..plain }
        }
        Glacier => {
            let (at, wide, top) =
                (dice.from(0.0, W as f32), dice.from(100.0, 160.0), dice.from(104.0, 132.0));
            let mut peaks = ranks(dice, (150.0, 280.0), (44.0, top), (0.6, 1.2), 120.0);
            peaks.retain(|p| apart(at, p.x).abs() > (p.west + p.east) * 0.3 + wide);
            // One mountain at its head, and one on each side of it.
            let (w, shift) = (wide * dice.from(1.7, 2.3), dice.from(-0.3, 0.3) * wide);
            peaks.push(peak(dice, at + shift, 188.0, w, top * 1.04));
            for side in [-1.0, 1.0] {
                let w = wide * dice.from(1.6, 2.2);
                let (off, up) = (side * (wide * 0.7 + w * 0.55), top * dice.from(0.74, 1.0));
                peaks.push(peak(dice, at + off, 140.0, w, up));
            }
            let ice = vec![Stream {
                from: at + shift * 0.5,
                to: at,
                wide: (wide * 0.36, wide),
                high: top * dice.from(0.46, 0.56),
                turn: dice.from(0.0, TAU),
            }];
            Crest { peaks, ice, ..plain }
        }
        Gate => {
            // Two mountains, and a gap between them as deep as the valley. The others stay behind them.
            let (at, half, top) =
                (dice.from(0.0, W as f32), dice.from(150.0, 230.0), dice.from(126.0, 150.0));
            let mut peaks = ranks(dice, (150.0, 280.0), (40.0, top * 0.62), (0.5, 1.0), 116.0);
            peaks.retain(|p| apart(at, p.x).abs() > half + (p.west + p.east) * 0.35);
            for (side, up) in [(-1.0, dice.from(0.80, 1.0)), (1.0, dice.from(0.70, 0.95))] {
                let w = dice.from(230.0, 330.0);
                peaks.push(peak(dice, at + side * (half + w * 0.72), 138.0, w, top * up));
                // Their shoulders.
                let (off, w) = (half + w * dice.from(1.3, 1.6), w * dice.from(0.5, 0.8));
                let up = top * up * dice.from(0.55, 0.80);
                peaks.push(peak(dice, at + side * off, 104.0, w, up));
            }
            Crest { peaks, ..plain }
        }
        Islands => {
            let top = dice.from(60.0, 92.0);
            let peaks = ranks(dice, (90.0, 190.0), (20.0, top), (1.4, 3.0), 120.0);
            Crest { peaks, mist: (1.0, 16.0), ..plain }
        }
        Horn | Needles | Dome => {
            let top = dice.from(48.0, 78.0);
            let peaks = ranks(dice, (110.0, 230.0), (18.0, top), (0.7, 1.5), 120.0);
            Crest { peaks, ..plain }
        }
    }
}

/// Crags in groups at uneven steps, each group with one that leads, and room to look past them.
fn crags(dice: &mut Dice, wide: (f32, f32), z: (f32, f32), gap: (f32, f32)) -> Vec<Rock> {
    let from = dice.from(0.0, W as f32);
    let (mut all, mut x) = (Vec::new(), 0.0);
    while x < W as f32 - gap.0 {
        let lead = lerp(wide.0, wide.1, dice.roll().powf(0.8));
        let side = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
        let at = lerp(z.0, z.1, dice.roll());
        for k in 0..=(dice.roll() * 3.0) as i32 {
            let w = lead * if k == 0 { 1.0 } else { dice.from(0.3, 0.62) };
            let off = if k == 0 { 0.0 } else { side * lead * (0.55 + 0.45 * k as f32) * dice.from(0.8, 1.2) };
            all.push(Rock {
                x: from + x + off,
                z: (at - k as f32 * dice.from(4.0, 14.0)).max(6.0),
                wide: w,
                tall: w * dice.from(0.55, 0.95),
            });
        }
        x += lead + lerp(gap.0, gap.1, dice.roll());
    }
    all
}

/// Old snow and rubble on the other side of the valley: strip 2.
fn middle(look: &Look, dice: &mut Dice) -> Firn {
    let clouds = match look.kind {
        Islands => Some(dice.from(20.0, 28.0)),
        Needles | Horn | Dome if dice.roll() < 0.45 => Some(dice.from(10.0, 20.0)),
        _ => None,
    };
    let high = match look.kind {
        Islands => (8.0, 34.0),
        Wall | Gate => (8.0, dice.from(22.0, 36.0)),
        _ => (12.0, dice.from(30.0, 52.0)),
    };
    let water = if clouds.is_none() && dice.roll() < 0.55 {
        vec![Lake { x: dice.from(0.0, W as f32), z: 116.0, wide: dice.from(110.0, 230.0), deep: 30.0 }]
    } else {
        Vec::new()
    };
    Firn {
        hills: downs(dice, high),
        deep: 170,
        rise: 0.32,
        unrest: 14.0,
        step: 9.0,
        rocks: crags(dice, (16.0, 40.0), (40.0, 140.0), (60.0, 210.0)),
        trees: Vec::new(),
        water,
        clouds,
        build: look.build,
        snow: look.white * 0.6 + 0.46,
        wind: look.wind,
        mist: (dice.from(0.2, 0.5), 12.0),
        seed: look.salt.wrapping_add(45),
    }
}

/// Humps of rock and snow, nearer: strip 3.
fn slopes(look: &Look, dice: &mut Dice) -> Firn {
    let high =
        if look.kind == Islands { (4.0, dice.from(14.0, 24.0)) } else { (10.0, dice.from(26.0, 48.0)) };
    let mut trees = Vec::new();
    for _ in 0..(dice.roll() * 5.0) as i32 {
        let (x, z) = (dice.from(0.0, W as f32), dice.from(50.0, 170.0));
        for _ in 0..=(dice.roll() * 3.0) as i32 {
            trees.push(Old {
                x: x + dice.swing() * 50.0,
                z: (z + dice.swing() * 14.0).max(4.0),
                tall: dice.from(20.0, 40.0),
                dead: dice.roll() < 0.25,
            });
        }
    }
    let clouds = if look.kind == Islands { Some(dice.from(8.0, 14.0)) } else { None };
    Firn {
        hills: downs(dice, high),
        deep: 200,
        rise: 0.42,
        unrest: 16.0,
        step: 15.0,
        rocks: crags(dice, (30.0, 74.0), (30.0, 170.0), (90.0, 300.0)),
        trees,
        water: Vec::new(),
        clouds,
        build: look.build,
        snow: look.white * 0.6 + 0.46,
        wind: look.wind,
        mist: (dice.from(0.15, 0.4), 14.0),
        seed: look.salt.wrapping_add(65),
    }
}

/// The shoulder right behind the play field: strip 4.
fn brink(look: &Look, dice: &mut Dice) -> Brink {
    let gaps: Vec<Gap> = (0..2 + (dice.roll() * 2.0) as i32)
        .map(|_| Gap(dice.from(0.0, W as f32), dice.from(110.0, 230.0), dice.from(80.0, 130.0)))
        .collect();
    let holds = |x: f32, z: f32| !gaps.iter().any(|g| g.takes(x, z));
    let mut rocks = crags(dice, (60.0, 128.0), (236.0, 262.0), (150.0, 380.0));
    rocks.extend(crags(dice, (26.0, 70.0), (40.0, 200.0), (120.0, 420.0)));
    let mut trees = Vec::new();
    let mut x = dice.from(0.0, 200.0);
    while x < W as f32 {
        let two = dice.roll() < 0.35;
        trees.push(Old {
            x,
            z: dice.from(240.0, 264.0),
            tall: dice.from(62.0, 98.0),
            dead: dice.roll() < 0.28,
        });
        if two {
            trees.push(Old {
                x: x + dice.from(20.0, 44.0),
                z: dice.from(236.0, 262.0),
                tall: dice.from(34.0, 62.0),
                dead: dice.roll() < 0.4,
            });
        }
        x += dice.from(260.0, 620.0);
    }
    for _ in 0..5 {
        trees.push(Old {
            x: dice.from(0.0, W as f32),
            z: dice.from(60.0, 200.0),
            tall: dice.from(44.0, 84.0),
            dead: dice.roll() < 0.3,
        });
    }
    let mut creepers: Vec<_> = (0..20)
        .map(|k| {
            (
                dice.from(0.0, W as f32),
                if k % 2 == 0 { dice.from(236.0, 268.0) } else { dice.from(20.0, 220.0) },
                dice.from(14.0, 44.0),
            )
        })
        .collect();
    rocks.retain(|r| holds(r.x, r.z));
    trees.retain(|t| holds(t.x, t.z));
    creepers.retain(|c| holds(c.0, c.1));
    let water = if dice.roll() < 0.6 {
        vec![Lake {
            x: dice.from(0.0, W as f32),
            z: dice.from(90.0, 140.0),
            wide: dice.from(70.0, 130.0),
            deep: dice.from(28.0, 44.0),
        }]
    } else {
        Vec::new()
    };
    Brink {
        rocks,
        trees,
        creepers,
        gaps,
        water,
        build: look.build,
        snow: look.white * 0.6 + 0.46,
        wind: look.wind,
        seed: look.salt.wrapping_add(85),
    }
}
