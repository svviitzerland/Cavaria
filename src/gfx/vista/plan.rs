//! The plan of a stretch of woods, green, red or under snow. Dice set by the seed of the world, the land and the stretch draw it before
//! anything is painted: which horizon, which mountains, which trees, where water runs. A few rules keep every throw
//! beautiful: one thing leads and stands off the middle, nothing comes at even steps, and between the things there is
//! room to rest the eye.

use super::base::{Rgb, lerp, mix, rgb};
use super::edge::{Brook, Edge, Group, Stone};
use super::massif::{Face, Massif};
use super::relief::{Hill, Mass, Range, Wear, apart};
use super::tree::Dice;
use super::vale::{Lake, Vale};
use super::woods::{Dress, Kind, Mix, Tint};
use super::{Place, W};
use std::f32::consts::TAU;

/// What stands at the end of the land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Horizon {
    /// A wall of jagged peaks under snow.
    Peaks,
    /// One great mountain by itself.
    Lone,
    /// Old round ridges under woods, one behind the other.
    Ridges,
    /// Rock walls on both sides of a gap, with a waterfall.
    Gorge,
    /// Table mountains.
    Tables,
    /// A plain with a wide lake and hardly a hill.
    Plain,
    /// Woods up to the sky.
    Woods,
}
use Horizon::{Gorge, Lone, Peaks, Plain, Ridges, Tables, Woods};

impl Horizon {
    pub const ALL: [Self; 7] = [Peaks, Plain, Lone, Ridges, Gorge, Woods, Tables];
    /// No two stretches of a world side by side have the same one, and over seven stretches each comes up once.
    pub fn of(place: Place) -> Self {
        // Dice of its own. With those of the plan, the rock and the trees would hang on the horizon.
        let mut dice = Dice::new(Place { stretch: 0, ..place }.salt() ^ 0x2B7E_1516);
        let (first, step) = ((dice.roll() * 7.0) as i64, 1 + (dice.roll() * 6.0) as i64);
        Self::ALL[(first + i64::from(place.stretch) * step).rem_euclid(7) as usize]
    }
}

/// Rock from its darkest to its palest layer: granite, slate, chalk, red sandstone, ochre, basalt.
const ROCKS: [[Rgb; 2]; 6] = [
    [rgb(104, 104, 104), rgb(148, 138, 128)],
    [rgb(84, 92, 104), rgb(124, 130, 138)],
    [rgb(136, 132, 120), rgb(184, 176, 158)],
    [rgb(124, 90, 72), rgb(172, 134, 106)],
    [rgb(122, 106, 80), rgb(170, 152, 116)],
    [rgb(74, 74, 76), rgb(112, 106, 102)],
];
/// Height of a line that is never reached.
const NEVER: f32 = 900.0;

pub struct Plan {
    pub far: Massif,
    pub ridge: Massif,
    pub hills: Vale,
    pub slopes: Vale,
    pub edge: Edge,
}

/// What all layers of a stretch have in common.
struct Look {
    horizon: Horizon,
    rock: [Rgb; 2],
    kinds: Mix,
    tint: Tint,
    salt: u32,
}
impl Look {
    fn dice(&self, part: u32) -> Dice {
        Dice::new(self.salt ^ part.wrapping_mul(0x9E37_79B9))
    }
}

impl Plan {
    pub fn new(place: Place) -> Self {
        let salt = place.salt();
        let mut dice = Dice::new(salt);
        let horizon = Horizon::of(place);
        let rocks = if horizon == Tables { &ROCKS[2..5] } else { &ROCKS[..] };
        let rock = rocks[(dice.roll() * rocks.len() as f32) as usize];
        let (dress, mixes) = match place.land {
            1 => (Dress::Snow, Mix::COLD),
            2 => (Dress::Autumn, Mix::RED),
            // Lands without a painter of their own show green woods.
            _ => (Dress::Summer, Mix::GREEN),
        };
        let kinds = mixes[(dice.roll() * mixes.len() as f32) as usize];
        let tint = Tint { dress, warm: dice.from(-0.8, 0.8), dark: dice.from(-0.5, 0.7) };
        let look = Look { horizon, rock, kinds, tint, salt };
        Self {
            far: far(&look, &mut look.dice(1)),
            ridge: ridge(&look, &mut look.dice(2)),
            hills: hills(&look, &mut look.dice(3)),
            slopes: slopes(&look, &mut look.dice(4)),
            edge: edge(&look, &mut look.dice(5)),
        }
        .dressed(dress)
    }
    /// In the snow the line above which it lies is under everything; in autumn most of the far woods are leaf trees.
    fn dressed(mut self, dress: Dress) -> Self {
        for m in [&mut self.far, &mut self.ridge] {
            match dress {
                Dress::Snow => m.snow = m.snow.min(30.0),
                Dress::Autumn => m.leafy += 0.9,
                Dress::Summer => {}
            }
        }
        self
    }
}

/// Masses of a chain at uneven steps. One leads, the others stay lower, none are alike. `gap` is the step from one to
/// the next in widths.
pub fn chain(dice: &mut Dice, wide: (f32, f32), rest: (f32, f32), gap: (f32, f32)) -> Vec<Mass> {
    let lead = dice.from(0.0, W as f32);
    let mut all =
        vec![Mass(lead, dice.from(0.50, 0.60), wide.1 * dice.from(0.90, 1.10), dice.from(0.44, 0.54), 1.0)];
    let mut x = wide.1 * dice.from(gap.0, gap.1);
    while x < W as f32 - wide.0 * 0.7 {
        let w = lerp(wide.0, wide.1, dice.roll().powf(1.4));
        all.push(Mass(
            (lead + x) % W as f32,
            dice.from(0.42, 0.62),
            w,
            dice.from(0.34, 0.50),
            lerp(rest.0, rest.1, dice.roll().powf(1.3)),
        ));
        x += w * dice.from(gap.0, gap.1);
    }
    all
}

/// A range rises to its highest mountain and sinks away from it, once or twice around the land: a wall that is the same
/// everywhere gives the eye nothing to rest on.
pub fn swell(dice: &mut Dice, masses: &mut [Mass]) {
    let (lead, low, times) = (masses[0].0, dice.from(0.30, 0.80), if dice.roll() < 0.6 { 1.0 } else { 2.0 });
    for m in &mut masses[1..] {
        m.4 *= lerp(low, 1.0, 0.5 + 0.5 * (apart(lead, m.0) / W as f32 * TAU * times).cos());
    }
}

/// One great mountain, its shoulders, and low land all round it.
pub fn alone(dice: &mut Dice) -> Vec<Mass> {
    let at = dice.from(0.0, W as f32);
    let wide = dice.from(230.0, 340.0);
    let mut all = vec![Mass(at, 0.55, wide, 0.52, 1.0)];
    for side in [-1.0, 1.0] {
        let (w, high) = (wide * dice.from(0.40, 0.62), dice.from(0.20, 0.46));
        all.push(Mass(
            (at + side * wide * dice.from(0.55, 0.85)).rem_euclid(W as f32),
            dice.from(0.42, 0.52),
            w,
            0.38,
            high,
        ));
    }
    // On the other side a second one, lower, so that no view is without a mountain.
    let (w, over) = (wide * dice.from(0.45, 0.75), W as f32 * 0.5 + dice.from(-260.0, 260.0));
    all.push(Mass((at + over) % W as f32, 0.52, w, 0.44, dice.from(0.34, 0.56)));
    let mut x = wide * 1.3;
    while x < W as f32 - wide * 1.2 {
        let w = dice.from(140.0, 260.0);
        all.push(Mass((at + x) % W as f32, dice.from(0.45, 0.62), w, 0.36, dice.from(0.07, 0.19)));
        x += w * dice.from(0.8, 1.5);
    }
    all
}

/// The end of the land: strip 0.
fn far(look: &Look, dice: &mut Dice) -> Massif {
    let seed = look.salt.wrapping_add(5);
    let water = Wear { bite: 0.10, spring: 12.0, steep: 0.85 };
    let range = |masses: Vec<Mass>, high: f32, round: f32, ages: usize| Range {
        masses,
        deep: 288,
        ages,
        water,
        high,
        round,
        seed,
    };
    let mist = (dice.from(0.50, 0.90), 16.0);
    let plain = |range: Range| Massif {
        range,
        rise: 0.13,
        relief: (1.25, 12.0),
        table: 0.0,
        rock: look.rock,
        snow: NEVER,
        woods: NEVER,
        firs: (0.0, 0.0),
        leafy: 0.0,
        faces: Vec::new(),
        fall: false,
        tint: look.tint,
        mist,
        seed,
    };
    match look.horizon {
        Peaks => {
            let mut masses = chain(dice, (110.0, 240.0), (0.22, 0.84), (0.55, 1.35));
            swell(dice, &mut masses);
            Massif {
                snow: dice.from(42.0, 70.0),
                woods: dice.from(14.0, 26.0),
                ..plain(range(masses, dice.from(98.0, 122.0), 0.0, 60))
            }
        }
        Lone => {
            // Most wear snow, some stand bare.
            let snow = if dice.roll() < 0.75 { dice.from(58.0, 88.0) } else { NEVER };
            Massif {
                snow,
                woods: dice.from(20.0, 40.0),
                ..plain(range(alone(dice), dice.from(110.0, 134.0), 0.0, 60))
            }
        }
        Gorge => {
            let masses = chain(dice, (120.0, 220.0), (0.24, 0.80), (0.7, 1.6));
            Massif {
                snow: dice.from(40.0, 90.0),
                woods: dice.from(16.0, 34.0),
                ..plain(range(masses, dice.from(76.0, 100.0), 0.0, 60))
            }
        }
        Tables => {
            let masses = chain(dice, (70.0, 180.0), (0.50, 0.94), (1.15, 2.4));
            Massif {
                table: 1.0,
                relief: (0.9, 9.0),
                firs: (1.8, 3.0),
                leafy: 0.4,
                ..plain(range(masses, dice.from(74.0, 104.0), 0.4, 30))
            }
        }
        Ridges => {
            let masses = chain(dice, (180.0, 380.0), (0.40, 0.88), (0.5, 1.0));
            Massif {
                firs: (1.8, 3.2),
                leafy: dice.from(-0.5, 0.5),
                ..plain(range(masses, dice.from(54.0, 78.0), 0.9, 40))
            }
        }
        Plain => {
            // Hardly a hill, but each plain has something of its own at its end: a few lonely hills, a low chain that runs
            // out into the flat, or the edge of a plateau on one side.
            let which = dice.roll() * 3.0;
            let (masses, high, table) = if which < 1.0 {
                (chain(dice, (60.0, 180.0), (0.30, 0.90), (1.3, 3.6)), dice.from(44.0, 76.0), 0.0)
            } else if which < 2.0 {
                let mut masses = chain(dice, (90.0, 240.0), (0.30, 0.90), (0.5, 1.1));
                let (lead, reach) = (masses[0].0, dice.from(340.0, 760.0));
                masses.retain(|m| apart(lead, m.0).abs() < reach);
                (masses, dice.from(40.0, 68.0), 0.0)
            } else {
                let (at, wide) = (dice.from(0.0, W as f32), dice.from(220.0, 400.0));
                let (side, step) = (if dice.roll() < 0.5 { -1.0 } else { 1.0 }, wide * dice.from(1.0, 1.7));
                let next = Mass(
                    (at + side * step).rem_euclid(W as f32),
                    0.5,
                    wide * dice.from(0.3, 0.7),
                    0.4,
                    dice.from(0.5, 0.9),
                );
                (vec![Mass(at, 0.54, wide, 0.46, 1.0), next], dice.from(58.0, 86.0), 1.0)
            };
            let relief = if table > 0.0 { (0.9, 9.0) } else { (1.25, 12.0) };
            Massif { firs: (1.6, 2.6), table, relief, ..plain(range(masses, high, 0.7, 30)) }
        }
        Woods => {
            let masses = chain(dice, (240.0, 420.0), (0.55, 0.95), (0.5, 0.9));
            Massif {
                firs: (1.8, 3.4),
                leafy: dice.from(-0.5, 0.5),
                ..plain(range(masses, dice.from(34.0, 52.0), 0.95, 30))
            }
        }
    }
}

/// Great ridges in front of it: strip 1.
fn ridge(look: &Look, dice: &mut Dice) -> Massif {
    let (high, round, wide, rest) = match look.horizon {
        Peaks => (dice.from(52.0, 82.0), 0.4, (110.0, 250.0), (0.20, 0.76)),
        Lone => (dice.from(26.0, 48.0), 0.6, (130.0, 280.0), (0.30, 0.80)),
        Ridges => (dice.from(64.0, 88.0), 0.7, (170.0, 330.0), (0.30, 0.86)),
        Gorge => (dice.from(84.0, 108.0), 0.5, (120.0, 230.0), (0.46, 0.92)),
        Tables => (dice.from(26.0, 52.0), 0.6, (130.0, 280.0), (0.25, 0.80)),
        Plain => (dice.from(9.0, 26.0), 0.9, (110.0, 380.0), (0.10, 0.85)),
        Woods => (dice.from(52.0, 72.0), 0.9, (200.0, 380.0), (0.36, 0.72)),
    };
    // A gorge is one long wall that rises and sinks and lets the country through in a place or two, or single blocks.
    let gorge = look.horizon == Gorge;
    let long = gorge && dice.roll() < 0.6;
    let gap = if long {
        (0.50, 1.0)
    } else if gorge {
        (0.85, 2.1)
    } else {
        (0.6, 1.3)
    };
    let mut masses = chain(dice, wide, rest, gap);
    if long {
        swell(dice, &mut masses);
    }
    let mut crags = Vec::new();
    if look.horizon == Woods {
        // A sea of woods needs something to look at: here and there a crag stands out of it.
        let from = dice.from(0.0, W as f32);
        for k in 0..3 {
            let (x, w) = (
                (from + (k as f32 + dice.from(-0.32, 0.32)) * W as f32 / 3.0).rem_euclid(W as f32),
                dice.from(84.0, 190.0),
            );
            // It breaks off on one side and runs out under woods on the other.
            let (top, side) = (dice.from(0.80, 1.12), if dice.roll() < 0.5 { -1.0 } else { 1.0 });
            masses.push(Mass(x, 0.42, w, 0.34, top));
            crags.push(Face(
                x + side * w * 0.30,
                w * dice.from(0.26, 0.42),
                top * high * 0.30,
                top * high * 1.05,
            ));
        }
    }
    // Now and then the rock shows where a slope is steepest.
    let bare = matches!(look.horizon, Peaks | Lone | Ridges);
    let faces = masses.iter().filter(|m| bare && m.4 * high > 34.0 && dice.roll() < 0.5);
    let faces: Vec<Face> = crags
        .into_iter()
        .chain(faces.map(|m| Face(m.0 + m.2 * 0.22, m.2 * 0.20, m.4 * high * 0.36, m.4 * high * 0.92)))
        .collect();
    let fall = gorge || !faces.is_empty() && dice.roll() < 0.55;
    Massif {
        range: Range {
            masses,
            deep: 208,
            ages: 40,
            water: Wear { bite: 0.085, spring: 7.0, steep: 0.8 },
            high,
            round,
            seed: look.salt.wrapping_add(25),
        },
        rise: 0.17,
        relief: (if gorge { 1.0 } else { 1.7 }, 12.0),
        table: if gorge { dice.from(0.50, 0.90) } else { 0.0 },
        rock: look.rock,
        snow: NEVER,
        woods: NEVER,
        firs: (3.0, 5.6),
        leafy: dice.from(-0.8, 0.6),
        faces,
        fall,
        tint: look.tint,
        mist: (dice.from(0.40, 0.85), 13.0),
        seed: look.salt.wrapping_add(26),
    }
}

/// Hills at uneven steps, each with a steep and a gentle side. One leads.
pub fn downs(dice: &mut Dice, high: (f32, f32)) -> Vec<Hill> {
    let lead = dice.from(0.0, W as f32);
    let (mut all, mut x) = (Vec::new(), 0.0);
    while x < W as f32 - 150.0 {
        let (west, east) = (dice.from(120.0, 270.0), dice.from(120.0, 320.0));
        let tall = if all.is_empty() { high.1 } else { lerp(high.0, high.1 * 0.82, dice.roll()) };
        all.push(Hill((lead + x) % W as f32, west, east, dice.from(0.68, 0.86), dice.from(0.42, 0.56), tall));
        x += (west + east) * 0.5 * dice.from(0.62, 1.35);
    }
    all
}

/// Water gathers where the hills are lowest.
fn lowest(hills: &[Hill]) -> f32 {
    let over = |x: f32| {
        let one = |h: &Hill| {
            let d = apart(h.0, x);
            h.5 * (1.0 - d.abs() / if d < 0.0 { h.1 } else { h.2 }).max(0.0)
        };
        hills.iter().map(one).sum::<f32>()
    };
    (0..64).map(|k| k as f32 * W as f32 / 64.0).min_by(|a, b| over(*a).total_cmp(&over(*b))).unwrap_or(0.0)
}

/// Wooded hills on the other side of the country: strip 2.
fn hills(look: &Look, dice: &mut Dice) -> Vale {
    // How high, how likely a lake is, how open the woods are.
    let (high, water, open) = match look.horizon {
        Peaks => ((22.0, dice.from(46.0, 68.0)), 0.35, 0.0),
        Lone => ((14.0, dice.from(30.0, 52.0)), 0.80, 0.04),
        Ridges => ((26.0, dice.from(48.0, 72.0)), 0.25, -0.08),
        Gorge => ((14.0, dice.from(28.0, 46.0)), 0.40, 0.0),
        Tables => ((14.0, dice.from(30.0, 54.0)), 0.30, 0.10),
        Plain => ((2.0, dice.from(6.0, 14.0)), 1.0, 0.02),
        Woods => ((16.0, dice.from(30.0, 46.0)), 0.80, -0.20),
    };
    let hills = downs(dice, high);
    // Where the land is low, water draws the eye. One sees it between the trees from level ground, so the land leans
    // towards us there.
    let plain = look.horizon == Plain;
    let low = matches!(look.horizon, Plain | Lone | Woods);
    let first = lowest(&hills);
    let mut lakes = Vec::new();
    for k in 0..if low { 2 } else { 1 } {
        if dice.roll() < water {
            let x = first + k as f32 * (W as f32 * 0.5 + dice.from(-260.0, 260.0));
            let wide = if plain { dice.from(280.0, 480.0) } else { dice.from(130.0, 230.0) };
            lakes.push(Lake {
                x: x % W as f32,
                z: if low { 136.0 } else { 122.0 },
                wide,
                deep: if plain { 44.0 } else { 34.0 },
            });
        }
    }
    Vale {
        hills,
        lakes,
        deep: 170,
        rise: if low { 0.42 } else { 0.30 },
        unrest: if plain { 4.0 } else { 14.0 },
        trees: (7.0, 17.0),
        open: open + dice.from(-0.10, 0.10),
        kinds: look.kinds,
        tint: look.tint,
        mist: (dice.from(0.25, 0.65), 12.0),
        seed: look.salt.wrapping_add(45),
    }
}

/// Slopes with groves and meadows, nearer: strip 3.
fn slopes(look: &Look, dice: &mut Dice) -> Vale {
    let (high, open) = match look.horizon {
        Peaks => ((20.0, dice.from(48.0, 72.0)), 0.05),
        Lone => ((12.0, dice.from(28.0, 52.0)), 0.08),
        Ridges => ((24.0, dice.from(50.0, 76.0)), 0.0),
        Gorge => ((10.0, dice.from(26.0, 48.0)), 0.04),
        Tables => ((12.0, dice.from(32.0, 60.0)), 0.14),
        Plain => ((1.0, dice.from(5.0, 16.0)), 0.10),
        Woods => ((12.0, dice.from(32.0, 52.0)), -0.08),
    };
    Vale {
        hills: downs(dice, high),
        lakes: Vec::new(),
        deep: 200,
        rise: 0.42,
        unrest: if look.horizon == Plain { 6.0 } else { 14.0 },
        trees: (22.0, 50.0),
        open: open + dice.from(-0.10, 0.10),
        kinds: look.kinds,
        tint: look.tint,
        mist: (dice.from(0.20, 0.52), 14.0),
        seed: look.salt.wrapping_add(65),
    }
}

/// The edge of the wood: groves and clearings take turns, and in the clearings stands a giant, a young tree, a dead
/// one, or nothing.
fn edge(look: &Look, dice: &mut Dice) -> Edge {
    let dense = match look.horizon {
        Woods | Ridges => dice.from(1.0, 1.3),
        Plain | Tables => dice.from(0.7, 0.95),
        _ => dice.from(0.8, 1.15),
    };
    let from = dice.from(0.0, W as f32);
    let (mut groups, mut gaps) = (Vec::new(), Vec::new());
    let (mut x, mut grove) = (0.0, dice.roll() < 0.5);
    let single =
        |x: f32, tall: (f32, f32), lead: Kind| Group { x, wide: 10.0, many: 1, tall, lead, behind: 0 };
    // A land without a wall of mountains needs something near to look at: a giant in every other clearing.
    let flat = matches!(look.horizon, Plain | Woods | Lone);
    let old = if look.tint.dress == Dress::Snow {
        Kind::Pine
    } else {
        [Kind::Oak, Kind::Beech, Kind::Pine][(dice.roll() * 3.0) as usize]
    };
    let mut owed = flat;
    while x < W as f32 - 100.0 {
        if grove {
            let wide = dice.from(80.0, 210.0) * dense;
            let lead = look.kinds.pick(dice.from(0.1, 0.9));
            // Trees with wide crowns need more room.
            let room = if matches!(lead, Kind::Oak | Kind::Beech) { 1.5 } else { 1.0 };
            let many = (wide / (dice.from(22.0, 34.0) * room)).ceil() as i32;
            let top = dice.from(90.0, 126.0);
            let behind = (many as f32 * dice.from(0.3, 1.3)) as i32;
            groups.push(Group {
                x: from + x + wide * 0.5,
                wide,
                many,
                tall: (top * 0.68, top),
                lead,
                behind,
            });
            x += wide + dice.from(46.0, 90.0);
        } else {
            let gap = dice.from(120.0, 270.0) / dense;
            let at = from + x + gap * dice.from(0.25, 0.75);
            match (dice.roll() * 10.0) as i32 {
                _ if owed => groups.push(single(at, (122.0, 134.0), old)),
                0..4 => groups.push(single(at, (108.0, 126.0), look.kinds.pick(dice.from(0.3, 0.7)))),
                4..7 => groups.push(Group {
                    wide: 26.0,
                    many: 2,
                    ..single(at, (38.0, 66.0), look.kinds.pick(dice.roll()))
                }),
                7 => groups.push(single(at, (76.0, 94.0), Kind::Dead)),
                _ => {}
            }
            gaps.push(from + x + gap * 0.5);
            owed = flat && !owed;
            x += gap;
        }
        // Now and then two groves or two clearings follow each other.
        grove = if dice.roll() < 0.18 { grove } else { !grove };
    }
    let spot =
        |dice: &mut Dice| gaps[(dice.roll() * gaps.len() as f32) as usize % gaps.len()] + dice.swing() * 60.0;
    let many = |dice: &mut Dice, most: f32| (dice.roll() * (most + 0.999)) as usize;
    let (n, k) = (1 + many(dice, 4.0), many(dice, 2.0));
    let stones = (0..n)
        .map(|_| (spot(dice), dice.from(22.0, 46.0)))
        .map(|(x, wide)| Stone(x, wide, wide * 0.50))
        .collect();
    let logs = (0..k).map(|_| (spot(dice), dice.from(60.0, 96.0))).collect();
    let mut brooks: Vec<Brook> = Vec::new();
    for _ in 0..many(dice, 2.0) {
        // Two brooks side by side would run into each other.
        let x = spot(dice);
        if brooks.iter().all(|b| apart(b.0, x).abs() > 480.0) {
            brooks.push(Brook(x, dice.from(0.0, TAU)));
        }
    }
    // Boulders are weathered: grey and warm, with only a breath of the rock of the mountains. Blue slate would look like
    // a roof among the trees.
    let rock = mix(look.rock[1], rgb(126, 127, 120), 0.75);
    Edge {
        groups,
        stones,
        logs,
        brooks,
        kinds: look.kinds,
        rock,
        tint: look.tint,
        seed: look.salt.wrapping_add(85),
    }
}
