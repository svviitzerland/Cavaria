//! The canvas and the brush.

use super::base::{Noise, Rgb, hash, lerp, mix, rgb, tones};
use super::relief::{Ground, Spot, View};
use super::stamp::Stamp;
use super::tree::Sprite;
use super::{H, Strip, W};

// ---------------- The canvas ----------------

/// What the brush leaves on one art pixel.
#[derive(Clone, Copy, Default)]
pub struct Dab {
    pub own: Rgb,
    pub west: f32,
    pub east: f32,
    pub snow: f32,
    /// How much of it is leaf or grass that turns with the year, up to 1. More than that is a leaf that falls (`Falls`).
    pub leaf: f32,
}

impl Dab {
    /// What is left of it behind so much air: paler, cooler, in even light.
    pub fn behind(self, air: f32) -> Self {
        const AIR: Rgb = rgb(150, 170, 176);
        let mut d = self;
        d.lost(AIR, 0.42, air);
        d
    }
    /// Air or mist of this colour, with so much light in it, has taken `m` of what is seen here.
    fn lost(&mut self, air: Rgb, light: f32, m: f32) {
        self.own = mix(self.own, air, m);
        self.west = lerp(self.west, light, m);
        self.east = lerp(self.east, light, m);
        if let Some(f) = Falls::read(self.leaf) {
            let (own, light) = (lerp(f.own, grey(air), m), lerp(f.light, light, m));
            self.leaf = Falls { own, light, ..f }.mark();
        }
    }
    /// Mist hides the snow and the colours of the year besides.
    pub fn fade(&mut self, mist: Rgb, light: f32, m: f32) {
        self.lost(mist, light, m);
        self.snow *= 1.0 - m;
        if self.leaf <= 1.0 {
            self.leaf *= 1.0 - m;
        }
    }
}

fn grey(c: Rgb) -> f32 {
    c[0] * 0.26 + c[1] * 0.60 + c[2] * 0.14
}

// ---------------- Leaves that fall ----------------

/// What stands behind a leaf.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Behind {
    #[default]
    Air,
    Ground,
    Wood,
    /// Wood finer than an art pixel.
    Twig,
}

/// A leaf that falls, and what one sees when it is gone: how bright that is, how much light it gets, how readily snow
/// lies on it. Bare wood has to hang together, so every such leaf knows the wood it hides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Falls {
    /// It wears the colours of autumn all year and does not turn any further.
    pub red: bool,
    pub behind: Behind,
    pub own: f32,
    pub light: f32,
    pub snow: f32,
}
impl Falls {
    /// All of it in one number for `Dab::leaf`: 3 bits of what it is, 4 of snow, 4 of brightness, 7 of light.
    pub fn mark(self) -> f32 {
        let part = |v: f32, most: f32| (v * most + 0.5).clamp(0.0, most) as u32;
        let what = u32::from(self.red) << 2 | self.behind as u32;
        2.0 + (what | part(self.snow, 15.0) << 3 | part(self.own, 15.0) << 7 | part(self.light, 127.0) << 11)
            as f32
    }
    fn bits(leaf: f32) -> Option<u32> {
        (leaf >= 2.0).then_some((leaf - 2.0) as u32)
    }
    pub fn read(leaf: f32) -> Option<Self> {
        let n = Self::bits(leaf)?;
        let part = |from: u32, most: u32| (n >> from & most) as f32 / most as f32;
        Some(Self {
            red: n & 4 > 0,
            behind: [Behind::Air, Behind::Ground, Behind::Wood, Behind::Twig][(n & 3) as usize],
            snow: part(3, 15),
            own: part(7, 15),
            light: part(11, 127),
        })
    }
    /// The same from the lanes of a strip, as `far.wgsl` reads them.
    pub fn told(color: [u8; 4], form: [u8; 4]) -> Option<Self> {
        let what = form[3].checked_sub(FALLS)?;
        let light = color[3] & 127;
        let n = u32::from(what) | u32::from(form[2]) << 3 | u32::from(light) << 11;
        Self::read(2.0 + n as f32)
    }
    /// What one sees of a dot that stays.
    pub fn of(d: Dab, behind: Behind) -> Self {
        Self { red: false, behind, own: grey(d.own), light: (d.west + d.east) * 0.5, snow: d.snow }
    }
}

/// The first of the eight marks of leaves that fall, in the last lane of a strip. Everything else stays below.
const FALLS: u8 = 248;

#[derive(Clone)]
pub struct Canvas {
    pub dab: Vec<Dab>,
    /// How far behind the front edge each pixel lies; nothing is painted where it is endless.
    pub deep: Vec<f32>,
}

/// How a brush is held: distance between touches, half length, half width, and into how many tones it brings the light.
#[derive(Clone, Copy)]
pub struct Brush {
    pub step: f32,
    pub long: f32,
    pub wide: f32,
    pub tones: f32,
    pub seed: u32,
}

impl Canvas {
    pub fn new() -> Self {
        Self { dab: vec![Dab::default(); W * H], deep: vec![f32::MAX; W * H] }
    }
    pub fn set(&mut self, i: usize, z: f32, d: Dab) {
        self.dab[i] = d;
        self.deep[i] = z;
    }

    /// Paints ground from its front to its back with strokes that follow `way` (the fall of the slope, or level).
    /// What lies behind a crest is hidden.
    pub fn ground(
        &mut self,
        g: &Ground,
        b: Brush,
        way: impl Fn(&Spot) -> (f32, f32),
        paint: impl Fn(&Spot) -> Dab,
    ) {
        // First where each pixel lies in the depth, then the strokes on it.
        let mut far = vec![f32::MAX; W * H];
        for x in 0..W {
            let (mut top, mut last) = (H as f32, g.view.foot.max(H as f32));
            for k in 0..g.h.d {
                let z = k as f32 * g.h.cell;
                let row = g.row(x as f32, z);
                if row < top {
                    for r in row.ceil().max(0.0) as usize..(top.ceil().max(0.0) as usize).min(H) {
                        let t = if last - row > 0.01 {
                            ((last - r as f32) / (last - row)).clamp(0.0, 1.0)
                        } else {
                            1.0
                        };
                        far[r * W + x] = (z - g.h.cell * (1.0 - t)).max(0.0);
                    }
                    top = row;
                }
                last = row;
            }
        }
        // A coarse first coat, one colour for four art pixels, since the strokes cover nearly all of it.
        let mut coat: Vec<Option<Dab>> = vec![None; W / 2 * H.div_ceil(2)];
        for (i, z) in far.iter().enumerate().filter(|(_, z)| **z < f32::MAX) {
            let (x, y) = (i % W, i / W);
            let d = coat[y / 2 * (W / 2) + x / 2].get_or_insert_with(|| {
                let d = paint(&g.spot(x as f32, *z));
                Dab { west: tones(d.west, b.tones, 0.2), east: tones(d.east, b.tones, 0.2), ..d }
            });
            self.set(i, *z, *d);
        }
        self.strokes(g, &far, b, way, paint);
    }

    pub fn strokes(
        &mut self,
        g: &Ground,
        far: &[f32],
        b: Brush,
        way: impl Fn(&Spot) -> (f32, f32),
        paint: impl Fn(&Spot) -> Dab,
    ) {
        let (nx, ny) = ((W as f32 / b.step).round() as i32, (H as f32 / b.step) as i32);
        for pass in 0..4 {
            for j in (pass / 2..ny).step_by(2) {
                for i in (pass % 2..nx).step_by(2) {
                    let x = (i as f32 + hash(i, j, b.seed)) * W as f32 / nx as f32;
                    let y = (j as f32 + hash(i, j, b.seed + 1)) * b.step;
                    let at = (y as usize).min(H - 1) * W + (x as usize).min(W - 1);
                    if far[at] == f32::MAX {
                        continue;
                    }
                    let s = g.spot((at % W) as f32, far[at]);
                    let long = b.long * (0.7 + 0.6 * hash(i, j, b.seed + 2));
                    let way = way(&s);
                    let mut d = paint(&s);
                    let (w, e) = self.along((x, y), way, long, far, far[at], (d.west, d.east));
                    d.west = tones(w, b.tones, 0.0);
                    d.east = tones(e, b.tones, 0.0);
                    self.stroke((x, y), way, (long, b.wide), far, far[at], d);
                }
            }
        }
    }

    /// The mean light along the way of a stroke, as far as it stays on the same piece of ground.
    pub fn along(
        &self,
        at: (f32, f32),
        way: (f32, f32),
        long: f32,
        far: &[f32],
        z: f32,
        here: (f32, f32),
    ) -> (f32, f32) {
        let k = long / (way.0 * way.0 + way.1 * way.1).sqrt().max(1e-3);
        let (mut w, mut e, mut n) = (here.0, here.1, 1.0);
        for t in [-0.8, -0.4, 0.4, 0.8] {
            let (x, y) = ((at.0 + way.0 * k * t) as i32, (at.1 + way.1 * k * t) as i32);
            if (0..H as i32).contains(&y) {
                let i = y as usize * W + x.rem_euclid(W as i32) as usize;
                let d = self.dab[i];
                if far[i] < f32::MAX
                    && (far[i] - z).abs() < 26.0
                    && (d.west - here.0).abs().max((d.east - here.1).abs()) < 0.4
                {
                    w += d.west;
                    e += d.east;
                    n += 1.0;
                }
            }
        }
        (w / n, e / n)
    }

    /// One stroke of the brush. It stops where the ground breaks off and where light turns into shade.
    pub fn stroke(&mut self, at: (f32, f32), way: (f32, f32), size: (f32, f32), far: &[f32], z: f32, d: Dab) {
        let long = (way.0 * way.0 + way.1 * way.1).sqrt().max(1e-3);
        let (ux, uy) = (way.0 / long, way.1 / long);
        let (rx, ry) = ((ux * size.0).abs() + size.1, (uy * size.0).abs() + size.1);
        for y in (at.1 - ry).floor().max(0.0) as i32..=((at.1 + ry).ceil() as i32).min(H as i32 - 1) {
            for x in (at.0 - rx).floor() as i32..=(at.0 + rx).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - at.0, y as f32 + 0.5 - at.1);
                let (a, b) = ((dx * ux + dy * uy) / size.0, (dy * ux - dx * uy) / size.1);
                if a * a + b * b > 1.0 {
                    continue;
                }
                let i = y as usize * W + x.rem_euclid(W as i32) as usize;
                let old = self.dab[i];
                let apart = (old.west - d.west).abs().max((old.east - d.east).abs());
                if far[i] < f32::MAX && (far[i] - z).abs() < 26.0 && apart < 0.34 {
                    self.dab[i] = d;
                }
            }
        }
    }

    /// Sets a stamp with its stem at `x` on `row`, at depth `z`.
    pub fn stamp(&mut self, s: &Stamp, at: (i32, i32), z: f32, flip: bool, paint: impl Fn(f32, f32) -> Dab) {
        for j in 0..s.h {
            let r = at.1 - s.h + 1 + j;
            if r < 0 || r >= H as i32 {
                continue;
            }
            for i in 0..s.w {
                let k = if flip { s.w - 1 - i } else { i };
                let Some((w, e)) = s.px[(j * s.w + k) as usize] else { continue };
                let x = (at.0 - s.w / 2 + i).rem_euclid(W as i32) as usize;
                let to = r as usize * W + x;
                if self.deep[to] >= z {
                    let (w, e) = if flip { (e, w) } else { (w, e) };
                    self.set(to, z, paint(w, e));
                }
            }
        }
    }

    /// Sets a sprite with its foot at `x` on `row`, at depth `z`, in the light `on` of the place (from west, from east),
    /// with `air` between it and us.
    pub fn place(&mut self, s: &Sprite, at: (i32, i32), z: f32, on: (f32, f32), air: f32) {
        for (i, (near, d)) in s.px.iter().enumerate() {
            let (i, w) = (i as i32, s.w);
            let row = at.1 + i / w - s.foot.1;
            if !(0..H as i32).contains(&row) {
                continue;
            }
            let to = row as usize * W + (at.0 + i % w - s.foot.0).rem_euclid(W as i32) as usize;
            let d = Dab { west: d.west * on.0, east: d.east * on.1, ..*d }.behind(air);
            if self.deep[to] >= z {
                self.lay(to, z, *near, d);
            } else if *near > f32::MIN || Falls::read(d.leaf).is_some() {
                self.under(to, d);
            }
        }
    }
    /// A dot behind what is there already. One sees it once the leaf before it is gone.
    fn under(&mut self, i: usize, d: Dab) {
        let Some(f) = Falls::read(self.dab[i].leaf) else { return };
        let seen = Falls::read(d.leaf).unwrap_or_else(|| Falls::of(d, Behind::Ground));
        self.dab[i].leaf = match (f.behind, seen.behind) {
            (Behind::Air, _) => Falls { red: f.red, ..seen }.mark(),
            // Twigs before something solid.
            (Behind::Twig, Behind::Ground | Behind::Wood) => Falls { behind: Behind::Wood, ..f }.mark(),
            _ => return,
        };
    }

    /// Lays a dot of a sprite, `near` us in its own space, over what is there. A leaf before nothing but air takes on
    /// what the picture had there. A twig in a gap of the crown shows in winter only, so it needs open sky behind it.
    pub fn lay(&mut self, i: usize, z: f32, near: f32, mut d: Dab) {
        let falls = Falls::read(d.leaf);
        if near == f32::MIN {
            if falls.is_some() && self.deep[i] == f32::MAX {
                self.dab[i] = d;
            }
            return;
        }
        let back = self.bare(i);
        match falls {
            Some(f) if f.behind == Behind::Air => d.leaf = Falls { red: f.red, ..back }.mark(),
            Some(f) if f.behind == Behind::Twig && matches!(back.behind, Behind::Ground | Behind::Wood) => {
                d.leaf = Falls { behind: Behind::Wood, ..f }.mark();
            }
            _ => {}
        }
        self.set(i, z, d);
    }
    /// What one sees here when the leaves are gone.
    fn bare(&self, i: usize) -> Falls {
        let d = self.dab[i];
        let open = self.deep[i] == f32::MAX;
        Falls::read(d.leaf).unwrap_or(if open { Falls::default() } else { Falls::of(d, Behind::Ground) })
    }

    /// Lets mist pool in the hollows: `much` of it on the valley floor, gone `high` art pixels above.
    pub fn mist(&mut self, v: View, much: f32, high: f32, seed: u32) {
        const MIST: Rgb = rgb(222, 232, 238);
        let drift = Noise::new(11, 60.0, seed);
        for i in 0..W * H {
            let z = self.deep[i];
            if z == f32::MAX {
                continue;
            }
            let up = (v.foot - z * v.rise - (i / W) as f32).max(0.0);
            let m =
                much * (-up / high).exp() * (0.65 + 0.5 * drift.rough((i % W) as f32, z, 2)).clamp(0.0, 1.0);
            self.dab[i].fade(MIST, 0.6, m);
        }
    }

    pub fn strip(&self) -> Strip {
        let b = |v: f32| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        // A leaf that falls has the light behind it in the cover, which counts as full from half on and as nothing below:
        // there are twigs that only winter shows.
        let dot = |(d, z): (&Dab, &f32)| {
            let own = d.own.map(b);
            match (Falls::bits(d.leaf), *z < f32::MAX) {
                (None, true) => (
                    [own[0], own[1], own[2], 255],
                    [b(d.west), b(d.east), b(d.snow), b(d.leaf).min(FALLS - 1)],
                ),
                (None, false) => ([0; 4], [128, 128, 0, 0]),
                (Some(n), there) => {
                    let (light, rest) = ((n >> 11) as u8, [(n >> 3) as u8, FALLS + (n & 7) as u8]);
                    let color = if there { [own[0], own[1], own[2], 128 + light] } else { [0, 0, 0, light] };
                    (color, [b(d.west), b(d.east), rest[0], rest[1]])
                }
            }
        };
        let (color, form) = self.dab.iter().zip(&self.deep).map(dot).unzip();
        Strip { color, form }
    }
}
