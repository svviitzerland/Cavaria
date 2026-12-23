//! What grows and lies on open and on wet ground: heather, gorse, reeds, sedge, cotton grass, granite tors, dead trunks.

use super::base::{Noise, Rgb, hash, lerp, mix, rgb, smooth, tones};
use super::brush::{Canvas, Dab};
use super::floor::{lit, scale};
use super::relief::Ground;
use super::tree::{self, Bark, Dice, Leaf, Sprite, V3, limb, unit};
use super::{H, W};
use std::f32::consts::TAU;

// ---------------- Many of a kind ----------------

/// Small things of one kind, grown once in a few sizes and shapes and set down many times.
pub struct Stock {
    all: Vec<Sprite>,
    shapes: usize,
    small: f32,
    large: f32,
    /// What one sees of them from so far away that they run into one another.
    mean: Dab,
}
impl Stock {
    const SIZES: usize = 5;
    pub fn new(small: f32, large: f32, shapes: usize, grow: impl Fn(f32, u32) -> Sprite) -> Self {
        let size = |s: usize| lerp(small, large, s as f32 / (Self::SIZES - 1) as f32);
        let all: Vec<Sprite> =
            (0..Self::SIZES * shapes).map(|k| grow(size(k / shapes), k as u32 * 7 + 1)).collect();
        let mean = mean(&all);
        Self { all, shapes, small, large, mean }
    }
    /// How a dot of one of them looks where they stand `calm` (0 as it is, 1 all alike).
    pub fn soft(&self, d: Dab, calm: f32) -> Dab {
        Dab {
            own: mix(d.own, self.mean.own, calm),
            west: lerp(d.west, self.mean.west, calm),
            east: lerp(d.east, self.mean.east, calm),
            ..d
        }
    }
    pub fn pick(&self, size: f32, dice: f32) -> &Sprite {
        let n = (Self::SIZES - 1) as f32;
        let s = ((size - self.small) / (self.large - self.small).max(1e-3) * n + 0.5).clamp(0.0, n) as usize;
        &self.all[s * self.shapes + (dice * 97.0 % 1.0 * self.shapes as f32) as usize % self.shapes]
    }
}

/// Where the land lies still. Close behind the play field heather and sedge grow in wide closed patches, or they would be as busy as the ground
/// in front. Further down, where one looks from a tower, every plant shows.
#[derive(Clone, Copy)]
pub struct Calm {
    patches: Noise,
    deep: f32,
    /// How still it is there, from 0 to 1, and how much of that is left between the patches.
    pub much: f32,
    pub least: f32,
}
impl Calm {
    pub fn new(wide: f32, deep: f32, much: f32, seed: u32) -> Self {
        Self {
            patches: Noise::new((W as f32 / wide).max(3.0) as i32, wide * 0.8, seed),
            deep,
            much,
            least: 0.36,
        }
    }
    /// How quietly a place is painted, from 0, every plant for itself, to 1, one soft surface.
    pub fn at(&self, x: f32, z: f32) -> f32 {
        if self.much <= 0.0 {
            return 0.0;
        }
        self.much
            * smooth(0.22, 0.78, z / self.deep)
            * lerp(self.least, 1.0, smooth(-0.20, 0.10, self.patches.rough(x, z, 2)))
    }
}

/// The mean of all dots of some sprites, lit from both sides alike. Only their upper halves count: the lower ones are hidden behind others.
fn mean(all: &[Sprite]) -> Dab {
    let upper = |s: &Sprite| (s.w * (s.foot.1 - s.high() / 2)) as usize;
    let dots = || all.iter().flat_map(|s| &s.px[..upper(s)]).filter(|p| p.0 > f32::MIN).map(|p| p.1);
    let of = |f: &dyn Fn(Dab) -> f32| dots().map(f).sum::<f32>() / dots().count().max(1) as f32;
    let light = of(&|d| (d.west + d.east) * 0.5);
    Dab {
        own: [0, 1, 2].map(|i| of(&|d| d.own[i])),
        west: light,
        east: light,
        snow: of(&|d| d.snow),
        leaf: of(&|d| d.leaf),
    }
}

impl Sprite {
    /// How many rows it stands high.
    fn high(&self) -> i32 {
        let top = self.px.iter().position(|p| p.0 > f32::MIN).unwrap_or(0) as i32 / self.w;
        (self.foot.1 - top).max(0)
    }
    /// The same thing seen from behind: left is right, and the light has changed sides.
    pub fn turned(mut self) -> Self {
        for row in self.px.chunks_mut(self.w as usize) {
            row.reverse();
            for (_, d) in row {
                (d.west, d.east) = (d.east, d.west);
            }
        }
        self.foot.0 = self.w - 1 - self.foot.0;
        self
    }
    /// Turned so that its upper half leans where the wind blows: west below 0, east above.
    pub fn leaning(self, wind: f32) -> Self {
        let (mut sum, mut n) = (0, 0);
        for (i, _) in self
            .px
            .iter()
            .enumerate()
            .take((self.w * self.foot.1 / 2) as usize)
            .filter(|(_, p)| p.0 > f32::MIN)
        {
            sum += i as i32 % self.w - self.foot.0;
            n += 1;
        }
        if (sum as f32 / n.max(1) as f32) * wind < 0.0 { self.turned() } else { self }
    }
}

impl Canvas {
    /// Sets a sprite down like `place` does, but `paint` says how each of its art pixels looks on this spot.
    pub fn set_down(&mut self, s: &Sprite, at: (i32, i32), z: f32, flip: bool, paint: impl Fn(Dab) -> Dab) {
        for (i, (near, d)) in s.px.iter().enumerate() {
            let (i, w) = (i as i32, s.w);
            let row = at.1 + i / w - s.foot.1;
            if *near == f32::MIN || !(0..H as i32).contains(&row) {
                continue;
            }
            let side = i % w - s.foot.0;
            let to =
                row as usize * W + (at.0 + if flip { -side } else { side }).rem_euclid(W as i32) as usize;
            if self.deep[to] >= z {
                let d = if flip { Dab { west: d.east, east: d.west, ..*d } } else { *d };
                self.set(to, z, paint(d));
            }
        }
    }
}

/// The highest place one sees of the ground at `x`: how far back it lies and its row.
pub fn skyline(g: &Ground, x: f32) -> (f32, f32) {
    let x = x.rem_euclid(W as f32 - 1.0);
    let rows = (0..g.h.d).map(|k| k as f32 * g.h.cell).map(|z| (z, g.row(x, z)));
    rows.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0.0, H as f32))
}

// ---------------- Heath ----------------

/// A cushion of heather: woody and dark below, tuft beside tuft, and the tufts in the light carry flowers.
pub fn heather(wide: f32, own: Rgb, flower: Rgb, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed + 31);
    let tall = wide * dice.from(0.36, 0.56);
    let mut s = Sprite::new(wide * 0.66 + 3.0, tall * 1.35 + 3.0, 2.0);
    let r = lerp(0.95, 2.5, smooth(6.0, 34.0, wide));
    let lumps = Noise::new((W as f32 / (wide * 0.6).max(4.0)) as i32, wide * 0.5, seed);
    for k in 0..(wide * tall * 1.9 / (r * r)).ceil() as i32 + 6 {
        // Tufts all through the cushion, so that nothing shines through it.
        let (a, up, far) = (dice.from(0.0, TAU), dice.roll(), dice.roll().powf(0.4));
        let q = (1.0 - up * up).sqrt() * far;
        let lump = 1.0 + 0.30 * lumps.at(a.cos() * q * wide + 400.0, up * tall * 1.6);
        let p = [a.cos() * q * wide * 0.5 * lump, up * tall * far * lump, a.sin() * q * wide * 0.4];
        if p[2] < -wide * 0.2 {
            continue;
        }
        let high = p[1] / tall;
        let (w, e) = lit(
            unit([a.cos() * q, 0.35 + 0.65 * up, 0.35 + 0.5 * a.sin() * q]),
            0.26 + 0.74 * smooth(0.0, 0.75, high),
        );
        let shade = dice.from(0.82, 1.10);
        let d = |own: Rgb, more: f32| Dab {
            own,
            west: tones((w + more) * shade, 7.0, 0.0),
            east: tones((e + more) * shade, 7.0, 0.0),
            snow: 0.3 + 0.5 * up,
            leaf: 0.35,
        };
        s.spray(p, (r, r * 1.1), 0.5, d(scale(own, lerp(0.70, 1.05, high)), 0.0), k);
        // Flowers come out where there is light, most of them on top.
        if high + 0.5 * lumps.at(p[0] * 1.5 + 900.0, p[1] * 2.0) > 0.42 {
            s.spray(
                [p[0], p[1] + r * 0.6, p[2] + 0.3],
                (r * 0.85, r * 0.75),
                0.6,
                d(mix(own, flower, dice.from(0.70, 1.0)), 0.05),
                k + 5000,
            );
        }
    }
    s
}

/// Gorse: a dark bush of thorns, with yellow flowers where the sun reaches it.
pub fn gorse(tall: f32, blooms: f32, seed: u32) -> Sprite {
    const LEAF: Leaf = Leaf {
        deep: rgb(38, 52, 34),
        own: rgb(58, 76, 42),
        young: rgb(90, 102, 52),
        wide: 2.4,
        tall: 2.8,
        ragged: 0.7,
        turn: 0.1,
    };
    let mut s = tree::grow(&super::plants::GORSE, Some(&LEAF), tall, seed);
    let w = s.w;
    for (i, (z, d)) in s.px.iter_mut().enumerate().filter(|(_, p)| p.0 > f32::MIN && p.1.leaf > 0.0) {
        // Flowers stand in tight bunches at the ends of the branches.
        let (x, y) = (i as i32 % w, i as i32 / w);
        let bunch =
            hash((x + y / 2 % 2) / 3, y / 2, seed + 3) + 0.30 * (d.west.max(d.east) - 0.5) + 0.004 * *z;
        if bunch > 1.12 - blooms {
            d.own = mix(rgb(178, 142, 48), rgb(204, 172, 70), hash(x, y, seed));
        }
    }
    s
}

/// A tor: granite that lay in the ground until the weather had taken everything around it. The same level joints go through the
/// whole of it and lean with the hill, upright ones cut it into buttresses, and every edge is worn round. It is one body
/// of rock and must never look like stones somebody has piled up.
pub fn tor(wide: f32, tall: f32, own: Rgb, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed);
    let t = Tor::new(wide, tall, &mut dice);
    // It goes down into the hill, so that it stands on the ground however the hill falls away beside it.
    let deep = tall * 1.1;
    let mut s = Sprite::new(wide * 0.66 + 3.0, tall * 1.15 + 3.0, deep + 2.0);
    let (dent, patch) = (Noise::new(260, 8.0, seed), Noise::new(230, 7.0, seed + 9));
    let rough = tall * 0.045 + 0.7;
    for (i, x, y) in s.around([0.0, 0.0, 0.0], wide * 0.66, tall * 1.14) {
        let worn = dent.rough(x + 600.0, y + 90.0, 2);
        let Some((n, open, z)) = t.face(x + rough * worn, y + rough * worn, seed) else { continue };
        let (west, east) = lit(unit([n[0] + 0.30 * worn, n[1], n[2]]), open);
        // Lichen: grey-green discs, and a breath of ochre. Water has left dark streaks.
        let grow = smooth(0.10, 0.30, patch.rough(x + 700.0, y * 1.2 + 30.0, 2));
        let streak = smooth(0.18, 0.40, dent.at(x * 2.2 + 300.0, y * 0.35));
        let c = mix(
            scale(own, 1.0 + 0.16 * worn),
            if patch.at(x + 200.0, y) > 0.0 { rgb(146, 142, 100) } else { rgb(132, 140, 120) },
            grow * 0.5,
        );
        let c = scale(c, 1.0 - 0.10 * streak);
        s.put(
            i,
            z,
            Dab {
                own: c,
                west: tones(west, 8.0, 0.0),
                east: tones(east, 8.0, 0.0),
                snow: 0.25 + 0.65 * n[1].max(0.0),
                leaf: 0.0,
            },
        );
    }
    s
}

/// How a block of rock between its joints looks at a place: which way the surface faces and how much of the sky it sees. `u` is
/// how far the place is from the middle (-1 to 1), `side`, `over` and `under` tell how near the joints around are (1 at the joint).
fn block(u: f32, side: f32, over: f32, under: f32) -> (V3, f32) {
    let n =
        [u.signum() * (0.25 * u.abs() + 0.9 * side), 0.12 + 0.95 * over - 0.75 * under, 0.85 - 0.3 * over];
    (n, 1.0 - 0.55 * smooth(0.45, 1.0, under.max(side * 0.8)))
}

/// A wall of rock as the weather has left it: broad buttresses, ribs and pleats on them, clefts that open and close again, and beds that
/// stand out as ledges for a while. Joints that met at right angles all over it would look like masonry.
pub struct Wall {
    mass: Noise,
    ribs: Noise,
    pleats: Noise,
    grain: Noise,
    clefts: Noise,
    beds: Noise,
    /// The beds lie aslant, this way and that.
    tilt: Noise,
    /// Where clefts are open and ledges stand out, and where the rock is whole.
    whole: Noise,
    patch: Noise,
}
impl Wall {
    pub fn new(seed: u32) -> Self {
        let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, seed.wrapping_add(k));
        Self {
            mass: n(34, 190.0, 0),
            ribs: n(116, 64.0, 1),
            pleats: n(330, 21.0, 7),
            grain: n(760, 6.5, 8),
            clefts: n(92, 96.0, 2),
            beds: n(26, 8.0, 3),
            tilt: n(5, 60.0, 4),
            whole: n(46, 26.0, 5),
            patch: n(190, 8.0, 6),
        }
    }
    /// How far the rock stands forward at a place, and how deep that lies in a cleft (0 to 1).
    fn stand(&self, x: f32, high: f32) -> (f32, f32) {
        let bend = self.whole.at(x + 900.0, high);
        let (u, v) = (x + 2.0 * bend, high + 16.0 * self.tilt.at(x, 0.0) + 2.0 * bend);
        let cleft = smooth(0.075, 0.0, self.clefts.rough(u, high, 2).abs())
            * smooth(-0.16, 0.20, self.whole.rough(x, high, 2));
        let ledge = self.beds.rough(x, v, 2) * smooth(0.10, -0.25, self.whole.at(x + 300.0, high));
        let folds = 16.0 * self.mass.rough(u, high, 2)
            + 3.4 * self.ribs.rough(u, high, 2)
            + 1.1 * self.pleats.at(u, high);
        (folds - 1.6 * cleft + 2.3 * ledge, cleft)
    }
    /// The rock at a place of the wall: its own colour is `own`, what grows on its ledges is `green`, and `on` is the light that reaches it.
    pub fn dab(&self, x: f32, high: f32, (own, green): (Rgb, Rgb), on: (f32, f32)) -> Dab {
        let at = |dx: f32, dy: f32| self.stand((x + dx).rem_euclid(W as f32), high + dy);
        let ((here, cleft), east, up) = (at(0.0, 0.0), at(1.5, 0.0).0, at(0.0, 1.5).0);
        let n = unit([(here - east) / 1.5, (here - up) / 1.5, 1.0]);
        let back = smooth(0.10, -0.42, self.mass.rough(x, high, 2));
        let grain = self.grain.at(x, high) + 0.6 * self.pleats.at(x + 700.0, high);
        let (w, e) = lit(n, (1.0 - 0.55 * cleft) * (1.0 - 0.46 * back) * (1.0 + 0.20 * grain).min(1.12));
        // Water has drawn dark streaks down it, and lichen grows in discs.
        let (streak, disc) =
            (self.ribs.at(x + 500.0, high * 0.3), smooth(0.05, 0.30, self.patch.rough(x, high * 1.3, 2)));
        let own = scale(
            mix(own, rgb(138, 142, 116), disc * 0.35),
            1.0 + 0.20 * streak + 0.09 * grain + 0.10 * self.patch.cells(114).at(x + 80.0, high),
        );
        let grown = smooth(0.34, 0.58, n[1]) * smooth(-0.10, 0.15, self.whole.at(x + 600.0, high));
        Dab {
            own: mix(own, green, grown * 0.8),
            west: tones(w * on.0, 7.0, 0.0),
            east: tones(e * on.1, 7.0, 0.0),
            snow: 0.2 + 0.7 * n[1].max(0.0),
            leaf: 0.5 * grown,
        }
    }
}

/// One buttress of a tor: its middle, half its width, its height, how far it stands forward.
struct Pier(f32, f32, f32, f32);
struct Tor {
    piers: Vec<Pier>,
    /// Heights of the level joints, and how they lean.
    beds: Vec<f32>,
    lean: f32,
    /// How round the edges are worn, in art pixels.
    round: f32,
}
impl Tor {
    fn new(wide: f32, tall: f32, dice: &mut Dice) -> Self {
        // Broad masses side by side. A narrow one that stands up by itself would look like a figure somebody has carved.
        let n = (wide / tall * dice.from(0.9, 1.5)).round().clamp(2.0, 6.0) as i32;
        let lead = dice.from(0.2, 0.8);
        let (mut piers, mut x) = (Vec::new(), 0.0);
        let widths: Vec<f32> = (0..n).map(|_| dice.from(0.75, 1.5)).collect();
        let all: f32 = widths.iter().sum();
        for w in widths {
            let w = w / all;
            let far = ((x + w * 0.5 - lead).abs() * 1.5).min(0.85);
            let high = (tall * (1.0 - far * dice.from(0.55, 1.05)).clamp(0.20, 1.0)).min(w * wide * 1.15);
            piers.push(Pier(
                (x + w * 0.5 - 0.5) * wide,
                w * wide * dice.from(0.50, 0.62),
                high,
                dice.from(-1.0, 1.0) * w * wide * 0.3,
            ));
            x += w;
        }
        let (mut beds, mut y) = (Vec::new(), -tall * 1.2);
        while y < tall * 1.1 {
            y += (tall * dice.from(0.12, 0.42)).max(2.2);
            beds.push(y);
        }
        Self { piers, beds, lean: dice.from(-0.16, 0.16), round: (tall * 0.055).clamp(0.9, 3.4) }
    }
    /// Which way the rock looks at a place, how open that is to the sky, and how far it stands forward.
    fn face(&self, x: f32, y: f32, seed: u32) -> Option<(V3, f32, f32)> {
        let level = y - self.lean * x;
        let bed = self.beds.iter().position(|b| level < *b).unwrap_or(self.beds.len());
        let (low, top) = (
            if bed == 0 { f32::MIN } else { self.beds[bed - 1] },
            self.beds.get(bed).copied().unwrap_or(f32::MAX),
        );
        let mut best: Option<(V3, f32, f32)> = None;
        for (k, Pier(mid, half, high, near)) in self.piers.iter().enumerate() {
            // Each course stands out or back a little, and the top courses have lost their corners.
            let shift = hash(k as i32, bed as i32, seed) - 0.5;
            let half = half * (1.0 + 0.30 * shift) * lerp(1.34, 0.80, (y / high).clamp(0.0, 1.0));
            let u = (x - mid - 0.10 * half * shift) / half;
            let high = high * (1.0 - 0.34 * u.abs().powi(3))
                - 0.10
                    * high
                    * (hash(k as i32, (u * 1.7 + 9.0).floor() as i32, seed + 4))
                    * f32::from(u8::from(u.abs() > 0.25));
            let up = y / high;
            if u.abs() >= 1.0 || up >= 1.0 {
                continue;
            }
            // Distances to the joints around, 1 at a joint and 0 further in than the edges are worn.
            let edge = |d: f32| (1.0 - d / self.round).clamp(0.0, 1.0);
            let shut = hash(k as i32, bed as i32, seed + 8) < 0.30;
            let (over, under) = (
                edge((top - level).min(high - y)),
                if shut { 0.3 * edge(level - low) } else { edge(level - low) },
            );
            let side = edge((1.0 - u.abs()) * half);
            let (n, crack) = block(u, side, over, under);
            let open = (0.45 + 0.55 * smooth(-0.05, 0.5, up)) * crack;
            let z = near + half * (1.0 - u.powi(4)) - 1.5 * (under + side);
            if best.is_none_or(|b| z > b.2) {
                best = Some((n, open, z));
            }
        }
        best
    }
}

// ---------------- Fens ----------------

/// Reeds: stems side by side, long leaves that hang from them to the side of the wind, plumes on some.
pub fn reeds(wide: f32, tall: f32, own: Rgb, wind: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed + 71);
    let mut s = Sprite::new(wide * 0.5 + tall * 0.42 + 2.0, tall * 1.08 + 2.0, 2.0);
    let near = smooth(10.0, 44.0, tall);
    let n = (wide * lerp(0.85, 0.42, near)).ceil().max(2.0) as i32;
    for k in 0..n {
        let x = ((k as f32 + dice.roll()) / n as f32 - 0.5) * wide;
        let high = tall * dice.from(0.62, 1.0) * (1.0 - 0.35 * (2.0 * x / wide).powi(2));
        let (bend, z) = ((wind * dice.from(0.04, 0.16) + dice.swing() * 0.05) * high, dice.from(-3.0, 3.0));
        let (shade, old) = (dice.from(0.72, 1.08), dice.roll());
        let stem = mix(own, rgb(170, 152, 104), 0.5 * old);
        let at = |t: f32| [x + bend * t * t, high * t, z];
        let blade = |p: V3, t: f32, c: Rgb, size: (f32, f32), s: &mut Sprite| {
            let (w, e) = lit([wind * 0.2, 0.55, 0.75], 0.22 + 0.78 * smooth(0.0, 0.75, t));
            s.spray(
                p,
                size,
                0.0,
                Dab {
                    own: c,
                    west: tones(w * shade, 7.0, 0.0),
                    east: tones(e * shade, 7.0, 0.0),
                    snow: 0.35,
                    leaf: 0.75,
                },
                k,
            );
        };
        for j in 0..=(high * 1.2) as i32 {
            let t = j as f32 / (high * 1.2).max(1.0);
            blade(at(t), t, mix(scale(stem, 0.80), stem, t), (0.55, 0.62), &mut s);
        }
        // Leaves leave the stem steeply, arch over and point down at their ends.
        for j in 0..(near * 5.0 * dice.from(0.7, 1.2)) as i32 {
            let from = dice.from(0.25, 0.90);
            let side = if dice.roll() < 0.5 + 0.4 * wind { 1.0 } else { -1.0 };
            let long = tall * dice.from(0.16, 0.30);
            let root = at(from);
            for q in 0..=(long * 1.3) as i32 {
                let q = q as f32 / (long * 1.3);
                let p = [
                    root[0] + side * long * q * 0.72,
                    root[1] + long * (0.95 * q - 1.05 * q * q),
                    z + 0.2 + j as f32 * 0.1,
                ];
                blade(p, from + 0.1 * q, mix(own, rgb(150, 156, 90), 0.4 * q), (0.60, 0.60), &mut s);
            }
        }
        if old > 0.45 && high > tall * 0.7 {
            plume(&mut s, at(1.0), tall, wind, shade, k);
        }
    }
    s
}
/// The brown plume of a reed. It hangs over to the side of the wind.
fn plume(s: &mut Sprite, top: V3, tall: f32, wind: f32, shade: f32, k: i32) {
    let long = (tall * 0.13).max(1.6);
    for j in 0..=(long * 1.4) as i32 {
        let q = j as f32 / (long * 1.4);
        let p = [
            top[0] + wind.signum() * long * 0.62 * q * q,
            top[1] + long * (0.9 * q - 0.45 * q * q),
            top[2] + 0.5,
        ];
        let (w, e) = lit([0.0, 0.5, 0.8], 0.95);
        let own = mix(rgb(112, 84, 66), rgb(156, 126, 98), q);
        let fat = long * 0.16 * (1.0 - (2.0 * q - 0.8).powi(2)).max(0.2);
        s.spray(
            p,
            (fat.max(0.55), 0.75),
            0.3,
            Dab {
                own,
                west: tones(w * shade, 7.0, 0.0),
                east: tones(e * shade, 7.0, 0.0),
                snow: 0.4,
                leaf: 0.2,
            },
            k * 9 + j,
        );
    }
}

/// A tussock of sedge: a ragged fountain of long blades. Those of this year stand up and bow at their ends, those of the last one lie
/// around its foot like old hair.
pub fn sedge(wide: f32, own: Rgb, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed + 53);
    let foot = wide * dice.from(0.05, 0.26);
    let (lean, high) = (dice.from(-0.22, 0.22), dice.from(0.72, 1.18));
    let mut s = Sprite::new(wide * 0.74 + 2.0, foot + wide * high * 0.95 + 2.0, 2.0);
    let n = (wide * 2.4).ceil() as i32 + 6;
    for k in 0..n {
        let a = dice.from(0.0, TAU);
        let (x, z) = (a.cos(), a.sin());
        let old = k < n * 2 / 5;
        let (long, reach, up, sag) = if old {
            (wide * dice.from(0.30, 0.50), dice.from(0.7, 1.0), dice.from(0.2, 0.7), dice.from(0.8, 1.1))
        } else {
            // Most stand nearly upright, some hang far over.
            (
                wide * high * dice.from(0.45, 0.86),
                dice.roll().powi(2) * 0.80 + 0.08,
                dice.from(0.85, 1.05),
                dice.from(0.0, 0.42),
            )
        };
        let straw = mix(rgb(150, 134, 92), rgb(184, 166, 116), dice.roll());
        let shade = dice.from(0.78, 1.10);
        let steps = ((long + foot) * 1.3) as i32 + 2;
        for j in 0..=steps {
            let q = j as f32 / steps as f32;
            let out = wide * 0.09 + long * reach * q.powf(1.5);
            let y = foot + long * (up * q - sag * q * q);
            let p = [x * out + lean * long * q * q, y.max(0.0), z * out];
            let n = unit([x * 0.6 * q, 0.75 - 0.4 * q, 0.35 + z * 0.4]);
            let (w, e) = lit(n, if old { 0.30 + 0.30 * q } else { 0.30 + 0.70 * smooth(0.0, 0.6, q) });
            let c = if old { straw } else { mix(scale(own, 0.80), mix(own, straw, 0.55), q * q) };
            s.spray(
                p,
                (0.58, 0.60),
                0.0,
                Dab {
                    own: c,
                    west: tones(w * shade, 7.0, 0.0),
                    east: tones(e * shade, 7.0, 0.0),
                    snow: 0.55,
                    leaf: 0.6,
                },
                k,
            );
        }
    }
    s
}

/// Cotton grass: a few thin stems, on each of them a white tuft that the wind pulls to one side.
pub fn cotton(tall: f32, wind: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed + 97);
    let mut s = Sprite::new(tall * 0.8 + 3.0, tall + 3.0, 1.0);
    for k in 0..dice.from(3.0, 7.0) as i32 {
        let (x, high) = (dice.swing() * tall * 0.6, tall * dice.from(0.6, 1.0));
        let bend = wind * dice.from(0.1, 0.3) * high;
        for j in 0..high as i32 {
            let q = j as f32 / high;
            s.spray(
                [x + bend * q * q, j as f32, 0.0],
                (0.5, 0.55),
                0.0,
                Dab { own: rgb(118, 120, 74), west: 0.42, east: 0.42, snow: 0.3, leaf: 0.6 },
                k,
            );
        }
        let size = lerp(0.8, 1.7, smooth(6.0, 20.0, tall));
        let d = Dab { own: rgb(206, 204, 192), west: 0.60, east: 0.60, snow: 0.6, leaf: 0.0 };
        s.spray([x + bend + wind * size * 0.5, high, 1.0], (size * 1.15, size), 0.3, d, k);
    }
    s
}

/// What is left of a tree that drowned long ago: a bleached trunk, crooked, forked or broken off, with the stubs of its boughs.
pub fn snag(tall: f32, wind: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed + 11);
    let lean = (dice.swing() * 0.16 + wind * dice.from(0.0, 0.10)) * tall;
    let base = tall * dice.from(0.030, 0.052) + 0.35;
    let mut s = Sprite::new(tall * 0.52 + lean.abs() + 3.0, tall * 1.10 + 3.0, tall * 0.04 + 2.0);
    // It grew in fits and starts: every few years it bent another way.
    let mut kinks = vec![[0.0, 0.0, 0.0]];
    let mut way = 0.0;
    for k in 1..=7 {
        let t = k as f32 / 7.0;
        way = way * 0.5 + dice.swing() * tall * 0.030;
        kinks.push([lean * t * t + way, tall * t, 0.0]);
    }
    let half = |t: f32| base * (1.0 - 0.70 * t) * (1.0 + 1.1 * (-t * 13.0).exp());
    let at = |t: f32| {
        let k = ((t * 7.0) as usize).min(6);
        tree::between(kinks[k], kinks[k + 1], t * 7.0 - k as f32)
    };
    for k in 0..14 {
        let (a, b) = (k as f32 / 14.0, (k + 1) as f32 / 14.0);
        limb(&mut s, (at(a), half(a)), (at(b), half(b)), (a * tall, 400.0), Bark::Dead, [1.0; 3], seed);
    }
    // The trunk broke in splinters, not with a clean cut.
    let end = at(1.0);
    for _ in 0..3 {
        let x = dice.swing() * half(1.0);
        limb(
            &mut s,
            ([end[0] + x, end[1] - 1.0, 0.0], half(1.0) * 0.5),
            ([end[0] + x * 1.8, end[1] + tall * dice.from(0.01, 0.07), 0.0], 0.4),
            (0.0, 400.0),
            Bark::Dead,
            [1.0; 3],
            seed,
        );
    }
    let many = dice.from(3.0, 9.0) as i32;
    for k in 0..many {
        let t = dice.from(0.30, 0.97);
        let side = if dice.roll() < 0.5 + 0.3 * lean.signum() * wind { 1.0 } else { -1.0 };
        // One great bough or two, the others have broken off short.
        let long = tall * if k == 0 { dice.from(0.18, 0.36) } else { dice.from(0.03, 0.17) } * (1.3 - t);
        let (root, up, thick) = (at(t), dice.from(0.1, 1.2), half(t) * dice.from(0.42, 0.66));
        let bend = [root[0] + side * long * 0.5, root[1] + long * 0.34 * up, dice.swing() * long * 0.4];
        let tip = [
            bend[0] + side * long * dice.from(0.2, 0.6),
            bend[1] + long * dice.from(0.0, 0.7),
            bend[2] * 1.5,
        ];
        limb(&mut s, (root, thick), (bend, thick * 0.66), (0.0, 400.0), Bark::Dead, [1.0; 3], seed + 1);
        limb(&mut s, (bend, thick * 0.66), (tip, 0.4), (long, 400.0), Bark::Dead, [1.0; 3], seed + 1);
        if long > 9.0 {
            let twig = [bend[0] + side * long * 0.24, bend[1] + long * dice.from(0.25, 0.5), bend[2]];
            limb(&mut s, (bend, thick * 0.5), (twig, 0.35), (long, 400.0), Bark::Dead, [1.0; 3], seed + 2);
        }
    }
    s
}

/// Roots on which an alder stands in the water: arches from its trunk out and down, dark between them.
pub fn stilts(s: &mut Sprite, tall: f32, seed: u32) {
    let mut dice = Dice::new(seed + 23);
    let n = dice.from(6.0, 10.0) as i32;
    for k in 0..n {
        let a = (k as f32 + dice.from(0.1, 0.9)) / n as f32 * TAU;
        let (x, z) = (a.cos(), a.sin() * 0.7);
        let (high, wide) = (tall * dice.from(0.05, 0.12), tall * dice.from(0.05, 0.115));
        let thick = tall * dice.from(0.008, 0.014) + 0.3;
        let (top, knee, foot) = (
            [x * tall * 0.012, high, z * 2.0],
            [x * wide * 0.72, high * 0.66, z * wide * 0.7],
            [x * wide, -tall * 0.012, z * wide],
        );
        limb(s, (top, thick * 1.5), (knee, thick), (0.0, 400.0), Bark::Oak, [0.7; 3], seed + k as u32);
        limb(s, (knee, thick), (foot, thick * 0.7), (high, 400.0), Bark::Oak, [0.6; 3], seed + k as u32);
    }
}

/// A few blades of grass, bent by the wind, without a colour: `own` says how bright each part is against the ground.
pub fn blades(wide: f32, tall: f32, wind: f32, seed: u32) -> Sprite {
    let mut dice = Dice::new(seed + 61);
    let mut s = Sprite::new(wide * 0.5 + tall * 0.5 + 2.0, tall + 2.0, 1.0);
    let n = (wide * 0.9).ceil() as i32 + 1;
    for k in 0..n {
        let x = ((k as f32 + dice.roll()) / n as f32 - 0.5) * wide;
        let (high, bend) =
            (tall * dice.from(0.45, 1.0), (wind * dice.from(0.05, 0.40) + dice.swing() * 0.2) * tall);
        let shade = dice.from(0.84, 1.08);
        for y in 0..=high as i32 {
            let q = y as f32 / high.max(1.0);
            let (w, e) = lit([bend / tall * 0.4, 0.6, 0.7], 0.36 + 0.64 * q);
            let d = Dab {
                own: [lerp(0.84, 1.10, q); 3],
                west: tones(w * shade, 7.0, 0.0),
                east: tones(e * shade, 7.0, 0.0),
                snow: 0.5,
                leaf: 0.8,
            };
            s.spray([x + bend * q * q, y as f32, 0.0], (0.6, 0.55), 0.0, d, k);
        }
    }
    s
}
