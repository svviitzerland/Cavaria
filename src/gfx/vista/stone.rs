//! Rock that stands by itself: towers, arches, crags, columns of basalt. Each is carved out of its outline as a body with
//! depth, layers and cracks, so that light and shade lie on it as they do on real stone.

use super::W;
use super::base::{Noise, Rgb, hash, lerp, mix, rgb, smooth, tones};
use super::brush::Dab;
use super::tree::{Dice, EAST, SKY, Sprite, V3, WEST, dot, unit};
use super::waste::cell;

/// What a rock is made of and how it weathers.
#[derive(Clone, Copy)]
pub struct Grain {
    pub dark: Rgb,
    pub pale: Rgb,
    /// How far hard layers stand out over soft ones, how thick a layer is, and how much it dips from west to east.
    pub bed: f32,
    pub thick: f32,
    pub dip: f32,
    /// How deep upright cracks go, and how far they are apart.
    pub crack: f32,
    pub apart: f32,
    /// How far the buttresses of a wall stand out between its gullies, and how wide they are.
    pub bay: (f32, f32),
    /// How far in from its edge the body is round.
    pub round: f32,
    /// How strongly its layers differ in colour.
    pub bands: f32,
    /// The colour of single layers between the others, if it has such.
    pub vein: Option<Rgb>,
    /// Width of the columns it cooled into, 0 when it has none.
    pub columns: f32,
    /// How high over its foot the wall steps back: each step is the top of an older flow. 0 where there is none.
    pub ledges: [f32; 2],
    /// How much it shines, as glass does.
    pub gloss: f32,
    /// The colour of the ash that lies on its ledges, if any fell here.
    pub dust: Option<Rgb>,
    pub seed: u32,
}
impl Grain {
    /// Plain rock: no layers of another colour, no ledges, no columns, no shine.
    pub fn new(dark: Rgb, pale: Rgb, seed: u32) -> Self {
        Self {
            dark,
            pale,
            bed: 1.0,
            thick: 8.0,
            dip: 0.0,
            crack: 3.0,
            apart: 9.0,
            bay: (0.0, 40.0),
            round: 9.0,
            bands: 0.6,
            vein: None,
            columns: 0.0,
            ledges: [0.0; 2],
            gloss: 0.0,
            dust: None,
            seed,
        }
    }
}
/// The sky as black glass throws it back.
const GLINT: Rgb = rgb(132, 142, 166);
/// Old ground between two flows of lava.
const BAKED: Rgb = rgb(150, 80, 56);

/// Hard and soft layers over the height of a rock: 1 stands out, 0 is worn back.
fn layer(g: &Grain, x: f32, y: f32) -> f32 {
    let bend = Noise::new(9, 60.0, g.seed.wrapping_add(1)).at(x, y) * g.thick;
    // Some layers are thick, some thin.
    let v = (y + x * g.dip + bend) / g.thick;
    let v = v + 0.75 * (v * 1.7 + g.seed as f32 % 7.0).sin() + 0.45 * (v * 0.61).sin();
    let (i, t) = (v.floor(), v - v.floor());
    let one = |k: f32| hash(k as i32, 1, g.seed);
    // Each layer has its own hardness, with a sharp step from one to the next.
    lerp(one(i), one(i + 1.0), smooth(0.80, 1.0, t))
}

/// Carves a rock that reaches `side` to the left and right, `up` over its foot and `down` under it. `inside` tells how far
/// a place lies inside the rock and how far inside the rubble at its foot, in art pixels. Rubble has no layers and no cracks.
pub fn carve(side: f32, up: f32, down: f32, g: &Grain, inside: impl Fn(f32, f32) -> (f32, f32)) -> Sprite {
    let mut s = Sprite::new(side, up, down);
    let (w, h) = (s.w as usize, s.h as usize);
    let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, g.seed.wrapping_add(k));
    let (jag, split, fine) =
        (n(300, 7.0, 11), n((W as f32 / g.apart) as i32, g.apart * 7.0, 12), n(520, 4.0, 13));
    let wind = n(60, 30.0, 14);
    let gully = n((W as f32 / g.bay.1.max(8.0)) as i32, g.bay.1.max(8.0) * 3.2, 17);
    let foot = (s.foot.0 as f32, s.foot.1 as f32);
    let at = |i: usize| ((i % w) as f32 - foot.0, foot.1 - (i / w) as f32);
    // How far the rock comes towards us at each place, less than 0 where there is none, and how much of it is rubble.
    let body: Vec<(f32, f32)> = (0..w * h)
        .map(|i| {
            let (x, y) = at(i);
            let hard = layer(g, x, y);
            let (rock, rubble) = inside(x + 2.2 * wind.at(x, y), y);
            let loose = smooth(0.0, 2.5, rubble + 1.5 * jag.at(x * 0.5, y * 0.5));
            let even = rock.max(rubble);
            let rock = even + 1.3 * jag.at(x, y) + g.bed * (hard - 0.5) * (1.0 - loose);
            if rock <= 0.0 {
                return (-1.0, 0.0);
            }
            let bulge = 1.0 - (rock / g.round).min(1.0);
            let pillar = if g.columns > 0.0 {
                // Three of the six sides of a column face us; here and there one stands back.
                let (k, t) = column(g, x, y);
                (3.2 * t.min(1.0 - t)).min(1.0) - 0.35 * hash(k, 4, g.seed)
            } else {
                // A crack is narrow and deep, the rock between two of them is a rounded pillar. Whole parts of a wall have none.
                let whole = 0.8 * smooth(-0.05, 0.35, wind.rough(x * 0.7 + 900.0, y * 0.4, 2));
                lerp(smooth(0.0, 0.42, split.at(x + 9.0 * wind.at(x + 300.0, y * 0.6), y).abs()), 0.8, whole)
            };
            let stone = g.bed * 1.4 * hard + g.crack * pillar + lerp(0.7, 0.1, g.gloss) * fine.at(x, y);
            // Gullies are sharp, the buttresses between them broad, and each goes its own way down.
            let stone = stone
                + g.bay.0
                    * gully.rough(x + 0.3 * g.bay.1 * wind.at(x, y * 0.5), y, 2).abs().min(0.45).powf(0.7)
                    * 1.7;
            // Rubble comes towards us the lower it lies, in cones with furrows between them.
            let scree =
                0.55 * rubble.max(0.0) + 2.6 * jag.at(x * 0.22, y * 0.12) + 1.5 * fine.rough(x * 0.7, y, 2);
            // Every older flow stands out in front of the one that lies on it.
            let front = if g.ledges[0] > 0.0 { 6.0 * (2 - tier(g, x, y).0) as f32 } else { 0.0 };
            // Glass breaks along planes: a plate of it has a roof, not a belly.
            let belly = if g.gloss > 0.0 {
                even.clamp(0.0, g.round * 3.0) * 0.72
            } else {
                (1.0 - bulge * bulge).sqrt() * g.round
            };
            (belly + lerp(stone, scree, loose) + front, loose)
        })
        .collect();
    let read = |x: i32, y: i32| {
        if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
            body[y as usize * w + x as usize].0
        } else {
            -1.0
        }
    };
    let bands = n(5, g.thick * 1.7, 15);
    let stain = n(330, 90.0, 16);
    // Dark rock shows its shape only by the light on it.
    let gain = lerp(1.28, 1.0, smooth(0.36, 0.60, g.pale[1]));
    for i in 0..w * h {
        let (here, loose) = body[i];
        if here < 0.0 {
            continue;
        }
        let ((x, y), (c, r)) = (at(i), ((i % w) as i32, (i / w) as i32));
        let or = |v: f32| if v < 0.0 { (here - 2.2).max(0.0) } else { v };
        let (gx, gy) = (
            (or(read(c + 1, r)) - or(read(c - 1, r))) * 0.5,
            (or(read(c, r - 1)) - or(read(c, r + 1))) * 0.5,
        );
        let mut face: V3 = unit([-gx, -gy + 0.10, 1.15]);
        let (mut shine, mut plane) = (0.0, 0.0);
        if g.gloss > 0.0 && loose < 0.5 {
            // Glass breaks into smooth shells: each is one plane, and some of them throw the sky back.
            let (_, id) = cell((x + 2048.0).rem_euclid(W as f32), y * 0.5 + 300.0, 3.5 + g.round, g.seed);
            let turn = |k: f32| 0.95 * ((id * k).fract() - 0.5);
            face = unit([face[0] + turn(17.0), face[1] + turn(31.0), face[2]]);
            plane = 0.9 * face[1] - 0.5 * face[0].abs() + 0.5 * (id - 0.5);
            // Low down there is less sky to throw back. Its upper edges catch it, here and there.
            let edge = if read(c, r - 1) < 0.0 { smooth(-0.10, 0.20, wind.at(x * 4.0, 40.0)) } else { 0.0 };
            shine = g.gloss
                * (1.0 - 2.0 * loose)
                * (0.75 * smooth(0.46, 0.66, face[1] + 0.20 * face[0].abs()) * smooth(-0.2, 0.7, y / up))
                    .max(1.9 * edge);
        }
        let past = |l: V3| {
            let mut left = 1.0f32;
            for k in [1.5, 3.0, 5.0, 8.0, 12.0, 17.0] {
                let over =
                    read(c + (l[0] * k).round() as i32, r - (l[1] * k).round() as i32) - here - l[2] * k;
                left = left.min(1.0 - smooth(0.0, 2.0, over));
            }
            left
        };
        let sky = 0.35 + 0.65 * past(SKY);
        let lit = |l: V3| {
            (0.05 + 0.24 * sky * (0.6 + 0.4 * face[1]) + 0.78 * dot(face, l).max(0.0) * past(l)) * gain
        };
        let t =
            0.5 + 0.9 * bands.rough(x * 0.3, y + x * g.dip, 2) + 0.35 * (layer(g, x, y) - 0.5) + 2.0 * plane;
        let worn = 1.0 - 0.10 * smooth(0.05, 0.5, stain.at(x, y * 0.5));
        let own = mix(g.dark, g.pale, (0.5 + (t - 0.5) * g.bands).clamp(0.0, 1.0));
        let own = g.vein.map_or(own, |v| {
            mix(own, v, 0.75 * smooth(0.16, 0.26, bands.rough(x * 0.2 + 700.0, (y + x * g.dip) * 1.3, 2)))
        });
        // The ground on which a younger flow came down was baked red.
        let own = match tier(g, x, y) {
            (1.., up) => mix(own, BAKED, 0.75 * smooth(7.0, 3.0, up + 3.0 * fine.at(x, y))),
            _ => own,
        };
        // Rubble is a mixture of all that fell down.
        let own = mix(
            own,
            mix(g.dark, g.pale, 0.50 + 0.30 * fine.rough(x, y, 2)),
            0.74 * loose * if g.ledges[0] > 0.0 { 0.7 } else { 1.0 },
        )
        .map(|v| v * lerp(worn, 1.0, loose));
        let own = mix(own, GLINT, 0.36 * shine);
        // Ash lies on the ledges and all through the rubble. Glass is too smooth for it.
        let own = g.dust.map_or(own, |ash| {
            let ledge =
                smooth(0.34, 0.60, face[1] + 0.22 * fine.rough(x * 0.6, y, 2) + 0.16 * wind.at(x + 700.0, y));
            mix(own, ash, lerp(0.46 * ledge * (1.0 - g.gloss), 0.24 + 0.14 * ledge, loose))
        });
        s.put(
            i,
            0.0,
            Dab {
                own,
                west: tones(lit(WEST), 9.0, 0.0),
                east: tones(lit(EAST), 9.0, 0.0),
                snow: 0.7 * face[1].max(0.0) + 0.15,
                leaf: 0.0,
            },
        );
    }
    s
}

/// A tower of layered rock as wind and frost leave it: a shaft or a few that lean on each other, broken tops, and a foot of
/// rubble. `wide` is half its width.
pub fn tower(tall: f32, wide: f32, g: &Grain, dice: &mut Dice) -> Sprite {
    let foot = tall * dice.from(0.18, 0.40);
    // The main shaft, and lower ones beside it.
    let mut parts = vec![[0.0, wide, tall, dice.swing() * 0.08]];
    for side in [-1.0, 1.0] {
        for step in 0..(dice.roll() * 2.6) as i32 {
            let w = wide * dice.from(0.25, 0.70);
            parts.push([
                side * (wide * dice.from(0.7, 1.0) + w * (0.5 + 0.8 * step as f32)),
                w,
                tall * dice.from(0.35, 0.88) / (1.0 + 0.4 * step as f32),
                dice.swing() * 0.05,
            ]);
        }
    }
    let side = parts.iter().map(|p| p[0].abs() + p[1]).fold(wide, f32::max);
    let seed = g.seed as f32 % 512.0;
    let (top, girth, slant) = (
        Noise::new(76, 40.0, g.seed.wrapping_add(21)),
        Noise::new(40, 17.0, g.seed.wrapping_add(22)),
        dice.swing() * 0.35,
    );
    // Now and then a hard slab lies on top of a softer neck.
    let (neck, cap) =
        if dice.roll() < 0.30 { (dice.from(0.16, 0.34), dice.from(0.80, 0.88)) } else { (0.0, 1.0) };
    let (west, east) = (side * dice.from(0.8, 1.2), side * dice.from(0.8, 1.2));
    carve(side + foot * 1.6, tall * 1.1, 10.0, g, |x, y| {
        let mut most = f32::MIN;
        for [cx, w, high, lean] in &parts {
            let u = x - cx - lean * y;
            let up = (y / high).clamp(0.0, 1.0);
            let half = w
                * (1.10 - 0.26 * up - neck * smooth(0.40, cap - 0.06, up) * smooth(cap + 0.05, cap, up)
                    + 0.22 * girth.at(cx + seed, y));
            let brim = high * (0.96 - 0.12 * (u / w).abs().powi(3).min(1.5))
                + slant * u * 0.5
                + high * 0.12 * top.rough(x + seed, 3.0, 1);
            most = most.max((half - u.abs()).min((brim - y) * 0.8));
        }
        // Rubble at the foot lies as steep as it can.
        let heap = (foot * (0.92 + 0.3 * top.at(x + seed, 50.0)) - y) * 0.62
            + if x < 0.0 { west + x } else { east - x } * 0.62;
        (most, heap.min((foot * (1.05 + 0.5 * top.at(x + seed, 50.0)) - y) * 0.8))
    })
}

/// A wall of rock that wind and frost broke through: `half` its half width, `tall` its height. The hole lies off its middle,
/// and the wall is worn down on one side.
pub fn arch(half: f32, tall: f32, g: &Grain, dice: &mut Dice) -> Sprite {
    let side = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
    let (mid, hole) = (half * dice.from(0.05, 0.40), half * dice.from(0.30, 0.44));
    let (roof, sill) = (tall * dice.from(0.62, 0.78), tall * dice.from(0.0, 0.16));
    let (drop, lean) = (dice.from(0.30, 0.62), dice.swing() * 0.25);
    let seed = g.seed as f32 % 512.0;
    let (top, torn) =
        (Noise::new(56, 40.0, g.seed.wrapping_add(31)), Noise::new(90, 24.0, g.seed.wrapping_add(32)));
    // A second, smaller window high up in some of them.
    let small = if dice.roll() < 0.35 { hole * 0.34 } else { 0.0 };
    carve(half * 1.6, tall * 1.15, 10.0, g, |x, y| {
        let u = x * side;
        let v = u / half;
        // High on the thick side, falling to the thin one in steps.
        let step = drop * smooth(0.35, 1.05, v) + 0.16 * smooth(-0.55, -1.0, v);
        let back = tall * (1.0 - step) + tall * 0.16 * top.rough(x + seed, 2.0, 2);
        let flank = half * (1.10 - 0.30 * (y / tall).clamp(0.0, 1.0) + 0.10 * torn.at(x + seed, y)) - u.abs();
        let rubble = ((tall * 0.16 - y) * 0.6 + (half * 1.12 - u.abs()) * 0.6)
            .min((tall * (0.17 + 0.12 * torn.at(x + seed, 3.0)) - y) * 0.8);
        let wall = flank.min((back - y) * 0.85);
        let gone = |cx: f32, low: f32, high: f32, wide: f32| {
            let (a, b) = ((u - cx - lean * (y - low)) / wide, (y - low) / (high - low));
            let b = if b < 0.0 { b * 0.7 } else { b };
            (1.0 - (a.abs().powf(2.2) + b.abs().powf(2.0)).powf(0.47)) * wide.min(high - low)
                + 2.6 * torn.rough(x + seed + 200.0, y, 2)
        };
        let window =
            if small > 0.0 { gone(mid - hole * 1.75, roof * 0.55, roof * 0.86, small) } else { f32::MIN };
        let hollow = (-gone(mid, sill, roof, hole)).min(-window);
        (wall.min(hollow), rubble.min(hollow))
    })
}

/// A crag: what is left of the throat of a mountain that burnt out. Upright slabs, torn, a few tops, none in the middle.
pub fn crag(tall: f32, wide: f32, g: &Grain, dice: &mut Dice) -> Sprite {
    // A long ridge has more slabs than a single crag, and it is not much lower at its ends.
    let long = wide / tall;
    let many = (dice.from(5.0, 8.0) * long.max(1.0).sqrt()) as i32;
    let fall = lerp(0.80, 0.52, smooth(0.9, 1.8, long));
    let lead = dice.from(-0.45, 0.45) * wide;
    // They all broke along the same lines, so most lean the same way.
    let lean = dice.swing() * 2.4;
    let mut slabs = vec![[lead, wide / many as f32 * dice.from(1.4, 2.4), tall, lean]];
    for k in 0..many {
        let x = wide * ((k as f32 + dice.roll()) / many as f32 * 2.0 - 1.0) * 0.9;
        let high = tall * (1.0 - fall * ((x - lead) / wide).abs().powf(0.8)) * dice.from(0.55, 1.0);
        slabs.push([x, wide / many as f32 * dice.from(0.9, 2.1), high, lean + dice.swing() * 1.4]);
    }
    let seed = g.seed as f32 % 512.0;
    let torn = Noise::new(110, 20.0, g.seed.wrapping_add(41));
    let skirt = if g.gloss > 0.0 { 0.4 } else { 1.0 };
    let (foot, west, east) =
        (tall * skirt * dice.from(0.16, 0.28), wide * dice.from(0.9, 1.3), wide * dice.from(0.9, 1.3));
    carve(wide * 1.5 + foot * 1.8, tall * 1.12, 10.0, g, |x, y| {
        let wild = tall * 0.07 * torn.rough(x + seed, y * 0.6, 3);
        let mut most = f32::MIN;
        for [cx, w, high, slant] in &slabs {
            let u = x - cx;
            let flank = w * (1.40 - 1.05 * (y / high).clamp(0.0, 1.0)) - u.abs() + 0.5 * wild;
            most = most.max(flank.min((high + slant * u - y + wild) * 0.5));
        }
        let away = if x < 0.0 { west + x } else { east - x };
        (most, ((foot - y) * 0.85 + away * 0.56 + 0.3 * wild).min((foot * 1.25 - y) * 0.8 + 0.6 * wild))
    })
}

/// A long ridge of black glass: plates of it were pushed up side by side and lean one way, each with a steep face and a long
/// back. One stands highest, off the middle, and towards both ends the ridge sinks into the ground.
pub fn ridge(half: f32, tall: f32, g: &Grain, dice: &mut Dice) -> Sprite {
    let way = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
    let lead = dice.from(-0.42, 0.42);
    let mut plates = vec![[lead * half, tall, dice.from(0.18, 0.30), dice.from(0.9, 1.4)]];
    let mut u = -0.94;
    while u < 0.94 {
        let off = (u - lead) / if u < lead { 1.0 + lead } else { 1.0 - lead };
        let high = tall * (1.0 - 0.78 * off.abs().powf(1.2)) * dice.from(0.58, 0.96);
        plates.push([u * half, high, dice.from(0.16, 0.42), dice.from(0.8, 1.7)]);
        u += high.max(tall * 0.2) * dice.from(0.26, 0.85) / half;
    }
    let seed = g.seed as f32 % 512.0;
    let torn = Noise::new(130, 16.0, g.seed.wrapping_add(51));
    let foot = tall * dice.from(0.05, 0.11);
    carve(half + tall * 1.8, tall * 1.10, 10.0, g, |x, y| {
        let wild = tall.sqrt() * 0.34 * torn.rough(x + seed, y * 0.7, 3);
        let mut most = f32::MIN;
        for [cx, high, face, back] in &plates {
            let (u, left) = ((x - cx) * way, high - y);
            // Both sides are straight, the back long and the face steep.
            let inside = ((u + left * back) / (1.0 + back * back).sqrt())
                .min((left * face - u) / (1.0 + face * face).sqrt());
            most = most.max(inside);
        }
        let heap = (foot * (1.0 + 1.6 * torn.at(x * 0.4 + seed, 90.0)) - y) * 0.7
            + (half * 0.9 + foot - x.abs()).min(0.0) * 0.4;
        // It stands in the ash up to an uneven line.
        let sunk = y + 4.0 + 5.0 * torn.rough(x * 0.5 + seed, 200.0, 2);
        ((most + 0.7 * wild).min(sunk), heap.min(sunk))
    })
}

/// A long wall of rock: `line` tells how high it stands from its west end (-1) to its east end (1), as a share of `tall`.
/// Blocks that broke off lie at its foot. Basalt stands in columns.
pub fn cliff(half: f32, tall: f32, g: &Grain, line: impl Fn(f32) -> f32) -> Sprite {
    let torn = Noise::new(60, 24.0, g.seed.wrapping_add(61));
    let foot = tall * if g.columns > 0.0 { 0.24 } else { 0.36 };
    let many = (half / g.columns.max(1.0)) as i32 + 1;
    let tops = if g.columns > 0.0 { broken(many, tall, g, &line) } else { Vec::new() };
    carve(half + foot + 0.3 * tall, tall * 1.15, 10.0, g, |x, y| {
        // Cones of rubble under the gullies, some halfway up the wall.
        let heap = foot * (0.75 + 1.5 * torn.rough(x * 0.8 + 700.0, 1.0, 2)) - y;
        let mut heap = heap * 0.8 + (half + foot * 0.4 - x.abs()).min(0.0) * 0.6;
        if g.columns <= 0.0 {
            let high = tall * (line(x / half) + 0.10 * torn.rough(x + 300.0, 1.0, 3));
            // Its ends are worn down like everything else, never cut off upright.
            let wall = half - x.abs() + 7.0 * torn.rough(x, y, 2) - 0.45 * y + 0.2 * tall;
            return (wall.min(high - y), heap);
        }
        // A column stands whole or is broken off.
        let own = |x: f32| tops[((x / g.columns).floor() as i32 + many).clamp(0, 2 * many) as usize];
        let mut high = own(bent(g, x, y));
        for l in g.ledges.into_iter().filter(|l| *l > 0.0) {
            if high > l - 3.0 && high < l + 0.14 * tall {
                // What was left of the younger flow fell down: the older one lies bare.
                high = l;
            } else if high > l && y > l - 2.0 {
                heap = heap.max((l + foot * (0.26 + 0.9 * torn.rough(x * 1.1 + l * 9.0, 3.0, 2)) - y) * 0.8);
            }
        }
        // Ash and broken rock lie on every step, as steep as they can.
        if y > high - 2.0 {
            let mean = (-4..=4).map(|k| own(x + k as f32 * g.columns * 1.5)).sum::<f32>() / 9.0;
            heap = heap.max((mean + 0.10 * tall * torn.rough(x + 500.0, 2.0, 2) - 0.02 * tall - y) * 0.8);
        }
        ((half + 2.0 - x.abs()).min(high - y), heap)
    })
}

/// How high each column of a wall still stands, `many` to each side of its middle. It keeps its height over a number of
/// them and then breaks down by a step. Towards its ends fewer and lower ones are left.
fn broken(many: i32, tall: f32, g: &Grain, line: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut high = 0.0;
    (-many..=many)
        .map(|k| {
            let u = k as f32 / many as f32;
            let goal = tall * line(u) * lerp(0.10, 1.0, smooth(1.0, 0.66, u.abs()));
            if (goal - high).abs() > lerp(2.0, 3.0 + 0.11 * tall, hash(k, 8, g.seed)) {
                high = goal;
            }
            let gone = if hash(k / 2, 10, g.seed) < 0.05 { 0.10 * tall } else { 0.0 };
            high + 2.6 * (hash(k, 9, g.seed) - 0.5) - gone
        })
        .collect()
}

/// How many ledges lie below a place, and how high it is over the last of them.
fn tier(g: &Grain, x: f32, y: f32) -> (i32, f32) {
    let mut at = (0, y);
    if g.ledges[0] > 0.0 {
        let bend = 3.0 * Noise::new(24, 40.0, g.seed.wrapping_add(4)).rough(x, 1.0, 2);
        for (n, l) in g.ledges.into_iter().enumerate() {
            if l > 0.0 && y > l + bend {
                at = (n as i32 + 1, y - l - bend);
            }
        }
    }
    at
}

/// Where the column that passes through a place has its foot: the columns of a wall lean and bend together.
fn bent(g: &Grain, x: f32, y: f32) -> f32 {
    x + g.columns * 1.5 * Noise::new(9, 90.0, g.seed.wrapping_add(3)).at(x, y) * (y / 30.0).clamp(0.0, 1.8)
}
/// Which column of basalt a place belongs to, and how far across it, from 0 to 1.
fn column(g: &Grain, x: f32, y: f32) -> (i32, f32) {
    let (n, _) = tier(g, x, y);
    // The upper flow was thinner: it cooled faster, into thinner columns.
    let v = bent(g, x, y) / (g.columns * if n == 1 { 0.74 } else { 1.0 });
    // They are not equally wide.
    let edge = |k: f32| k + 0.5 * (hash(k as i32, 7 + n, g.seed) - 0.5);
    let mut k = v.floor();
    if v < edge(k) {
        k -= 1.0;
    } else if v >= edge(k + 1.0) {
        k += 1.0;
    }
    (k as i32 + n * 5000, (v - edge(k)) / (edge(k + 1.0) - edge(k)))
}

/// A table mountain: a few blocks of different height side by side, upright walls broken by ledges, a level top, and a long
/// slope of rubble. `half` is half its width.
pub fn mesa(half: f32, tall: f32, g: &Grain, dice: &mut Dice) -> Sprite {
    // The highest block stands off the middle.
    let mut blocks = vec![[half * dice.from(-0.35, 0.35), half * dice.from(0.34, 0.60), 1.0]];
    for side in [-1.0, 1.0] {
        let mut x = blocks[0][0] + side * blocks[0][1];
        while x.abs() < half * 0.92 && dice.roll() < 0.85 {
            let w = half * dice.from(0.10, 0.34);
            blocks.push([x + side * w * 0.8, w, dice.from(0.50, 0.92)]);
            x += side * w * 1.8;
        }
    }
    let seed = g.seed as f32 % 512.0;
    let (top, torn, bay) = (
        Noise::new(60, 40.0, g.seed.wrapping_add(81)),
        Noise::new(90, 16.0, g.seed.wrapping_add(82)),
        Noise::new(36, 60.0, g.seed.wrapping_add(83)),
    );
    let foot = tall * dice.from(0.34, 0.52);
    let (ledge, tilt) = (dice.from(0.62, 0.84), dice.swing() * 0.12);
    carve(half + foot * 2.0, tall * 1.1, 10.0, g, |x, y| {
        let mut most = f32::MIN;
        for [cx, w, share] in &blocks {
            let u = x - cx;
            let high = tall * share;
            // Above the ledge the wall stands back.
            let back = 5.0 * smooth(ledge - 0.01, ledge + 0.01, y / high) + 7.0 * bay.at(x + seed, y).abs();
            let flank = w - u.abs() - back + 3.0 * torn.at(x + seed, y) - 0.10 * y;
            most = most.max(
                flank.min((high * (1.0 + tilt * u / half + 0.10 * top.rough(x + seed, 1.0, 3)) - y) * 0.9),
            );
        }
        // Rubble: cones of it below each gully of the wall.
        let heap = foot * (0.80 + 0.55 * bay.at(x + seed, 10.0)) - y;
        let away = blocks.iter().map(|[cx, w, _]| w - (x - cx).abs()).fold(f32::MIN, f32::max);
        (most, (heap + away.min(0.0) * 0.62) * 0.6)
    })
}
