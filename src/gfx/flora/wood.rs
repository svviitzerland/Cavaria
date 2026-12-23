//! Wood: the round of stem, boughs and roots, the bark on them, and the stump that stays.
use super::STUMP;
use super::grow::{Grown, dice, lerp};
use super::kinds::{Bark, Kind, Skin};
use super::leaves::{Leaves, SNOW, snowed};
use super::sheet::{Beams, Dab, EAST, NONE, Picture, Sheet, WEST, hash, rgb, smooth, tones};
use glam::{Vec3, vec2, vec3};

/// One end of a stretch of wood: where it is, half its thickness, how far it is along the wood, and its light.
#[derive(Clone, Copy)]
pub struct End {
    pub at: Vec3,
    pub r: f32,
    pub way: f32,
    pub beams: Beams,
}

/// How the wood of a tree is painted: its bark, how tall the tree is, how much snow lies on it, on which sides the
/// ground is level (bit 0 west, bit 1 east), and its dice.
#[derive(Clone, Copy)]
pub struct Coat<'a> {
    pub bark: &'a Bark,
    pub tall: f32,
    pub snow: f32,
    pub sides: u8,
    pub seed: u32,
}

/// Half the thickness of the stem at its foot.
pub fn base(kind: &Kind, h: i32, seed: u32) -> f32 {
    let (young, old) = kind.habit.stem;
    lerp(young, old, (h as f32 - 5.0) / 5.0) * dice(seed, 2).range(0.9, 1.12)
}
/// How much the foot of a stem spreads at a height. In the ground it does not go on.
fn spread(y: f32, base: f32) -> f32 {
    1.0 + 0.55 * (-y.max(0.0) / (base * 0.9)).exp()
}

/// What is left of a tree after the axe: its foot, and the rings of its years.
pub fn stump(kind: &Kind, h: i32, coat: Coat) -> Picture {
    let (seed, snow) = (coat.seed, coat.snow);
    let base = base(kind, h, seed);
    let mut s = Sheet::new(40, 24, 3);
    roots(&mut s, base, coat);
    let end = |y: f32| End {
        at: vec3(0.0, y, 0.0),
        r: base * 1.1 * spread(y, base),
        way: y,
        beams: [0.9, 0.9, 0.9],
    };
    for k in 0..4 {
        limb(&mut s, end(k as f32 * STUMP / 4.0 - 1.0), end((k + 1) as f32 * STUMP / 4.0 - 1.0), coat);
    }
    let row = (s.foot.1 - STUMP as i32) * s.w;
    s.px[..row as usize].fill(NONE);
    // The cut leans a little towards us, so that its rings show.
    let r = vec2(base * 1.1 * spread(STUMP, base) + 0.4, base * 0.45);
    let heart = vec2(0.18 * base, 0.0);
    for (i, off) in s.around(vec2(0.0, STUMP - 0.5), r + 0.5) {
        let far = (off / r).length();
        if far > 1.0 {
            continue;
        }
        let ring = ((off - heart) / r).length() * base * 0.62;
        let dark = far > 0.86 || (ring + 0.5 * hash(i as i32, 1, seed)).fract() < 0.34;
        let own = rgb(kind.bark.wood);
        let own = if far > 0.86 { rgb(kind.bark.low.0) } else { own * if dark { 0.80 } else { 1.0 } };
        s.px[i] = Dab {
            z: 99.0,
            own,
            beam: vec2(0.72 - 0.10 * off.x / r.x, 0.72 + 0.10 * off.x / r.x),
            face: vec2(0.0, 0.5),
            beat: 0,
        };
    }
    if snow > 0.0 {
        cap(&mut s, r.x, snow, seed);
    }
    s.finish(coat.sides)
}
/// What is left of a tree that broke off: a splintered stub, leaning, with a dead bough or two.
pub fn snag(kind: &Kind, h: i32, coat: Coat) -> Picture {
    let seed = coat.seed;
    let base = base(kind, h, seed) * 1.15;
    let mut r = dice(seed, 5);
    let (high, lean) = (r.range(25.0, 40.0), r.range(-0.16, 0.16));
    let mut s = Sheet::new(40, 60, 3);
    roots(&mut s, base, coat);
    let end = |y: f32| End {
        at: vec3(lean * y, y, 0.0),
        r: base * (1.0 - 0.008 * y) * spread(y, base),
        way: y,
        beams: [0.9; 3],
    };
    for k in 0..6 {
        limb(&mut s, end(high * k as f32 / 6.0), end(high * (k + 1) as f32 / 6.0), coat);
    }
    for _ in 0..r.int(1, 3) {
        let (side, y) = (if r.chance(0.5) { 1.0 } else { -1.0 }, high * r.range(0.25, 0.45));
        let from = vec3(lean * y + side * base * 0.5, y, 1.0);
        let tip = from + vec3(side * r.range(5.0, 11.0), r.range(2.0, 7.0), 1.0);
        let twig = |at: Vec3, r: f32| End { at, r, way: y, beams: [0.85; 3] };
        limb(&mut s, twig(from, 1.5), twig(tip, 0.6), coat);
    }
    // It broke along the grain: long splinters on one side, pale where the fire has not been.
    let tilt = if r.chance(0.5) { 1.0 } else { -1.0 };
    for i in 0..s.px.len() {
        let (x, y) = (i as i32 % s.w - s.foot.0, s.foot.1 - i as i32 / s.w);
        let top = high * (0.62 + 0.10 * tilt * x as f32 / base) + 7.0 * hash(x.div_euclid(2), 3, seed);
        if y as f32 > top && (x as f32 - lean * y as f32).abs() < base * 1.2 {
            s.px[i] = NONE;
        } else if y as f32 > top - 2.0 && s.px[i].z > f32::MIN && hash(x, 4, seed) < 0.4 {
            s.px[i].own = rgb(kind.bark.wood);
        }
    }
    s.finish(coat.sides)
}
/// Snow on the cut of a stump.
fn cap(s: &mut Sheet, half: f32, snow: f32, seed: u32) {
    for (i, off) in s.around(vec2(0.0, STUMP + 0.5), vec2(half + 1.0, 4.0)) {
        let high = 3.4 * snow * (1.0 - (off.x / (half + 0.8)).powi(2)).max(0.0).sqrt()
            + 0.8 * hash(i as i32 % s.w, 9, seed);
        if off.y > -1.5 && off.y < high && off.x.abs() < half + 0.8 {
            let light = 0.62 + 0.10 * off.y - 0.10 * off.x / half;
            s.px[i] = Dab {
                z: 100.0,
                own: SNOW,
                beam: vec2(light, light + 0.2 * off.x / half).map(tones),
                face: vec2(0.0, 0.7),
                beat: 0,
            };
        }
    }
}

/// Paints stem, boughs and twigs, as thick as all they carry needs.
pub fn wood(s: &mut Sheet, kind: &Kind, g: &Grown, h: i32, leaves: &Leaves, coat: Coat) {
    let seed = coat.seed;
    let base = base(kind, h, seed);
    let all = g.wood[0].load.max(1e-3);
    let half = |j: usize| base * (g.wood[j].load / all).powf(0.46);
    // The stem gets thinner on its way up, and is never quite even. Its foot spreads.
    let girth = |j: usize| {
        let y = g.wood[j].at.y;
        half(j) * (1.10 - 0.42 * y / coat.tall + 0.12 * (hash(j as i32, 1, seed) - 0.5)) * spread(y, base)
    };
    let beams: Vec<Beams> = g.wood.iter().map(|j| leaves.beams(j.at, usize::MAX)).collect();
    roots(s, base, coat);
    for k in 1..g.wood.len() {
        let from = g.wood[k].from;
        let (ra, rb) =
            if k < g.stem { (girth(from), girth(k)) } else { (half(from).min(half(k) * 1.25), half(k)) };
        if rb < 0.26 {
            continue;
        }
        let end = |j: usize, r: f32| End { at: g.wood[j].at, r, way: g.wood[j].way, beams: beams[j] };
        limb(s, end(from, ra), end(k, rb), coat);
    }
}

/// The roots run out from the foot of the stem and into the ground. Where that falls away beside the tree, they go
/// straight down.
pub fn roots(s: &mut Sheet, base: f32, coat: Coat) {
    let mut r = dice(coat.seed, 3);
    for k in 0..r.int(2, 5) {
        let side = if (k + (coat.seed & 1) as i32) % 2 == 0 { -1.0 } else { 1.0 };
        let (out, high, front) =
            (base * r.range(1.7, 2.5), base * r.range(0.9, 1.6), base * r.range(-0.3, 0.9));
        let level = coat.sides >> u8::from(side > 0.0) & 1 == 1;
        let x = |out: f32| side * if level { out } else { out.min(6.5) };
        let ends = [
            (vec3(x(base * 0.45), high, front * 0.5), 0.52),
            (vec3(x(base * 1.05), high * 0.32, front), 0.40),
            (vec3(x(lerp(base, out, 0.65)), base * 0.08, front), 0.26),
            (vec3(x(out), -2.5, front), 0.16),
        ];
        for w in ends.windows(2) {
            let end = |(at, r): (Vec3, f32)| End { at, r: base * r, way: at.x.abs(), beams: [0.8, 0.8, 0.6] };
            limb(s, end(w[0]), end(w[1]), Coat { tall: 200.0, seed: coat.seed ^ k as u32, ..coat });
        }
    }
}

/// One stretch of wood, round, with the shade of the leaves on it.
pub fn limb(s: &mut Sheet, a: End, b: End, coat: Coat) {
    let d = (b.at - a.at).truncate();
    let flat = d.length().max(1e-3);
    let mid = (a.at + b.at).truncate() * 0.5;
    let thick = a.r.max(b.r).max(0.5);
    for (i, off) in s.around(mid, d.abs() * 0.5 + thick + 0.5) {
        let p = off + mid - a.at.truncate();
        let t = (p.dot(d) / (flat * flat)).clamp(0.0, 1.0);
        let r = lerp(a.r, b.r, t).max(0.5);
        if (p - d * t).length() > r {
            continue;
        }
        // Across the limb from its left (or lower) side to the other.
        let u = ((p.x * d.y - p.y * d.x) / flat / r).clamp(-1.0, 1.0);
        let round = (1.0 - u * u).sqrt();
        let (own, tilt, dent) = skin(coat, u, lerp(a.way, b.way, t), r, a.at.y + d.y * t);
        let n = (vec3(u * d.y / flat, -u * d.x / flat, round) + vec3(tilt, 0.0, 0.0)).normalize_or_zero();
        let [sw, se, sky]: Beams = std::array::from_fn(|k| lerp(a.beams[k], b.beams[k], t));
        let side = |l: Vec3, through: f32| {
            (0.05 + 0.24 * sky * (0.6 + 0.4 * n.y.max(0.0)) + 0.80 * n.dot(l).max(0.0) * through) * dent
        };
        let beam = vec2(side(WEST, sw), side(EAST, se)).map(tones);
        let d = Dab { z: lerp(a.at.z, b.at.z, t) + r * round, own, beam, face: n.truncate() * 0.9, beat: 0 };
        s.put(i, snowed(d, coat.snow, n.y, sky, hash(i as i32, 7, coat.seed)));
    }
}

/// Bark at a place of a limb: its colour, how it tilts to the side, and how much of the light its cracks leave.
fn skin(Coat { bark, tall, seed, .. }: Coat, u: f32, way: f32, r: f32, y: f32) -> (Vec3, f32, f32) {
    // Art pixels round the limb.
    let across = u.asin() * r;
    let cell = |wide: f32, high: f32, salt: u32| {
        let c = (across / wide).floor() as i32;
        hash(c, ((way + high * hash(c, 3, seed ^ salt)) / high).floor() as i32, seed ^ salt)
    };
    let up = smooth(tall * 0.30, tall * 0.62, y);
    let (low, high) = ((rgb(bark.low.0), rgb(bark.low.1)), (rgb(bark.high.0), rgb(bark.high.1)));
    let tone = |t: f32| low.0.lerp(low.1, t).lerp(high.0.lerp(high.1, t), up);
    let thin = r < 1.7;
    let (own, tilt, dent) = match bark.skin {
        _ if thin => (tone(0.5), 0.0, 1.0),
        Skin::Cracked => {
            // Ridges between cracks that wander up the stem, part and meet again.
            let bend = |j: i32| {
                let (at, f) = ((way / 9.0).floor() as i32, (way / 9.0).fract());
                lerp(hash(j, at, seed), hash(j, at + 1, seed), f * f * (3.0 - 2.0 * f)) * 3.4 - 1.7
            };
            let k = (across / 3.4).round() as i32;
            let gaps = (k - 1..=k + 1).map(|j| (across - (j as f32 * 3.4 + bend(j)), j));
            let (gap, j) = gaps.min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap_or((9.0, 0));
            let open = hash(j, (way / 13.0) as i32, seed ^ 5) < 0.84;
            if gap.abs() < 0.6 && open {
                (tone(0.0), 0.0, 0.40)
            } else {
                let edge = smooth(2.0, 0.6, gap.abs()) * f32::from(u8::from(open));
                (tone(cell(4.0, 12.0, 1)), -gap.signum() * 0.35 * edge, 1.0)
            }
        }
        Skin::Smooth => {
            // Tight grey skin with a dark fold here and there, longer across than along.
            let fold = cell(5.0, 3.0, 3) < 0.15;
            (tone(cell(2.0, 17.0, 1)), 0.0, if fold { 0.62 } else { 1.0 })
        }
        Skin::Paper => {
            let band = (way / 2.0).floor() as i32;
            let old = smooth(tall * 0.16, tall * 0.02, y);
            let scar = hash((u * 1.8 + 7.0).floor() as i32, band, seed ^ 4) < 0.20 + old * 0.45;
            if scar { (rgb([62, 56, 54]), 0.0, 0.8) } else { (tone(hash(band, 5, seed)), 0.0, 1.0) }
        }
        Skin::Plates => {
            let edge = cell(3.0, 6.0, 3) < 0.28;
            (tone(cell(3.0, 6.0, 1)), 0.0, if edge { lerp(0.52, 0.76, up) } else { 1.0 })
        }
        Skin::Scales => (tone(cell(2.0, 3.0, 1)), 0.0, if cell(2.0, 3.0, 3) < 0.26 { 0.68 } else { 1.0 }),
        Skin::Rings => {
            let ring = (way / 3.6 + 0.12 * across).fract();
            (tone(cell(9.0, 3.6, 1)), 0.0, if ring < 0.28 { 0.55 } else { 1.0 })
        }
        Skin::Bare => (tone(cell(2.0, 16.0, 1)), 0.0, if cell(1.5, 18.0, 3) < 0.22 { 0.55 } else { 1.0 }),
    };
    // Moss climbs up the foot in patches.
    let moss = bark.moss * smooth(26.0, 0.0, y) * smooth(1.0, 2.2, r) + 0.35 * (cell(3.0, 5.0, 2) - 0.75);
    (own.lerp(rgb([86, 98, 50]), smooth(0.35, 0.8, moss) * 0.75), tilt, dent)
}
