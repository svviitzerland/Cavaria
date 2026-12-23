//! Leaves: sprays of them on every clump, what the year makes of them, and the light that finds its way through. Firs
//! and palms carry theirs on branches and fronds of their own.
use super::grow::{Clump, Grown, TILE, dice, lerp, swing};
use super::kinds::{Crown, Kind, Leaf, Tones, Year};
use super::sheet::{Beams, Dab, EAST, SKY, Sheet, WEST, hash, rgb, smooth, tones};
use super::wood::{Coat, End, limb};
use crate::sim::rng::Rng;
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

pub const SNOW: Vec3 = vec3(0.90, 0.93, 0.98);

/// Lays snow on a place that looks up into the open sky.
pub fn snowed(d: Dab, snow: f32, up: f32, sky: f32, chance: f32) -> Dab {
    if up * 0.80 + sky * 0.45 + chance * 0.16 < 1.36 - snow * 0.62 || snow <= 0.0 {
        return d;
    }
    Dab { own: SNOW, beam: (d.beam * 0.72 + 0.22).map(tones), ..d }
}

/// All clumps of leaves of a tree and what they keep back.
pub struct Leaves<'a> {
    pub all: &'a [Clump],
    pub flat: f32,
    pub thick: f32,
}
impl Leaves<'_> {
    /// The share of light from `l` that finds its way to `p`, past every clump but `own`.
    fn through(&self, p: Vec3, l: Vec3, thick: f32, own: usize) -> f32 {
        let squash = vec3(1.0, 1.0 / self.flat, 1.0);
        let l = l * squash;
        let ll = l.length_squared();
        let mut way = 0.0;
        for (i, c) in self.all.iter().enumerate() {
            let d = (c.at - p) * squash;
            let b = d.dot(l);
            let k = b * b - ll * (d.length_squared() - c.r * c.r);
            if k > 0.0 && i != own {
                let s = k.sqrt();
                if b + s > 0.0 {
                    way += (b + s - (b - s).max(0.0)) / (ll * c.r);
                }
            }
        }
        (-way * thick).exp()
    }
    pub fn beams(&self, p: Vec3, own: usize) -> Beams {
        let t = self.thick;
        [self.through(p, WEST, t, own), self.through(p, EAST, t, own), self.through(p, SKY, t * 0.55, own)]
    }
}

/// The colours a tree has in its leaves: none is quite as green as its neighbour, and each turns in its own time.
struct Palette {
    green: [Vec3; 3],
    gold: Option<[Vec3; 3]>,
    blossom: Option<[Vec3; 3]>,
    bloom: f32,
    fresh: f32,
    turned: f32,
    bare: f32,
}
impl Palette {
    fn new(leaf: &Leaf, year: Year, seed: u32) -> Self {
        let mut r = dice(seed, 4);
        let (warm, dark, own_time) = (swing(&mut r), swing(&mut r), r.range(-0.18, 0.18));
        let tint = vec3(1.0 + 0.13 * warm, 1.0 + 0.02 * warm, 1.0 - 0.14 * warm) * (1.0 - 0.14 * dark);
        let mix = |t: &Tones, k: Vec3| [t.0, t.1, t.2].map(|c| rgb(c) * k);
        let [fresh, turned, bare, _, bloom] = year.parts();
        let late = |v: f32| (v + own_time * (v * (1.0 - v) * 4.0)).clamp(0.0, 1.0);
        let gold = leaf.turned.as_ref().map(|t| mix(t, Vec3::ONE.lerp(tint, 1.2)));
        // Needles stay what they are the whole year round.
        let (turned, bare) = if gold.is_some() { (late(turned), late(bare)) } else { (0.0, 0.0) };
        let blossom =
            leaf.blossom.as_ref().filter(|_| bloom > 0.0).map(|t| mix(t, Vec3::ONE.lerp(tint, 0.25)));
        Self { green: mix(&leaf.green, tint), gold, blossom, bloom, fresh, turned, bare }
    }
    /// The colour of a leaf, `age` from old and shaded to young and sunny. None: it has fallen.
    fn pick(&self, age: f32, r: &mut Rng) -> Option<Vec3> {
        let (falls, turns) = (r.f(), r.f());
        let from = |[a, b, c]: [Vec3; 3]| {
            if age < 0.5 { a.lerp(b, age.max(0.0) * 2.0) } else { b.lerp(c, (age * 2.0 - 1.0).min(1.0)) }
        };
        // Blossom does not wait for the leaves, and in its few days it hides nearly all of them.
        if let Some(blossom) = self.blossom.filter(|_| r.f() < self.bloom * 0.94) {
            return Some(from(blossom));
        }
        if falls < self.bare {
            return None;
        }
        let v = from(self.gold.filter(|_| turns < self.turned).unwrap_or(self.green));
        Some(v * Vec3::ONE.lerp(vec3(1.12, 1.18, 0.80), self.fresh))
    }
}

/// Paints the sprays of leaves on every clump.
pub fn foliage(
    s: &mut Sheet,
    leaf: &Leaf,
    g: &Grown,
    leaves: &Leaves,
    beams: &[Beams],
    year: Year,
    seed: u32,
) {
    let palette = Palette::new(leaf, year, seed);
    let half = vec3(g.half.x, g.half.y, g.half.x);
    let snow = year.parts()[3];
    for (k, c) in leaves.all.iter().enumerate() {
        // The dice of a clump come from where it is in the tree, so they stay when another one goes.
        let mut r = dice(seed, 5000 + c.id);
        let beat = 1 + (r.int(0, 15) * 8) as u8;
        let n = (c.r * c.r * leaves.flat.sqrt() * 9.0 / (leaf.size.0 * leaf.size.1)).ceil().max(3.0) as i32;
        for j in 0..n {
            // A place on the side of the clump that we see, more of them above than below.
            let (a, y) = (r.range(0.0, TAU), r.range(-0.75, 1.0));
            let q = (1.0 - y * y).sqrt();
            let m = vec3(a.cos() * q, y, a.sin() * q);
            let p = c.at + m * vec3(1.0, leaves.flat, 1.0) * c.r * r.range(0.72, 1.12);
            let (hull, mass) = ((p - g.mid) / half, (p - c.bough) / g.bough);
            let (shift, old) = (r.f() - 0.5, r.f() - 0.5);
            let own = palette.pick(0.25 * (hull.y + 1.0) + 0.5 * hull.length().min(1.0) + old * 0.5, &mut r);
            let size = vec2(leaf.size.0, leaf.size.1) * 0.5 * r.range(0.75, 1.3);
            let (Some(own), true) = (own, m.z > -0.45) else { continue };
            let face = (hull * 0.36 + mass * 0.66 + m * 0.46).normalize_or_zero();
            // What the clump itself and its bough keep back on their far side.
            let past = |l: Vec3, thick: f32| {
                (-1.6 * thick * (-m.dot(l)).max(0.0) - 1.9 * thick * (-mass.dot(l)).max(0.0)).exp()
            };
            let sky = beams[k][2] * past(SKY, leaves.thick * 0.55);
            let side = |l: Vec3, beam: f32| {
                let lit = (face.dot(l) * 0.82 + 0.18).max(0.0) * beam * past(l, leaves.thick);
                0.03 + 0.20 * sky + 0.90 * lit
            };
            let beam = vec2(side(WEST, beams[k][0]), side(EAST, beams[k][1])) + shift * 0.12;
            let d = Dab { z: p.z, own, beam: beam.map(tones), face: face.truncate() * 0.8, beat };
            let d = snowed(d, snow, m.y * 0.8 + mass.y * 0.4, sky, shift + 0.5);
            spray(s, p.truncate(), size, leaf.ragged, d, (c.id as i32) << 6 | j);
            if leaf.hang > 0.0 && m.y < 0.3 && j % 3 == 0 {
                string(s, leaf, p, d, g, &mut r);
            }
        }
    }
}
/// One spray of leaves: a small ragged patch in one tone, its edge towards the light a little brighter.
fn spray(s: &mut Sheet, p: Vec2, size: Vec2, ragged: f32, d: Dab, k: i32) {
    for (i, off) in s.around(p, size + 0.5) {
        let u = off / size;
        if u.length_squared() + hash(i as i32, k, 91) * ragged > 1.0 {
            continue;
        }
        let beam = d.beam + 0.09 * u.y + vec2(-0.07, 0.07) * u.x;
        s.put(i, Dab { beam: beam.clamp(Vec2::splat(0.02), Vec2::ONE), ..d });
    }
}
/// Old moss that hangs from the boughs of a dead tree.
pub fn beards(s: &mut Sheet, g: &Grown, long: f32, seed: u32) {
    let leaf = |k: u32| Leaf {
        green: Tones([0; 3], [0; 3], [0; 3]),
        turned: None,
        blossom: None,
        size: (2.0, 2.0),
        ragged: 0.5,
        hang: long * (0.4 + 0.2 * (k % 5) as f32),
    };
    for (k, j) in g.wood.iter().enumerate().skip(g.stem) {
        let mut r = dice(seed, 8000 + k as u32);
        if r.chance(0.42) {
            let own = rgb([92, 104, 66]).lerp(rgb([126, 134, 88]), r.f());
            let light = Vec2::splat(r.range(0.45, 0.7));
            let d = Dab {
                z: j.at.z + 1.5,
                own,
                beam: light,
                face: vec2(0.0, 0.3),
                beat: 1 + (r.int(0, 15) * 8) as u8,
            };
            string(s, &leaf(k as u32), j.at + vec3(0.0, 0.0, 1.5), d, g, &mut r);
        }
    }
}
/// A thin twig that hangs from a place, with small leaves on both sides.
fn string(s: &mut Sheet, leaf: &Leaf, from: Vec3, d: Dab, g: &Grown, r: &mut Rng) {
    let long = leaf.hang * r.range(0.35, 1.15);
    let drift = swing(r) * 0.12;
    let mut p = from;
    for k in 0..(long / 2.0) as i32 {
        p += vec3(drift + 0.7 * (r.f() - 0.5), -2.0, 0.02);
        if p.y < g.floor.at(p.x) {
            break;
        }
        let t = k as f32 * 2.0 / long;
        let beam = (d.beam * lerp(0.9, 0.72, t) + 0.10 * (r.f() - 0.4)).map(tones);
        let side = if k % 2 == 0 { 0.6 } else { -0.6 };
        spray(s, vec2(p.x + side, p.y), vec2(1.1, 1.5), 0.4, Dab { z: p.z, beam, ..d }, k);
    }
}

// ---------------- Firs ----------------

/// A fir: whorls of hanging branches, one over the other, as wide as its leaf tiles.
pub fn fir(s: &mut Sheet, kind: &Kind, h: i32, crown: &Crown, year: Year, coat: Coat) {
    let Some(leaf) = &kind.leaf else { return };
    let seed = coat.seed;
    let palette = Palette::new(leaf, year, seed);
    let whole = Crown::whole(true, h);
    let mut r = dice(seed, 1);
    let top = (h as f32 + 3.0) * TILE + kind.habit.over.1 * r.range(0.4, 1.0);
    let low = whole.tiles(h).map(|(_, up)| up).min().unwrap_or(h) as f32 * TILE - 4.0;
    let slope = (0.50 + kind.habit.over.0 / 112.0) * r.range(0.92, 1.05);
    let lean = swing(&mut r) * kind.habit.lean * TILE;
    let at = |y: f32| lean * (y / top).powi(2);
    let base = super::wood::base(kind, h, seed);
    super::wood::roots(s, base, coat);
    let end = |y: f32| {
        let foot = 1.0 + 0.5 * (-y / (base * 0.9)).exp();
        let open = if y < low { 0.7 } else { 0.4 };
        End { at: vec3(at(y), y, 0.0), r: base * (1.0 - y / (top + 6.0)) * foot, way: y, beams: [open; 3] }
    };
    for k in 0..16 {
        limb(s, end(top * k as f32 / 16.0), end(top * (k + 1) as f32 / 16.0), coat);
    }
    // Dead twigs below the green.
    for k in 0..((low - 30.0).max(0.0) / 9.0) as u32 {
        let mut r = dice(seed, 700 + k);
        let (y, side) = (r.range(26.0, low), if r.chance(0.5) { 1.0 } else { -1.0 });
        let (from, long) = (vec3(at(y) + side * base * 0.6, y, 1.0), r.range(4.0, 13.0));
        let tip = from + vec3(side * long, -long * r.range(0.1, 0.5), 0.5);
        let twig = |at: Vec3, r: f32| End { at, r, way: y, beams: [0.6; 3] };
        limb(s, twig(from, 0.8), twig(tip, 0.5), coat);
    }
    let (mut y, mut k) = (top, 0u32);
    while y > low {
        // How far down the crown we are, 0 at the tip.
        let t = (top - y) / (top - low);
        let reach = (top - y) * slope * (1.0 - 0.22 * smooth(0.86, 1.0, t)) + 1.0;
        for _ in 0..(4.0 + 7.0 * t) as i32 {
            k += 1;
            let mut r = dice(seed, 100_000 + k);
            let from = vec3(at(y), y + swing(&mut r) * 3.0, 0.0);
            let b = Branch {
                from,
                reach: reach * r.range(0.62, 1.10),
                t,
                h,
                leaf,
                palette: &palette,
                k,
                low: low - 11.0,
            };
            b.paint(s, &whole, crown, year.parts()[3], &mut r);
        }
        y -= lerp(2.4, 6.4, t);
    }
    // One branch at least reaches the end of every row of leaf tiles.
    for (dx, up) in whole.tiles(h).filter(|(dx, up)| *dx != 0 && !whole.has(h, dx + dx.signum(), *up)) {
        k += 1;
        let mut r = dice(seed, 90_000 + ((up - h + 5) * 9 + dx + 4) as u32);
        let tip = vec2(dx as f32 + 0.2 * dx.signum() as f32, up as f32 + r.range(0.35, 0.65)) * TILE;
        let reach = (tip.x - at(tip.y)).abs();
        let sag = r.range(0.24, 0.40);
        let from = vec3(at(tip.y), tip.y + sag * reach, 0.0);
        let t = (top - from.y) / (top - low);
        let b = Branch { from, reach, t: t.max(0.2), h, leaf, palette: &palette, k, low: low - 11.0 };
        b.lay(s, &whole, crown, year.parts()[3], (vec2(dx.signum() as f32, 0.0), sag / 0.88), &mut r);
    }
}

/// One branch of a fir with the needles that hang from it.
struct Branch<'a> {
    from: Vec3,
    reach: f32,
    t: f32,
    h: i32,
    leaf: &'a Leaf,
    palette: &'a Palette,
    k: u32,
    /// Lower than this it does not hang.
    low: f32,
}
impl Branch<'_> {
    /// A branch in any direction, but not one that is hidden behind the tree.
    fn paint(&self, s: &mut Sheet, whole: &Crown, crown: &Crown, snow: f32, r: &mut Rng) {
        let way = Vec2::from_angle(r.range(0.0, TAU));
        let sag = r.range(0.26, 0.50) * (0.35 + 0.65 * self.t);
        if way.y > -0.6 || self.reach < 6.0 {
            self.lay(s, whole, crown, snow, (way, sag), r);
        }
    }
    /// The branch along `way`, right and towards us, hanging down by `sag` of its length.
    fn lay(
        &self,
        s: &mut Sheet,
        whole: &Crown,
        crown: &Crown,
        snow: f32,
        (way, sag): (Vec2, f32),
        r: &mut Rng,
    ) {
        let (cos, sin) = (way.x, way.y);
        let (reach, t, size) = (self.reach, self.t, self.leaf.size);
        let sag = sag.min((self.from.y - self.low) / (reach * 0.88)).max(0.0);
        let steps = (reach / (size.0 * 0.40)).ceil().max(1.0) as i32;
        let shift = (r.f() - 0.5) * 0.12;
        let beat = 1 + (r.int(0, 15) * 8) as u8;
        for j in 0..=steps {
            let q = j as f32 / steps as f32;
            let y = self.from.y - sag * reach * (0.3 * q + 0.7 * q * q) + 0.12 * reach * smooth(0.7, 1.0, q);
            let p = vec3(self.from.x + cos * reach * q, y, sin * reach * q);
            let (dx, up) = whole.nearest(self.h, p.truncate());
            let (age, small, long) = (r.f(), r.range(0.8, 1.2), r.range(0.8, 1.3));
            if !crown.has(self.h, dx, up) {
                continue;
            }
            // Light lies on the ends of the branches. Inside it is dark under the whorl above.
            let open = lerp(0.12 + 0.88 * smooth(0.25, 0.95, q), 1.0, smooth(0.16, 0.02, t));
            let side = |l: Vec3| {
                let turned = cos * l.x + sin * l.z;
                let lit = smooth(-0.75, 0.70, turned) * (0.55 * l.y + 0.45 * turned.max(0.0) + 0.34);
                (0.03 + 0.18 * open + 0.86 * open * lit + shift * open).clamp(0.03, 1.0)
            };
            let tip = smooth(0.14, 0.02, t);
            let q = q.max(tip);
            let Some(own) = self.palette.pick(q * (0.7 + 0.3 * age), r) else { continue };
            let wide = size.0 * 0.5 * lerp(1.15, 0.75, q) * small * (1.0 - 0.45 * tip);
            let size = vec2(wide, size.1 * 0.5 * lerp(1.2, 0.8, q) * long);
            let beam = vec2(side(WEST), side(EAST)).map(tones);
            let d = Dab { z: p.z, own, beam, face: vec2(cos * 0.6, 0.5), beat };
            let k = (self.k as i32) << 6 | j;
            // Needles hang down from the branch, snow lies on it.
            let under = Dab { z: p.z - 0.5, beam: beam * 0.62, ..d };
            spray(
                s,
                p.truncate() - vec2(0.0, size.y * 1.1),
                size * vec2(0.9, 1.1),
                self.leaf.ragged,
                under,
                k + 7,
            );
            spray(s, p.truncate(), size, self.leaf.ragged, d, k);
            if snow > 0.0 && age < 0.25 + 0.75 * snow * open.min(1.0) {
                let white = snowed(Dab { z: p.z + 0.6, ..d }, snow, 1.0, open, age);
                let size = size * vec2(1.0, 0.62) * lerp(0.5, 1.0, snow);
                spray(s, p.truncate() + vec2(0.0, size.y * 0.8), size, 0.35, white, k + 3);
            }
        }
    }
}

// ---------------- Palms ----------------

/// A palm: one bare stem and a head of fronds.
pub fn palm(s: &mut Sheet, kind: &Kind, h: i32, crown: &Crown, year: Year, coat: Coat) {
    let Some(leaf) = &kind.leaf else { return };
    let seed = coat.seed;
    let palette = Palette::new(leaf, year, seed);
    let whole = Crown::whole(false, h);
    let floor = whole.floors(h);
    let mut r = dice(seed, 1);
    let (top, lean) = ((h as f32 + 0.6) * TILE, swing(&mut r) * kind.habit.lean * TILE);
    let base = super::wood::base(kind, h, seed);
    let end = |t: f32| {
        let at = vec3(lean * t * t + 2.0 * (t * 4.0).sin() * t, top * t, 0.0);
        End {
            at,
            r: base * (1.0 - 0.35 * t) * (1.0 + 0.5 * (-t * 14.0).exp()),
            way: top * t,
            beams: [lerp(0.85, 0.5, t); 3],
        }
    };
    for k in 0..14 {
        limb(s, end(k as f32 / 14.0), end((k + 1) as f32 / 14.0), coat);
    }
    let head = end(1.0).at;
    let n = 19;
    for k in 0..n {
        let mut r = dice(seed, 100 + k);
        // The young ones stand up, the old ones hang down along the stem.
        let old = k >= n - 3;
        let t = if old { 1.0 } else { k as f32 / (n - 4) as f32 };
        let (a, rise) = (k as f32 * 2.4 + r.f() * 0.6, lerp(1.38, -0.30, t.powf(0.8)) + swing(&mut r) * 0.12);
        let (rise, long) =
            if old { (-1.15, r.range(26.0, 36.0)) } else { (rise, r.range(54.0, 64.0) * lerp(0.8, 1.0, t)) };
        let (sin, cos) = a.sin_cos();
        let Some(own) = palette.pick(lerp(0.9, 0.2, t), &mut r) else { continue };
        let own = if old { rgb([136, 108, 68]) } else { own };
        let beat = 1 + (k as u8 % 15) * 8;
        for j in 1..=46 {
            let q = j as f32 / 46.0;
            let out = long * q * (rise * 0.8).cos().max(0.35);
            let y = long * (rise.sin() * q * 1.15 - (0.62 + 0.25 * t) * q * q);
            let p = head + vec3(cos * out, y, sin * out);
            let (dx, up) = whole.nearest(h, p.truncate());
            if p.y < floor.at(p.x) + 8.0 {
                break;
            }
            if !crown.has(h, dx, up) {
                continue;
            }
            let light = lerp(0.95, 0.50, t);
            let mut dot = |at: Vec2, z: f32, k: f32| {
                let west = 1.0 + 0.25 * (at.x - head.x) / -60.0;
                let beam = (vec2(west, 2.0 - west) * light * k).map(tones);
                if let Some((i, _)) = s.around(at, Vec2::splat(0.01)).next() {
                    s.put(i, Dab { z: p.z + z, own, beam, face: vec2(cos * 0.3, 0.4), beat });
                }
            };
            // Leaflets hang from the rib like a comb, and a few short ones stand up from it.
            let long = 10.0 * (PI * (0.14 + 0.82 * q)).sin().max(0.15);
            let out = vec2(cos * 0.55, 0.0);
            let shade = if j % 2 == 0 { 0.82 } else { 0.58 };
            for m in 0..(long / 0.9) as i32 {
                let w = m as f32 * 0.9;
                dot(p.truncate() + (out - vec2(0.0, 0.95)) * w, -0.3, shade * (1.0 - 0.4 * w / long));
            }
            for m in 0..(long * 0.35) as i32 {
                dot(p.truncate() + (out + vec2(0.0, 0.5)) * m as f32, 0.2, 0.95);
            }
            dot(p.truncate(), 1.0, 1.08);
        }
    }
}
