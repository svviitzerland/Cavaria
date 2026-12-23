//! The two farthest strips: mountains and great ridges, with snow, rock and woods on them.

use super::base::{Noise, Rgb, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::relief::{Ground, Range, Spot, View, apart, plant, pools, range};
use super::stamp::Grove;
use super::tree::Sprite;
use super::woods::{Dress, Tint};
use super::{H, W};

pub struct Massif {
    pub range: Range,
    /// How much of its depth is seen from above.
    pub rise: f32,
    /// How steep the light sees it, and how wide its hollows are.
    pub relief: (f32, f32),
    /// Flat tops over upright walls: 0 not at all, 1 fully.
    pub table: f32,
    pub rock: [Rgb; 2],
    /// Snow lies above this height, woods grow below that one.
    pub snow: f32,
    pub woods: f32,
    /// Size of its trees behind and in front. No trees are drawn where they are smaller than a pixel.
    pub firs: (f32, f32),
    /// How many of the trees are leaf trees, -1 to 1.
    pub leafy: f32,
    pub faces: Vec<Face>,
    /// White water down the highest wall.
    pub fall: bool,
    pub tint: Tint,
    pub mist: (f32, f32),
    pub seed: u32,
}

/// A rock face in a wooded ridge: where, half its width, from what height to what height.
pub struct Face(pub f32, pub f32, pub f32, pub f32);
impl Face {
    /// How far a place lies inside it: 1 in its middle, 0 beside it. `torn` breaks its sides.
    fn over(&self, x: f32, torn: f32) -> f32 {
        smooth(1.15, 0.60, (apart(self.0, x) / self.1).abs() + 0.55 * torn)
    }
    /// The slope breaks off here: gentle above, upright in the middle, rubble below.
    fn carve(&self, x: f32, high: f32, torn: f32) -> f32 {
        let t = (high - self.2) / (self.3 - self.2);
        let broken = self.2 + (self.3 - self.2) * (0.12 * t + 0.88 * smooth(0.26, 0.54, t + 0.16 * torn));
        if (0.0..1.0).contains(&t) { lerp(high, broken, self.over(x, torn)) } else { high }
    }
}

/// What lies on the ground.
#[derive(Clone, Copy, PartialEq)]
enum Skin {
    Snow,
    Rock,
    Wood,
    Meadow,
}

/// Knows what lies where on a massif.
struct Cover<'a> {
    m: &'a Massif,
    ragged: Noise,
    grain: Noise,
    bands: Noise,
    ribs: Noise,
    glade: Noise,
    jag: Noise,
    crack: Noise,
}
impl<'a> Cover<'a> {
    fn new(m: &'a Massif) -> Self {
        let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, m.seed.wrapping_add(k));
        Self {
            m,
            ragged: n(48, 40.0, 1),
            grain: n(200, 9.0, 2),
            bands: n(26, 7.0, 3),
            ribs: n(110, 34.0, 4),
            glade: n(30, 30.0, 5),
            jag: n(90, 9.0, 6),
            crack: n(420, 26.0, 7),
        }
    }
    fn cliff(&self, s: &Spot) -> bool {
        s.steep > 1.15
            && (self.m.table > 0.0
                || self.m.faces.iter().any(|f| f.over(s.x, 0.4 * self.jag.at(s.x, s.high)) > 0.05))
    }
    /// Snow lies on the heights and longest in the gullies; ribs of rock are too steep for it.
    fn snowed(&self, s: &Spot, fine: f32) -> bool {
        let line = self.m.snow + 24.0 * self.ragged.rough(s.x, s.z, 3) - s.open * 26.0;
        let rib = self.ribs.rough(s.x + 0.4 * s.high, s.high, 2) + 0.5 * fine;
        s.high + 4.0 * fine > line + 60.0 * smooth(0.16, 0.34, rib) * smooth(98.0, 70.0, s.high)
    }
    fn skin(&self, s: &Spot, fine: f32) -> Skin {
        let cliff = self.cliff(s);
        if !cliff && s.high + 90.0 > self.m.snow && self.snowed(s, fine) {
            Skin::Snow
        } else if cliff
            || s.high > self.m.woods + 22.0 * self.ragged.rough(s.x + 500.0, s.z, 3) - 10.0 * s.open
        {
            Skin::Rock
        } else if self.glade.rough(s.x, s.z, 3) > 0.40 && s.high < 58.0 {
            Skin::Meadow
        } else {
            Skin::Wood
        }
    }
    fn rock(&self, s: &Spot) -> Rgb {
        let t = if self.m.table > 0.0 {
            // The layers of a table mountain lie level.
            0.5 + 0.9 * self.bands.cells(7).rough(s.x, s.high * 1.4, 2)
                + 0.25 * self.crack.cells(210).at(s.x, s.high * 0.3)
        } else if self.m.firs.1 > 0.0 {
            // Pale rock among dark firs would glare, so it keeps to its darker layers.
            0.30 + 0.35 * self.crack.at(s.x, s.high * 0.4) + 0.25 * self.jag.cells(18).at(s.x, s.high)
        } else {
            let dip = 14.0 * self.ragged.cells(5).at(s.x, 7.0);
            smooth(-0.35, 0.45, self.bands.cells(13).rough(s.x, s.high + dip, 2))
        };
        mix(self.m.rock[0], self.m.rock[1], t.clamp(0.0, 1.0))
    }
    /// A face in a wooded ridge stands in the light as a whole. Clefts run down it and ledges across, else it would be a
    /// white patch among the firs.
    fn worn(&self, s: &Spot) -> f32 {
        if self.m.table > 0.0 || self.m.firs.1 <= 0.0 {
            return 1.0;
        }
        let cleft = smooth(-0.05, -0.40, self.crack.cells(294).rough(s.x, s.high * 0.5, 2));
        let ledge = self.jag.cells(32).rough(s.x, s.high * 1.6, 2);
        0.94 - 0.36 * cleft + 0.22 * ledge
    }
    fn light(&self, s: &Spot, v: f32) -> f32 {
        (v * lerp(0.62, 1.10, pools(s.x, s.z, self.m.seed.wrapping_add(8)))).min(1.0)
    }
    fn paint(&self, s: &Spot) -> Dab {
        let fine = self.grain.rough(s.x, s.z, 2);
        let (own, rough, soft, leaf) = match self.skin(s, fine) {
            Skin::Snow => (rgb(208, 213, 222), 0.05, false, 0.0),
            Skin::Rock => (self.rock(s), 0.20, false, 0.0),
            Skin::Wood => (self.m.tint.on(rgb(50, 72, 54)), 0.05, true, 0.6),
            Skin::Meadow => (self.m.tint.on(rgb(112, 124, 78)), 0.05, true, 0.7),
        };
        let worn = if soft { self.light(s, 0.86) } else { 1.05 * self.worn(s) };
        let on = |v: f32| (v * worn + rough * fine).clamp(0.0, 1.0);
        // Snow does not hold on an upright wall, only on its ledges and in its gullies. Else a white mountain has no face.
        // The ledges rise and fall and whole ribs stand bare, else they would lie there in rows.
        let held = if leaf > 0.0 {
            0.8
        } else if self.cliff(s) {
            let ledge = self.bands.rough(s.x, s.high * 1.2 + 12.0 * self.ragged.at(s.x * 2.0, s.high), 2);
            let bare = self.ragged.rough(s.x + 900.0, s.high * 0.7, 2);
            (0.36 + 0.75 * ledge - 0.9 * bare - 0.7 * s.open).clamp(0.0, 1.0)
        } else {
            1.0
        };
        Dab { own, west: on(s.west), east: on(s.east), snow: held, leaf }
    }
}

/// Table mountains: slopes of rubble below, an upright wall from the height `foot` on, an uneven top.
fn terrace(t: f32, foot: f32) -> f32 {
    let rubble = t.min(0.40) / 0.40 * foot;
    rubble + (0.86 - foot) * smooth(0.40, 0.50, t) + 0.22 * smooth(0.46, 1.1, t)
}

pub fn paint(m: &Massif) -> Canvas {
    let mut h = range(&m.range);
    if m.table > 0.0 {
        let (level, rubble) =
            (Noise::new(13, 120.0, m.seed.wrapping_add(9)), Noise::new(17, 90.0, m.seed.wrapping_add(14)));
        // Only broad land stands as a table. A thin ridge would shoot up into a pillar, and pillars look like the towers of a
        // castle.
        let broad = h.only_broad(7).blur(3);
        h.shape(|x, z, v| {
            // The less it is a table, the more its tops lean and differ.
            let top = m.range.high * (0.92 + (0.42 + 1.1 * (1.0 - m.table)) * level.rough(x, z, 3)).max(0.3);
            let foot = (0.42 + 0.50 * rubble.rough(x, z, 2)).clamp(0.16, 0.74);
            let b = broad.read(x, z);
            lerp(v, terrace(b / top, foot) * top + 0.55 * (v - b), m.table)
        });
    }
    if !m.faces.is_empty() {
        let torn = Noise::new(70, 26.0, m.seed.wrapping_add(15));
        h.shape(|x, z, v| m.faces.iter().fold(v, |v, f| f.carve(x, v, torn.rough(x, z, 3))));
    }
    let g = Ground::new(h, View { foot: super::FOOT, rise: m.rise }, m.relief.0, m.relief.1);
    let mut c = Canvas::new();
    let cover = Cover::new(m);
    let b = Brush { step: 2.7, long: 3.6, wide: 1.3, tones: 7.0, seed: m.seed };
    c.ground(&g, b, |s| s.fall, |s| cover.paint(s));
    if m.firs.1 > 0.0 {
        firs(&mut c, &g, &cover);
    }
    if m.fall {
        fall(&mut c, &g, &cover);
    }
    c.mist(g.view, m.mist.0, m.mist.1, m.seed.wrapping_add(10));
    c
}

/// Woods without end, one small tree beside the other.
fn firs(c: &mut Canvas, g: &Ground, cover: &Cover) {
    let m = cover.m;
    let grove = Grove::new(m.firs.0, m.firs.1 * 1.25, m.seed.wrapping_add(11));
    let kind = Noise::new(16, 40.0, m.seed.wrapping_add(12));
    let gap = (m.firs.0 * 0.86, m.firs.1 * 0.68);
    plant(
        c,
        g,
        gap,
        m.seed.wrapping_add(13),
        |_, _, _| true,
        |c, s, row, near, dice| {
            let skin = cover.skin(s, 0.0);
            let few = if m.table > 0.0 { 0.08 } else { 0.03 };
            if skin != Skin::Wood && (skin != Skin::Rock || dice > few) || s.high > m.woods {
                return;
            }
            let leafy = kind.rough(s.x, s.z, 2) + (dice - 0.5) * 0.3 + 0.3 * m.leafy > 0.10;
            let own = match (leafy, m.tint.dress) {
                (true, Dress::Autumn) => mix(rgb(122, 68, 44), rgb(166, 124, 62), dice * 17.0 % 1.0),
                (true, _) => m.tint.on(mix(rgb(74, 94, 52), rgb(98, 112, 60), dice)),
                (false, _) => mix(rgb(42, 66, 52), rgb(58, 82, 58), dice),
            };
            let (gw, ge) = (cover.light(s, s.west), cover.light(s, s.east));
            let size = lerp(m.firs.0, m.firs.1, near) * lerp(0.8, 1.25, dice * 7.0 % 1.0);
            c.stamp(grove.pick(size, dice), (s.x as i32, row), s.z, dice > 0.5, |w, e| Dab {
                own,
                west: w * (0.22 + 1.35 * gw),
                east: e * (0.22 + 1.35 * ge),
                // Some shook it off, so that a white wood keeps its depth.
                snow: if dice * 23.0 % 1.0 < 0.28 { 0.50 } else { 0.8 },
                leaf: 0.3,
            });
        },
    );
}

/// Finds a high wall of bare rock and lets water fall over its brim, best where the brim dips.
fn fall(c: &mut Canvas, g: &Ground, cover: &Cover) {
    let step = g.h.cell;
    let mut best = Wall { score: 0.0, x: 0.0, foot: 0.0, tall: 0.0 };
    for x in (0..W).step_by(3).map(|x| x as f32) {
        // From the front to the back over everything one sees. A wall ends where the ground stops being steep.
        let (mut foot, mut from, mut brim, mut back) = (0.0f32, 0.0f32, H as f32, 0.0f32);
        for z in (1..g.h.d - 1).map(|k| k as f32 * step) {
            let row = g.row(x, z);
            if row >= brim {
                continue;
            }
            if (g.h.read(x, z) - g.h.read(x, z - step)) / step < 0.95 {
                best = best.higher(Wall::new(g, cover, x, (from, back), (foot, brim)));
                (foot, from) = (row, z);
            }
            (brim, back) = (row, z);
        }
        best = best.higher(Wall::new(g, cover, x, (from, back), (foot, brim)));
    }
    if best.tall > 16.0 {
        c.place(&cascade(best.tall), (best.x as i32, best.foot as i32), 0.0, (1.0, 1.0), 0.0);
    }
}
/// An upright piece of rock, from the row of its foot upwards.
struct Wall {
    score: f32,
    x: f32,
    foot: f32,
    tall: f32,
}
impl Wall {
    /// How deep in the land its foot and its brim are, and the rows where one sees them.
    fn new(g: &Ground, cover: &Cover, x: f32, deep: (f32, f32), rows: (f32, f32)) -> Self {
        let around = |d: f32| g.h.read((x + d).rem_euclid(W as f32), deep.1);
        let dip = (around(-9.0).min(around(9.0)) - around(0.0)).clamp(0.0, 6.0);
        let tall = rows.0 - rows.1;
        // Rock from the foot to the brim, and on both sides: water that falls in front of trees looks like a white stick.
        let rock = |x: f32, t: f32| {
            cover.skin(&g.spot(x.rem_euclid(W as f32), lerp(deep.0, deep.1, t)), 0.0) == Skin::Rock
        };
        let bare =
            [0.15, 0.4, 0.65, 0.9].iter().all(|t| rock(x, *t)) && rock(x - 5.0, 0.5) && rock(x + 5.0, 0.5);
        Self { score: if bare { tall.min(60.0) + 3.0 * dip } else { 0.0 }, x, foot: rows.0, tall }
    }
    fn higher(self, other: Self) -> Self {
        if other.score > self.score { other } else { self }
    }
}

/// White water down a rock face, wider the deeper it has fallen, with spray at its foot.
fn cascade(tall: f32) -> Sprite {
    const VEIL: Noise = Noise::new(700, 9.0, 95);
    let mut s = Sprite::new(7.0, tall + 1.0, 4.0);
    for (i, x, y) in s.around([0.0, tall * 0.5, 0.0], 7.0, tall * 0.5) {
        let up = y / tall + 0.5;
        let far = (x / (1.8 + tall * 0.06)).powi(2) + (up * tall / (1.4 + tall * 0.05)).powi(2);
        let spray = far + 0.8 * VEIL.at(x * 2.0 + 40.0, up * tall * 1.5) < 1.0;
        let side = x - 1.4 * VEIL.at(300.0, up * tall * 0.7);
        if side.abs() < lerp(1.7 + tall * 0.012, 0.8, up) || spray {
            let light = 0.62 + 0.30 * VEIL.at(x + 90.0, up * tall);
            let own = if spray { rgb(182, 194, 198) } else { rgb(208, 216, 218) };
            s.put(i, 0.0, Dab { own, west: light, east: light, snow: 0.0, leaf: 0.0 });
        }
    }
    s
}
