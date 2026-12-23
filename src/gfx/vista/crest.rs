//! The high peaks from afar: bare rock with snow in its gullies and on its ledges, streams of ice between them, and clouds
//! that lie in the valleys below.

use super::W;
use super::base::{Field, Noise, Rgb, hash, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::crag::{Build, needles};
use super::firn::Rock;
use super::relief::{Ground, Range, Spot, View, Wear, apart, pools, range, wear};
use std::f32::consts::TAU;

/// A peak that ice has carved from all sides: sharp edges run down from its top, and between them lie hollow faces.
pub struct Peak {
    /// Where its top stands, how far back in art pixels, how far its feet reach west and east, how high it is.
    pub x: f32,
    pub z: f32,
    pub west: f32,
    pub east: f32,
    pub high: f32,
    /// How many edges it has, how they are turned, and how hollow its slopes are.
    pub edges: i32,
    pub turn: f32,
    pub hollow: f32,
}
impl Peak {
    /// `deep` is how far the land reaches back: its feet must end before that, and before the front edge.
    fn over(&self, x: f32, z: f32, deep: f32, bend: f32) -> f32 {
        let (dx, dz) = (apart(self.x, x), z - self.z);
        let wide = if dx < 0.0 { self.west } else { self.east };
        let room = if dz < 0.0 { self.z - 14.0 } else { deep - self.z };
        let (u, v) = (dx / wide, dz / room.min((self.west + self.east) * 0.42));
        let far = u.hypot(v);
        if far > 1.3 {
            return 0.0;
        }
        // The edges wind on their way down.
        let a = v.atan2(u) + self.turn + 1.1 * bend * far;
        let edge = (0.5 + 0.5 * (a * self.edges as f32).cos()).powf(1.6);
        let reach = 0.62 + 0.42 * edge + 0.10 * (a * 2.0 + self.turn * 3.0).cos();
        self.high * (1.0 - far / reach).max(0.0).powf(self.hollow)
    }
}

/// A long face of rock: where its middle is, half its length, how far back it stands, how high it is, and how high the scree
/// lies against its foot.
pub struct Face {
    pub x: f32,
    pub half: f32,
    pub z: f32,
    pub high: f32,
    pub scree: f32,
}

/// A stream of ice that comes down between the peaks: its middle at the back and in front, half its width there, and how high
/// it begins.
pub struct Stream {
    pub from: f32,
    pub to: f32,
    pub wide: (f32, f32),
    pub high: f32,
    pub turn: f32,
}
impl Stream {
    /// How far back it begins, as a share of the depth of the land.
    const HEAD: f32 = 0.80;
    /// Across it from -1 to 1 at a depth `t` (0 in front, 1 at the back).
    fn across(&self, x: f32, t: f32) -> f32 {
        let mid =
            lerp(self.to, self.from, smooth(0.0, 1.0, t)) + 26.0 * (t * 6.0 + self.turn).sin() * (1.0 - t);
        apart(mid, x) / lerp(self.wide.1, self.wide.0, t.powf(0.6))
    }
    /// It falls in steps: gentle here, broken there.
    fn height(&self, t: f32) -> f32 {
        let step = (t * TAU * 1.5 + self.turn).sin() * 0.055;
        self.high * (t + step * (1.0 - t) * t * 4.0).clamp(0.0, 1.0)
    }
}

pub struct Crest {
    /// Old land worn by water, where there is any, and how hollow its slopes are.
    pub range: Option<(Range, f32)>,
    /// How far the land reaches from front to back.
    pub deep: usize,
    /// Fins of needles: where, how far back, how wide and high.
    pub needles: Vec<Rock>,
    pub peaks: Vec<Peak>,
    pub faces: Vec<Face>,
    pub ice: Vec<Stream>,
    pub rise: f32,
    /// How steep the light sees it, and how wide its hollows are.
    pub relief: (f32, f32),
    pub build: Build,
    /// How much of it lies under snow, from 0 to 1, and the height below which there is more scree.
    pub snow: f32,
    pub low: f32,
    /// How white its heights are: 0 no more than the rest, 1 a cap of old snow over everything.
    pub cap: f32,
    pub mist: (f32, f32),
    pub seed: u32,
}

/// The ground of it: the worn land, the peaks and walls on it, and the streams of ice between them.
fn land(m: &Crest) -> Field {
    let mut h = if let Some((r, hollow)) = &m.range {
        range(r).map(|v| r.high * (v / r.high).max(0.0).powf(*hollow))
    } else {
        let low = Noise::new(36, 40.0, m.seed.wrapping_add(20));
        Field::new(2, m.deep, |x, z| 6.0 + 7.0 * low.rough(x, z, 3))
    };
    let bend = Noise::new(40, 50.0, m.seed.wrapping_add(21));
    if !m.peaks.is_empty() {
        let deep = h.deep();
        let (wind, fine) =
            (Noise::new(26, 80.0, m.seed.wrapping_add(27)), Noise::new(120, 17.0, m.seed.wrapping_add(28)));
        h.shape(|x, z, v| {
            let (way, rough) = (wind.rough(x, z, 2), 1.0 + 0.18 * bend.rough(x, z, 3));
            let high = m.peaks.iter().map(|p| p.over(x, z, deep, way) * rough).fold(v, f32::max);
            // Without this unrest all gullies would run straight down, side by side.
            high + 6.0 * fine.rough(x, z, 3) * smooth(6.0, 34.0, high)
        });
        // Frost and water have cut gullies into the faces.
        let still = h.map(|_| 0.0);
        wear(&mut h, &still, 9, Wear { bite: 0.055, spring: 9.0, steep: 6.0 });
        // On a slope that looks at us they all come straight down the picture. Pushed aside here and there they wind.
        let (push, twist) =
            (Noise::new(30, 46.0, m.seed.wrapping_add(31)), Noise::new(74, 22.0, m.seed.wrapping_add(32)));
        let soft = h.blur_once(1);
        h.shape(|x, z, _| {
            soft.read((x + 17.0 * push.rough(x, z, 2) + 7.0 * twist.at(x, z)).rem_euclid(W as f32), z)
        });
    }
    if !m.faces.is_empty() {
        faces(m, &mut h);
    }
    // The land runs out flat towards us.
    h.shape(|_, z, v| v * smooth(0.0, 34.0, z));
    let deep = h.deep();
    for s in &m.ice {
        h.shape(|x, z, v| {
            let t = z / deep;
            let u = s.across(x, t).abs();
            // It fills the ground between its banks, a little higher in the middle, and begins at the foot of a mountain.
            let top = s.height((t / Stream::HEAD).min(1.0))
                + 3.0 * (1.0 - u.min(1.0).powi(2))
                + 1.4 * bend.rough(x, z, 3);
            let ice = lerp(top, v.max(top - 30.0 * (u - 1.0)), smooth(0.92, 1.10, u));
            lerp(ice, v, smooth(Stream::HEAD - 0.10, Stream::HEAD + 0.04, t))
        });
    }
    h
}

/// Upright walls with buttresses and recesses, and cones of scree under their gullies.
fn faces(m: &Crest, h: &mut Field) {
    let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, m.seed.wrapping_add(k));
    let (bay, rib, top, end) = (n(13, 60.0, 23), n(31, 60.0, 24), n(9, 60.0, 25), n(100, 60.0, 26));
    for f in &m.faces {
        h.shape(|x, z, v| {
            let u = apart(f.x, x) / f.half;
            if u.abs() > 1.3 {
                return v;
            }
            // Where its brim is: recesses reach far back, buttresses stand forward, and each of them is broken again.
            let brim =
                f.z + 46.0 * bay.rough(x + f.x, 0.0, 2) + 20.0 * rib.rough(x, 0.0, 3) + 4.0 * end.at(x, 0.0);
            let ends = smooth(1.22, 0.86, u.abs() + 0.16 * bay.rough(x + 500.0, 0.0, 2));
            let high = f.high
                * ends
                * (0.84 + 0.62 * top.rough(x + f.x, 0.0, 4) + 0.05 * end.rough(x + 300.0, 0.0, 2));
            let cone = f.scree * (0.80 + 0.36 * top.rough(x + 900.0, 0.0, 2)) * ends;
            let foot = cone * smooth(brim - 96.0, brim - 2.0, z).powf(1.4);
            let wall = lerp(foot, high, smooth(brim - 3.0, brim + 9.0, z));
            // Behind the brim the top rises on, in humps, or one would see its edge many times over the other.
            let on = (z - brim).max(0.0);
            v.max(wall + (0.16 * on + 15.0 * smooth(4.0, 40.0, on) * end.cells(40).rough(x, z, 3)) * ends)
        });
    }
}

/// What lies on the ground.
#[derive(Clone, Copy, PartialEq)]
enum Skin {
    Snow,
    Rock,
    Scree,
    /// Ice of a stream, with the place across and along it.
    Ice(f32, f32),
}

struct Cover<'a> {
    m: &'a Crest,
    ragged: Noise,
    grain: Noise,
    bands: Noise,
    crack: Noise,
    deep: f32,
    /// How high its highest place is.
    top: f32,
    /// What is steeper than this stands bare.
    hold: f32,
}
impl<'a> Cover<'a> {
    fn new(m: &'a Crest, g: &Ground) -> Self {
        let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, m.seed.wrapping_add(k));
        let mut c = Self {
            m,
            ragged: n(48, 40.0, 1),
            grain: n(220, 9.0, 2),
            bands: n(9, 26.0, 3),
            crack: n(330, 40.0, 4),
            deep: g.h.deep(),
            top: g.h.v.iter().copied().fold(0.0, f32::max),
            hold: 0.0,
        };
        // Whatever shape the dice gave the land, the same share of it is white: the steepest parts stay bare.
        let mut all: Vec<f32> = Vec::new();
        for z in (6..g.h.d - 6).step_by(5) {
            all.extend(
                (0..g.h.w)
                    .step_by(9)
                    .map(|x| g.spot(x as f32 * g.h.cell, z as f32 * g.h.cell))
                    .filter(|s| s.high > c.top * 0.22 && s.steep > 0.45)
                    .map(|s| c.bare(&s)),
            );
        }
        all.sort_by(f32::total_cmp);
        c.hold = all.get((all.len() as f32 * m.snow) as usize).copied().unwrap_or(1.0);
        c
    }
    /// How hard it is for snow to hold: steep ribs are bare first, gullies last.
    fn bare(&self, s: &Spot) -> f32 {
        // On an upright wall it is the gullies that count, not how upright it is.
        s.steep.min(2.4) + 1.6 * s.open + 0.5 * self.ragged.rough(s.x + 300.0, s.z + s.high, 3)
            - self.m.cap * smooth(0.52, 0.86, s.high / self.top)
    }
    fn on_ice(&self, s: &Spot) -> bool {
        let t = s.z / self.deep;
        t < Stream::HEAD && self.m.ice.iter().any(|i| i.across(s.x, t).abs() < 1.0)
    }
    fn skin(&self, s: &Spot, fine: f32) -> Skin {
        let t = s.z / self.deep;
        for i in &self.m.ice {
            let u = i.across(s.x, t);
            if u.abs() < 1.0 + 0.06 * fine && t < Stream::HEAD - 0.02 + 0.08 * fine {
                return Skin::Ice(u, t);
            }
        }
        let low = s.high + 14.0 * self.ragged.rough(s.x, s.z, 3) < self.m.low;
        if self.bare(s) + 0.22 * fine < self.hold || s.steep > 2.4 && self.shelf(s, fine) {
            Skin::Snow
        } else if s.steep < 0.95 && low {
            Skin::Scree
        } else {
            Skin::Rock
        }
    }
    /// Snow lies on the shelves of an upright wall, which follow its layers and break off here and there.
    fn shelf(&self, s: &Spot, fine: f32) -> bool {
        let (k, into) = self.layer(s, 5.0, fine);
        into < 0.08 + 0.09 * hash(k, 3, self.m.seed)
            && self.bands.cells(31).rough(s.x, k as f32 * 90.0, 2) > 0.02
    }
    /// In which layer a place is and how far up in it, for layers `many` times as thick as the thinnest. They dip the same
    /// way through all of the land, by a whole number of layers over the strip, so that they meet where it closes.
    fn layer(&self, s: &Spot, many: f32, fine: f32) -> (i32, f32) {
        let thick = self.m.build.thick * many;
        let dip = (self.m.build.dip * 0.7 * W as f32 / thick).round();
        let lie = (s.high + 7.0 * self.ragged.rough(s.x, 9.0, 2) + 2.0 * fine) / thick + dip * s.x / W as f32;
        ((lie.floor() as i32).rem_euclid(dip.abs().max(1.0) as i32), lie - lie.floor())
    }
    fn rock(&self, s: &Spot, fine: f32) -> (Rgb, f32, f32) {
        let b = &self.m.build;
        let (k, into) = self.layer(s, 1.0, fine);
        let bed = hash(k, 1, self.m.seed);
        let split = smooth(-0.12, -0.42, self.crack.rough(s.x, s.high * 0.35, 2));
        let patch = self.bands.rough(s.x, s.high, 2);
        let own = mix(b.own[0], b.own[1], (0.5 + 0.35 * (bed - 0.5) + 0.75 * patch).clamp(0.0, 1.0));
        // A ledge where a soft layer ends.
        let ledge = smooth(0.70, 1.0, into) * (bed - 0.25).max(0.0);
        (own, 1.0 + 0.24 * (bed - 0.5) - 0.26 * split, ledge)
    }
    fn paint(&self, s: &Spot) -> Dab {
        let fine = self.grain.rough(s.x, s.z + s.high, 2);
        let dim = lerp(0.84, 1.05, pools(s.x, s.z, self.m.seed.wrapping_add(8)));
        let on = |own: Rgb, gain: f32, rough: f32, snow: f32| {
            // A face that looks away from the light is darker than its slope alone would make it: the whole mountain is in its way.
            let turned = 0.30 * (s.west - s.east);
            let f = |v: f32| ((0.46 + (v - 0.46) * gain + rough * fine) * dim).clamp(0.0, 1.0);
            Dab { own, west: f(s.west + turned), east: f(s.east - turned), snow, leaf: 0.0 }
        };
        match self.skin(s, fine) {
            Skin::Snow => on(rgb(208, 214, 224), 1.0, 0.05, 1.0),
            Skin::Scree => {
                on(mix(self.m.build.own[0], self.m.build.own[1], 0.55 + 0.6 * fine), 0.85, 0.10, 0.5)
            }
            Skin::Ice(u, t) => self.ice(s, u, t, fine),
            Skin::Rock => {
                let (own, worn, ledge) = self.rock(s, fine);
                let d = on(own, 1.18, 0.10, (0.24 + 0.9 * ledge - 0.4 * s.open).clamp(0.0, 0.8));
                Dab { west: (d.west * worn).min(1.0), east: (d.east * worn).min(1.0), ..d }
            }
        }
    }
    /// Old ice is blue where it breaks open, and carries the rubble of its banks down in long dark lines.
    fn ice(&self, s: &Spot, u: f32, t: f32, fine: f32) -> Dab {
        let edge = smooth(0.80, 0.98, u.abs() + 0.10 * fine);
        let line = |at: f32, wide: f32| smooth(wide, wide * 0.3, (u - at - 0.03 * (t * 9.0).sin()).abs());
        let rubble =
            (0.9 * edge).max(0.75 * line(0.34, 0.05)).max(0.6 * line(-0.22, 0.035)) * smooth(0.85, 0.5, t);
        // Clefts run across, bowed downhill, thickest where it falls steeply.
        let way = (t * self.deep + 18.0 * u * u) / 5.5 + 1.1 * self.ragged.cells(90).at(s.x, s.z);
        let broken =
            smooth(0.16, 0.42, s.steep) * smooth(-0.22, 0.12, self.ragged.rough(s.x + 100.0, s.z * 1.6, 2));
        let cleft = smooth(0.50, 0.80, way - way.floor()) * broken;
        let own = mix(rgb(192, 208, 221), rgb(98, 144, 176), 0.85 * cleft);
        let own = mix(own, mix(self.m.build.own[0], self.m.build.own[1], 0.4), rubble);
        let f = |v: f32| ((0.55 + (v - 0.5) * 0.8) * (1.0 - 0.35 * cleft)).clamp(0.0, 1.0);
        Dab { own, west: f(s.west), east: f(s.east), snow: 0.9 * (1.0 - cleft) * (1.0 - rubble), leaf: 0.0 }
    }
}

pub fn paint(m: &Crest) -> Canvas {
    let g = Ground::new(land(m), View { foot: super::FOOT, rise: m.rise }, m.relief.0, m.relief.1);
    let mut c = Canvas::new();
    let cover = Cover::new(m, &g);
    let b = Brush { step: 2.4, long: 3.6, wide: 1.15, tones: 8.0, seed: m.seed };
    // Clefts in the ice run across its way down, everything else follows the slope.
    c.ground(&g, b, |s| if cover.on_ice(s) { (1.0, 0.2) } else { s.fall }, |s| cover.paint(s));
    for n in &m.needles {
        let x = n.x.rem_euclid(W as f32);
        c.place(
            &needles(n.wide, n.tall, &m.build, m.seed.wrapping_add(n.x as u32)),
            (x as i32, g.row(x, n.z) as i32),
            n.z,
            (1.0, 1.0),
            0.0,
        );
    }
    c.mist(g.view, m.mist.0, m.mist.1, m.seed.wrapping_add(10));
    c
}
