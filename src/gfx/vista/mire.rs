//! Paints wet land: level water under the sky, belts of reeds along its shores, tussocks and moss between, trees with their feet in it, and
//! mist that lies over all of it in banks.

use super::base::{Field, Noise, Rgb, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::fell::{self, Lay, Scarp};
use super::floor::scale;
use super::moor::clouded;
use super::plants::Plant;
use super::relief::{Ground, Spot, View, apart, plant};
use super::strew::{self, Placed, Strewn, Thing, Woods};
use super::tree::Dice;
use super::water::{self, Bank, Pool, Stream, Veil, Water};
use super::wild::{self, Calm, Stock};
use super::{FOOT, W};

/// Firm ground in the water with trees on it: its middle, how far it reaches to the sides and in depth, which trees, how many and how
/// tall. The tallest stand in the middle, the edge belongs to reeds. Without a tree it is a bed of nothing but reeds, `tall` art pixels high.
pub struct Isle {
    pub x: f32,
    pub z: f32,
    pub wide: f32,
    pub deep: f32,
    pub what: Plant,
    pub many: i32,
    pub tall: f32,
}

/// The colours of the fens in one stretch.
#[derive(Clone, Copy)]
pub struct Damp {
    /// Reeds of this year and of the last one.
    pub reed: Rgb,
    pub straw: Rgb,
    pub sedge: Rgb,
    /// Moss, and moss that has turned.
    pub moss: Rgb,
    pub red: Rgb,
    pub water: Water,
    /// From the west above 0, from the east below.
    pub wind: f32,
}

pub struct Mire {
    pub lay: Lay,
    pub scarps: Vec<Scarp>,
    /// From which height on the ground is bare rock, and from which on old snow lies in its gullies.
    pub bare: f32,
    pub white: f32,
    pub deep: usize,
    pub rise: f32,
    /// How much of the level land lies under water (0 none, 1 all), and how wide its waters are.
    pub wet: f32,
    pub wide: f32,
    pub pools: Vec<Pool>,
    pub streams: Vec<Stream>,
    pub isles: Vec<Isle>,
    /// Height of the reeds behind and in front, how far they reach from the shore onto the land and into the water, and how many of the
    /// shores they take (-1 none, 1 all).
    pub reeds: (f32, f32),
    pub belt: (f32, f32),
    pub reedy: f32,
    /// Size of a tussock behind and in front. None are drawn where they are smaller than a pixel.
    pub tuft: (f32, f32),
    /// How much of the open land is moss, and how much of that has turned (-1 to 1).
    pub mossy: f32,
    pub turned: f32,
    pub cotton: f32,
    pub woods: Option<Woods>,
    pub strewn: Vec<Strewn>,
    pub placed: Vec<Placed>,
    /// How much of the still water carries leaves of lilies, and how large one is behind and in front.
    pub lilies: (f32, f32, f32),
    pub banks: Vec<Bank>,
    pub veils: Vec<Veil>,
    /// How still the far half of the land lies, see `Calm`.
    pub still: f32,
    pub coat: Damp,
    pub seed: u32,
}

/// What covers the ground.
#[derive(Clone, Copy, PartialEq)]
enum Skin {
    Reed,
    Sedge,
    Moss,
    Turned,
}

/// Knows what grows where.
struct Carpet<'a> {
    m: &'a Mire,
    big: Noise,
    mid: Noise,
    fine: Noise,
    gaps: Noise,
    old: Noise,
    turn: Noise,
    tufts: Noise,
    rich: Noise,
    still: Calm,
}
impl<'a> Carpet<'a> {
    fn new(m: &'a Mire) -> Self {
        // Everything is drawn out to the sides: we look along the ground here, not down on it.
        let n = |wide: f32, k: u32| {
            Noise::new((W as f32 / wide).max(3.0) as i32, wide * 0.5, m.seed.wrapping_add(k))
        };
        Self {
            m,
            big: n(240.0, 31),
            mid: n(70.0, 32),
            fine: n(12.0, 33),
            gaps: n(150.0, 34),
            old: n(180.0, 35),
            turn: n(141.0, 36),
            tufts: n(112.0, 37),
            rich: n(107.0, 38),
            still: Calm::new(330.0, m.deep as f32, m.still, m.seed.wrapping_add(39)),
        }
    }
    /// What grows at a place `shore` art pixels from the water (below 0 on land). `stray` (-0.5 to 0.5) lets single plants grow over the edge
    /// of their bed.
    fn skin(&self, s: &Spot, shore: f32, stray: f32) -> Skin {
        let mid = self.mid.rough(s.x, s.z, 2);
        let (land, water) = self.m.belt;
        if shore < water && self.bed(s, mid).is_some() {
            return Skin::Reed;
        }
        let near = shore > -land * (1.0 + 1.6 * mid) && shore < water * (1.0 + 1.2 * mid);
        if near && self.gaps.rough(s.x, s.z, 2) + 0.35 * stray + 0.6 * self.m.reedy > 0.0 {
            Skin::Reed
        } else if self.big.rough(s.x, s.z, 3) + 0.3 * stray + 0.5 * self.m.mossy > 0.0 {
            let turned = self.turn.rough(s.x, s.z, 2) + 0.4 * mid + 0.3 * stray + 0.5 * self.m.turned;
            if turned > 0.0 { Skin::Turned } else { Skin::Moss }
        } else {
            Skin::Sedge
        }
    }
    /// How high the reeds of the bed stand that this place belongs to.
    fn bed(&self, s: &Spot, ragged: f32) -> Option<f32> {
        let holds = |i: &&Isle| {
            i.many == 0
                && (apart(i.x, s.x) / i.wide / 1.4).powi(2) + ((s.z - i.z) / i.deep / 1.8).powi(2)
                    < 1.0 + 0.4 * ragged
        };
        self.m.isles.iter().find(holds).map(|i| i.tall)
    }
    /// How much of the reed is from last year here.
    fn old(&self, s: &Spot) -> f32 {
        smooth(-0.30, 0.34, self.old.rough(s.x, s.z, 2))
    }
    fn dab(&self, s: &Spot, shore: f32, light: f32) -> Dab {
        let (c, fine, mid) =
            (&self.m.coat, self.fine.rough(s.x, s.z, 2), self.mid.rough(s.x + 300.0, s.z, 2));
        let under = lerp(if self.m.tuft.1 > 4.0 { 0.62 } else { 0.86 }, 0.90, self.still.at(s.x, s.z));
        let own = match self.skin(s, shore, fine) {
            Skin::Reed => scale(mix(c.reed, c.straw, 0.7 * self.old(s)), under),
            Skin::Sedge => scale(mix(c.sedge, c.straw, smooth(-0.1, 0.4, mid)), 0.5 + 0.5 * under),
            // Moss lies in cushions, yellow on top and dark where water stands between them.
            Skin::Moss => {
                mix(scale(c.moss, 1.0 + 0.5 * fine), rgb(150, 142, 78), smooth(0.05, 0.4, mid) * 0.7)
            }
            // Even where it has turned, green shows through it.
            Skin::Turned => mix(
                scale(c.red, 1.0 + 0.5 * fine),
                mix(c.moss, rgb(150, 116, 66), smooth(-0.1, 0.4, mid)),
                smooth(-0.15, 0.35, mid + fine) * 0.65,
            ),
        };
        // The hills behind the fens are dry: meadow, and the floor of woods.
        let own = mix(own, scale(rgb(88, 100, 62), 1.0 + 0.3 * fine), smooth(3.0, 6.0, s.high));
        // Above them the mountains are bare, and so is whatever stands too steep for soil.
        let rock = (s.high - self.m.bare + 30.0 * mid + 14.0 * fine) / 9.0;
        let own = mix(
            own,
            scale(rgb(112, 112, 112), 1.0 + 0.4 * fine),
            smooth(-1.0, 1.0, rock).max(smooth(1.6, 2.6, s.steep) * smooth(8.0, 16.0, s.high)),
        );
        let own = mix(
            own,
            rgb(226, 232, 236),
            smooth(0.0, 12.0, s.high - self.m.white + 40.0 * mid) * smooth(0.02, -0.10, s.open),
        );
        // The shore is black peat, soaked and in the shade of its own edge.
        let own = mix(own, rgb(52, 46, 36), 0.75 * smooth(-3.5, 0.0, shore));
        let on = |v: f32| ((v + 0.06) * light + 0.08 * fine).clamp(0.0, 1.0);
        Dab { own, west: on(s.west), east: on(s.east), snow: 0.9, leaf: 0.7 }
    }
}

/// Where water stands: in pools and streams, and in all the low places of the level land.
fn shores(m: &Mire, h: &Field) -> Field {
    let mut f = water::shores(m.deep, &m.pools, &m.streams, 0.55, m.seed.wrapping_add(3));
    let low = Noise::new((W as f32 / m.wide) as i32, m.wide * 0.36, m.seed.wrapping_add(21));
    let dry = lerp(0.50, -0.50, m.wet);
    let torn = Noise::new(36, 30.0, m.seed.wrapping_add(22));
    // Hills and islands stand dry.
    f.shape(|x, z, v| {
        v.max((low.rough(x, z, 3) - dry) * m.wide * 0.42).clamp(-60.0, 60.0).min((3.0 - h.read(x, z)) * 6.0)
    });
    for i in &m.isles {
        let size = i.wide.min(i.deep * 2.0) * 0.6;
        f.shape(|x, z, v| {
            let far = ((apart(i.x, x) / i.wide).powi(2) + ((z - i.z) / i.deep).powi(2)).sqrt();
            if far < 1.8 { v.min((far - 1.0 + 0.5 * torn.rough(x, z * 1.6, 3)) * size) } else { v }
        });
    }
    f
}

pub fn paint(m: &Mire) -> Canvas {
    let mut h = fell::raise(&m.lay, &m.scarps, m.deep, m.seed);
    let shores = shores(m, &h);
    // Water lies level, and the land hardly rises out of it.
    h.shape(|x, z, v| lerp(v.max(1.2), 0.0, smooth(-14.0, 0.0, shores.read(x, z))));
    let g = Ground::new(h, View { foot: FOOT, rise: m.rise }, 2.2, 26.0);
    let carpet = Carpet::new(m);
    let light = |s: &Spot| lerp(0.34, 1.0, clouded(s.x, s.z, m.seed.wrapping_add(300)));
    let mut c = Canvas::new();
    let b = Brush { step: 2.8, long: 4.6, wide: 1.2, tones: 8.0, seed: m.seed };
    c.ground(&g, b, |s| (1.0, s.fall.0 * 0.6), |s| carpet.dab(s, shores.read(s.x, s.z), light(s)));
    let bank = lerp(m.reeds.0, m.reeds.1, 0.5) * 0.8;
    let mut wet = water::flood(&mut c, &g, &shores, &m.coat.water, bank.max(3.0));
    if m.rise > 0.3 {
        water::run_on(&mut c, &mut wet, &g, if m.tuft.1 > 10.0 { 15.0 } else { 8.0 });
    }
    water::lilies(&mut c, &mut wet, &g, &shores, m.lilies, m.seed.wrapping_add(40));
    if let Some(woods) = &m.woods {
        woods.paint(&mut c, &g, &shores, m.bare, light, m.seed.wrapping_add(50));
    }
    if m.tuft.1 > 0.0 {
        tussocks(&mut c, &g, &carpet, &shores, light);
    }
    if m.reeds.1 > 0.0 {
        reeds(&mut c, &g, &carpet, &shores, &wet, light);
    }
    let on = |s: &Spot| (0.58 + 0.68 * s.west * light(s), 0.58 + 0.68 * s.east * light(s));
    let mut things = strew::grow(&m.strewn, g.h.deep(), &shores, m.coat.wind, m.seed);
    for (k, p) in m.placed.iter().enumerate() {
        let d = |n: u32| super::base::hash(k as i32, n as i32, m.seed.wrapping_add(60)) * 2.0 - 1.0;
        let sprite = p.what.grow(p.tall, m.coat.wind, (d(1), d(2)), m.seed.wrapping_add(700 + k as u32));
        things.push(Thing { x: p.x.rem_euclid(W as f32), z: p.z, sunk: 1, sprite: sprite.into() });
    }
    things.extend(
        m.isles
            .iter()
            .enumerate()
            .flat_map(|(k, i)| wooded(i, m.coat.wind, m.seed.wrapping_add(1000 + 50 * k as u32))),
    );
    strew::set(&mut c, &g, things, &shores, &wet, on);
    water::banks(&mut c, g.view, &m.banks, m.seed.wrapping_add(71));
    water::veils(&mut c, g.view, &m.veils, m.seed.wrapping_add(81));
    c
}

/// The trees of an island.
fn wooded(i: &Isle, wind: f32, seed: u32) -> Vec<Thing> {
    let mut dice = Dice::new(seed);
    let one = |k: i32| {
        // Side by side over its width, but never at even steps.
        let u = ((k as f32 + dice.from(0.0, 1.0)) / i.many as f32 * 2.0 - 1.0) * 0.86;
        let v = dice.swing() * 0.62 * (1.0 - u * u).sqrt();
        let tall = i.tall * (1.0 - 0.42 * u * u) * dice.from(0.66, 1.06);
        let sprite = i.what.grow(
            tall,
            wind,
            (dice.from(-1.0, 1.0), dice.from(-1.0, 1.0)),
            seed.wrapping_add(k as u32),
        );
        Thing {
            x: (i.x + u * i.wide).rem_euclid(W as f32),
            z: (i.z + v * i.deep).max(1.0),
            sunk: 1,
            sprite: sprite.into(),
        }
    };
    (0..i.many).map(one).collect()
}

/// Tussocks of sedge, blades of grass and cotton grass on the open land.
fn tussocks(c: &mut Canvas, g: &Ground, carpet: &Carpet, shores: &Field, light: impl Fn(&Spot) -> f32) {
    let m = carpet.m;
    let coat = &m.coat;
    let (small, large) = (m.tuft.0 * 0.7, m.tuft.1 * 1.2);
    let sedge = [coat.sedge, mix(coat.sedge, coat.straw, 0.55)]
        .map(|own| Stock::new(small, large, 6, |wide, k| wild::sedge(wide, own, k)));
    let blades =
        Stock::new(small * 0.7, large * 0.7, 5, |wide, k| wild::blades(wide, wide * 0.9, coat.wind, k));
    let cotton = Stock::new(small * 0.7, large * 0.7, 5, |tall, k| wild::cotton(tall, coat.wind, k));
    plant(
        c,
        g,
        (m.tuft.0 * 0.85, m.tuft.1 * 0.85),
        m.seed.wrapping_add(11),
        |x, z, _| shores.read(x, z) < 1.5,
        |c, s, row, near, dice| {
            let shore = shores.read(s.x, s.z);
            let other = dice * 71.0 % 1.0;
            let size = lerp(m.tuft.0, m.tuft.1, near) * lerp(0.7, 1.2, dice * 13.0 % 1.0);
            let on = |v: f32| (0.30 + 0.95 * v) * light(s);
            let (w, e) = (on(s.west), on(s.east));
            let at = (s.x as i32, row);
            // In a still patch only a few plants stand out from the others.
            let calm = carpet.still.at(s.x, s.z) * if dice * 43.0 % 1.0 < 0.07 { 0.3 } else { 0.86 };
            let set = |of: &Stock, d: Dab| {
                let d = of.soft(d, calm);
                Dab { west: d.west * w, east: d.east * e, ..d }
            };
            match carpet.skin(s, shore, other - 0.5) {
                Skin::Sedge => {
                    let of = &sedge
                        [usize::from(carpet.mid.rough(s.x + 300.0, s.z, 2) + 0.4 * (other - 0.5) > 0.10)];
                    c.set_down(of.pick(size, dice), at, s.z, dice > 0.5, |d| set(of, d));
                }
                Skin::Moss | Skin::Turned
                    if other < m.cotton * smooth(-0.10, 0.30, carpet.tufts.rough(s.x, s.z, 2)) * 2.2 =>
                {
                    c.set_down(cotton.pick(size * 0.8, dice), at, s.z, false, |d| Dab {
                        west: d.west * w,
                        east: d.east * e,
                        ..d
                    });
                }
                Skin::Moss | Skin::Turned if other > 0.72 => {
                    let own = mix(coat.sedge, coat.straw, other * 7.0 % 1.0);
                    c.set_down(blades.pick(size * 0.7, dice), at, s.z, false, |d| {
                        let d = set(&blades, d);
                        Dab { own: std::array::from_fn(|i| own[i] * d.own[i]), ..d }
                    });
                }
                _ => {}
            }
        },
    );
}

/// Belts of reeds. Those at the edge of open water stand on their heads in it.
fn reeds(
    c: &mut Canvas,
    g: &Ground,
    carpet: &Carpet,
    shores: &Field,
    wet: &[bool],
    light: impl Fn(&Spot) -> f32,
) {
    let m = carpet.m;
    let coat = &m.coat;
    let (small, large) = (m.reeds.0 * 0.7, m.reeds.1 * 1.15);
    let all = [0.05, 0.5, 0.9].map(|old| {
        Stock::new(small, large, 5, |tall, k| {
            wild::reeds(tall * 0.62, tall, mix(coat.reed, coat.straw, old), coat.wind, k)
        })
    });
    let ahead = m.reeds.1 * 0.35 / m.rise;
    plant(
        c,
        g,
        (m.reeds.0 * 0.30, m.reeds.1 * 0.30),
        m.seed.wrapping_add(12),
        |x, z, _| shores.read(x, z) < m.belt.1 * 2.0,
        |c, s, row, near, dice| {
            let shore = shores.read(s.x, s.z);
            let other = dice * 71.0 % 1.0;
            if carpet.skin(s, shore, other - 0.5) != Skin::Reed {
                return;
            }
            // They stand high where their roots find mud, and low and thin elsewhere.
            let tall = smooth(-0.34, 0.26, carpet.rich.rough(s.x, s.z, 2));
            let high = carpet
                .bed(s, 0.0)
                .unwrap_or_else(|| lerp(m.reeds.0, m.reeds.1, near) * lerp(0.60, 1.0, tall));
            let size = high * lerp(0.74, 1.14, dice * 13.0 % 1.0);
            let of = &all[((carpet.old(s) + 0.5 * (dice * 37.0 % 1.0 - 0.5)) * 3.0).clamp(0.0, 2.0) as usize];
            let on = |v: f32| (0.36 + 0.90 * v) * light(s);
            let (w, e) = (on(s.west), on(s.east));
            let (one, at) = (of.pick(size, dice), (s.x as i32, row));
            // A bed of reeds is a wall of stems with a few plumes and pale blades on it, not a thousand lines.
            let calm = 0.60 * carpet.still.at(s.x, s.z);
            if shores.read(s.x, (s.z - ahead).max(0.0)) > 1.0 {
                water::mirror(c, wet, one, at, s.z, 0.55);
            }
            c.set_down(one, at, s.z, false, |d| {
                let d = of.soft(d, calm);
                Dab { west: d.west * w, east: d.east * e, ..d }
            });
        },
    );
}
