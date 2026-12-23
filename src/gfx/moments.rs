//! Moments one stops for, each of them rare, short and calm: blossom that drifts down in spring, air that trembles over
//! hot sand, fireflies on summer nights, leaves that come down one by one and settle, a blizzard one cannot see far in,
//! lights in the northern sky. How much of each there is follows from the world alone, so all players have them at
//! the same time. Where a single petal flies only this screen knows.
use super::atlas::Spr;
use super::flora::kinds;
use super::fx::Effects;
use super::renderer::{Batch, Look};
use super::year::Looks;
use crate::sim::body::DT;
use crate::sim::db::tile::TRUNK;
use crate::sim::game::Game;
use crate::sim::rng::hash2;
use crate::sim::season::{LANDS, table};
use crate::sim::world::World;
use glam::{Vec2, vec2};
use serde::Deserialize;
use std::sync::LazyLock;

/// What falls from a crown.
#[derive(Clone, Copy, Debug, Deserialize)]
struct Falling {
    rate: f32,
    gust: f32,
    sinks: f32,
    swings: f32,
    lies: (f32, f32),
}
#[derive(Clone, Copy, Debug, Deserialize)]
struct Fireflies {
    most: usize,
    warm: (f32, f32),
    lands: [f32; LANDS],
    color: [u8; 3],
}
#[derive(Clone, Copy, Debug, Deserialize)]
struct Heat {
    warm: (f32, f32),
    lands: [f32; LANDS],
}
#[derive(Clone, Copy, Debug, Deserialize)]
struct Lights {
    one_in: u32,
    lands: [f32; LANDS],
}
/// How birds pass far off.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Flocks {
    pub odds: f32,
    pub most: i32,
    /// 1 to the east, -1 to the west, 0 now one and now the other.
    pub way: f64,
}
impl Flocks {
    /// On a day of the year. It changes in the night, like the way they fly.
    pub fn on(turn: Option<f32>) -> Self {
        let Some(turn) = turn else { return Self { odds: 0.65, most: 10, way: 0.0 } };
        let day = (turn * table().year() as f32 + 0.2) as u32 % table().year();
        TABLE.flocks[(day / table().days) as usize]
    }
}
#[derive(Deserialize)]
struct Table {
    leaves: Falling,
    petals: Falling,
    fireflies: Fireflies,
    heat: Heat,
    flocks: [Flocks; 4],
    lights: Lights,
}
static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let src = include_str!("../../assets/data/moments.ron");
    ron::from_str(src).unwrap_or_else(|e| panic!("moments.ron: {e}"))
});

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    super::air::smooth(a, b, x)
}

// ---------------- How much of each there is ----------------

/// How much there is of what fills the whole picture, each 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    pub heat: f32,
    pub blizzard: f32,
    pub lights: f32,
    pub flies: f32,
}
impl Moment {
    /// In a column of the world, now.
    pub fn at(g: &Game, looks: &Looks, x: i32) -> Self {
        let (w, sky) = (&g.world, &g.ext.nature.weather);
        let land = usize::from(w.climate_at(x)) % LANDS;
        let dry = (1.0 - sky.rain * 4.0).max(0.0) * (1.0 - sky.fog * 0.8);
        let (day, air) = (g.daylight(), w.now.air[land]);
        let (hot, flies) = (&TABLE.heat, &TABLE.fireflies);
        let white = looks.flakes(land, w.surface_at(x));
        Self {
            heat: hot.lands[land] * smooth(hot.warm.0, hot.warm.1, air) * smooth(0.45, 0.9, day) * dry,
            // The storm that `Game::blizzard` speaks of, so people go in while one sees less. It closes in behind the first
            // flakes and goes with them.
            blizzard: if g.storm_on() { white * smooth(0.45, 0.95, sky.rain) } else { 0.0 },
            lights: TABLE.lights.lands[land] * dry * northern(g) * smooth(0.15, 0.5, looks.ground[land][3]),
            flies: flies.lands[land]
                * smooth(flies.warm.0, flies.warm.1, w.now.mean[land])
                * smooth(0.35, 0.10, day)
                * (1.0 - smooth(0.4, 0.8, sky.wind.abs()))
                * dry,
        }
    }
    /// Goes after the world within a few seconds, so nothing is ever there at once.
    pub fn follow(&mut self, to: Self, dt: f32) {
        let k = (dt / 3.0).min(1.0);
        for (a, b) in [
            (&mut self.heat, to.heat),
            (&mut self.blizzard, to.blizzard),
            (&mut self.lights, to.lights),
            (&mut self.flies, to.flies),
        ] {
            *a += (b - *a) * k;
        }
    }
}
/// The lights of this night, 0 to 1: they come up when it is quite dark, swell and sink, and are gone before the morning.
fn northern(g: &Game) -> f32 {
    let night = (g.time - g.night_start()) / (0.955 - g.night_start());
    // Days as the year counts them. A world without seasons only has its own.
    let day = if g.ext.year.still { g.day } else { g.world.now.t.max(0.0) as u32 };
    if !(0.0..1.0).contains(&night) || !lit_night(g.world.seed, day) {
        return 0.0;
    }
    // Only while the nights are longer than the days.
    let long = smooth(0.015, -0.015, g.world.now.light);
    let swell = 0.72 + 0.28 * (night * 23.0 + day as f32).sin();
    long * smooth(0.10, 0.34, night) * smooth(0.96, 0.74, night) * swell
}
/// Whether the northern sky lights up in the night after a day of a world.
fn lit_night(seed: u64, day: u32) -> bool {
    hash2(day.cast_signed(), (seed as u32 ^ (seed >> 32) as u32 ^ 0x1165).cast_signed())
        .is_multiple_of(TABLE.lights.one_in)
}

// ---------------- Leaves and petals ----------------

/// A leaf or a petal on its way down, or lying where it came to rest.
pub struct Drift {
    pos: Vec2,
    /// Where it is in its swing, and how fast that goes.
    beat: f32,
    pace: f32,
    color: [u8; 3],
    petal: bool,
    rests: bool,
    /// Seconds it still lies there.
    left: f32,
}
/// How many there are at most, those that lie included.
const DRIFTS: usize = 180;

/// The colours of what has turned, by land. In the red woods they are red all year.
fn turned(land: usize) -> [[u8; 3]; 3] {
    match land {
        2 => [[222, 120, 54], [186, 64, 44], [240, 184, 84]],
        4 => [[206, 160, 62], [184, 132, 56], [222, 190, 96]],
        5 => [[150, 126, 60], [128, 104, 54], [176, 152, 80]],
        _ => [[204, 152, 58], [170, 108, 50], [222, 182, 86]],
    }
}
const GREEN: [u8; 3] = [104, 150, 68];

/// The tree a cell of leaves belongs to: the nearest trunk that stands under it.
fn trunk(w: &World, x: i32, y: i32) -> Option<i32> {
    let stands = |x: i32| (y..y + 14).any(|y| w.get(x, y) == TRUNK);
    (0..5).flat_map(|d| [x - d, x + d]).find(|x| stands(*x))
}

impl Effects {
    /// Seconds of a gust, 0 to 1: every now and then the wind takes a breath.
    fn gust(&self) -> f32 {
        let t = self.time / 7.0;
        let at = |i: f32| f32::from(hash2(i as i32, 77) as u8) / 255.0;
        let v = at(t.floor()) + (at(t.floor() + 1.0) - at(t.floor())) * smooth(0.0, 1.0, t.fract());
        smooth(0.62, 0.95, v) * (0.45 + 0.55 * self.wind.abs())
    }

    /// Lets go of a leaf or a petal in a cell of leaves, if its hour has come.
    pub(super) fn shed(&mut self, w: &World, bloom: &[f32; LANDS], (x, y): (i32, i32)) {
        let land = usize::from(w.climate_at(x)) % LANDS;
        let (sheds, gust) = (table().lands[land].sheds, self.gust());
        if self.drifts.len() >= DRIFTS || matches!(land, 1 | 3 | 7) || w.solid(x, y + 1) {
            return;
        }
        let much = |f: &Falling| f.rate * (1.0 + (f.gust - 1.0) * gust);
        if bloom[land] > 0.05 && self.rng.chance(much(&TABLE.petals) * bloom[land]) {
            let blossom = trunk(w, x, y).and_then(|x| kinds::blossom(w.seed, x, land as u8));
            if let Some(c) = blossom {
                let color = if self.rng.chance(0.6) { c.2 } else { c.1 };
                self.let_go(vec2(x as f32, y as f32), color, true);
            }
            return;
        }
        // Few in summer, most when the woods are at their brightest, none from bare boughs.
        let ripe = if land == 2 { w.now.turned.max(0.12) } else { w.now.turned };
        let share = (0.03 + 1.2 * ripe * sheds) * smooth(0.02, 0.30, w.now.leaf);
        if self.rng.chance(much(&TABLE.leaves) * share) {
            let old = land == 2 || self.rng.chance(w.now.turned);
            let color = if old { turned(land)[self.rng.int(0, 3) as usize] } else { GREEN };
            self.let_go(vec2(x as f32, y as f32), color, false);
        }
    }
    fn let_go(&mut self, cell: Vec2, color: [u8; 3], petal: bool) {
        let shade = self.rng.range(0.86, 1.1);
        self.drifts.push(Drift {
            pos: cell + vec2(self.rng.f(), self.rng.f()),
            beat: self.rng.range(0.0, std::f32::consts::TAU),
            pace: self.rng.range(1.5, 2.6),
            color: color.map(|c| (f32::from(c) * shade).min(255.0) as u8),
            petal,
            rests: false,
            left: 40.0,
        });
    }

    /// Lets everything that drifts sink on, once a tick. A leaf slides down to one side, stops, tips over and slides back.
    pub(super) fn drift(&mut self, w: &World) {
        let wind = self.wind * 1.8 + self.gust() * self.wind.signum() * 2.6;
        let rng = &mut self.rng;
        for d in &mut self.drifts {
            let of = if d.petal { &TABLE.petals } else { &TABLE.leaves };
            d.left -= DT;
            let under = |p: Vec2| w.solid(p.x.floor() as i32, (p.y + 0.05).floor() as i32);
            if d.rests {
                d.rests =
                    under(d.pos) || w.liquid(d.pos.x.floor() as i32, (d.pos.y + 0.1).floor() as i32).0 > 20;
                continue;
            }
            d.beat += DT * d.pace;
            let slide = d.beat.cos();
            d.pos += vec2(slide * of.swings + wind, of.sinks * (0.45 + 1.1 * slide * slide)) * DT;
            let (x, y) = (d.pos.x.floor() as i32, (d.pos.y + 0.05).floor() as i32);
            let (deep, lava) = w.liquid(x, y);
            let floats = deep > 20 && d.pos.y.fract() > 1.0 - f32::from(deep) / 255.0;
            if w.solid(x, y) || floats {
                if lava || w.solid(x, y - 1) {
                    // Blown against a wall it slips down along it.
                    d.pos.x -= (slide * of.swings + wind) * DT * 2.0;
                    d.left = if lava { 0.0 } else { d.left };
                    continue;
                }
                d.pos.y = if floats { y as f32 + 1.0 - f32::from(deep) / 255.0 } else { y as f32 };
                (d.rests, d.left) = (true, rng.range(of.lies.0, of.lies.1));
            }
        }
        self.drifts.retain(|d| d.left > 0.0);
    }

    pub(super) fn draw_drifts(&self, white: Spr, out: &mut Batch) {
        for d in &self.drifts {
            let at = (d.pos * 16.0).floor();
            // Flat while it slides, on edge while it turns over.
            let flat = d.beat.cos().abs();
            let fades = (d.left / 3.0).min(1.0);
            let (w, h) = match (d.petal, d.rests) {
                (_, true) => (if d.petal || fades < 1.0 { 1.0 } else { 2.0 }, 1.0),
                (true, _) => (if flat > 0.5 { 2.0 } else { 1.0 }, 1.0),
                (false, _) if flat > 0.72 => (3.0, 1.0),
                (false, _) if flat > 0.35 => (2.0, 2.0),
                _ => (1.0, 2.0),
            };
            let light = if d.rests { 0.86 } else { 0.90 + 0.2 * flat };
            let [r, g, b] = d.color.map(|c| (f32::from(c) * light).min(255.0) as u8);
            let look = Look { color: [r, g, b, (fades * 255.0) as u8], ..Default::default() };
            out.rect(white, at.x, at.y - h, w, h, look);
            // One side of a leaf is in its own shade.
            if h > 1.0 && w > 1.0 {
                let dark = [r, g, b].map(|c| (f32::from(c) * 0.72) as u8);
                out.rect(white, at.x, at.y - 1.0, 1.0, 1.0, Look::tint(dark));
            }
        }
    }
}

// ---------------- Fireflies ----------------

pub struct Fly {
    home: Vec2,
    /// Its own number for its way and its rhythm, 0 to 1.
    own: f32,
    /// Comes out and goes in within some seconds.
    here: f32,
    stays: bool,
}
impl Fly {
    fn at(&self, t: f32) -> Vec2 {
        let (a, o) = (t * (0.35 + 0.25 * self.own), self.own * 40.0);
        self.home
            + vec2((a + o).sin() * 1.7 + (a * 0.37 + o * 1.7).sin() * 1.3, (a * 1.3 + o * 2.3).sin() * 0.55)
    }
    /// It lights up quickly, glows for a moment, fades and stays dark for seconds.
    fn glow(&self, t: f32) -> f32 {
        let beat = ((t + self.own * 97.0) / (3.2 + 2.2 * self.own)).fract();
        smooth(0.0, 0.05, beat) * smooth(0.30, 0.12, beat) * self.here
    }
}
impl Effects {
    /// Keeps as many fireflies out in the picture as the night has.
    pub(super) fn swarm(&mut self, w: &World) {
        let (much, view) = self.night;
        let want = (much * TABLE.fireflies.most as f32 + 0.3) as usize;
        let near =
            |f: &Fly| (f.home.x - view.0 as f32 - view.2 as f32 * 0.5).abs() < view.2 as f32 * 0.5 + 8.0;
        let out = self.flies.iter_mut().filter(|f| f.stays);
        for (k, f) in out.enumerate() {
            f.stays = k < want && near(f);
        }
        if self.flies.iter().filter(|f| f.stays).count() < want && self.rng.chance(0.06) {
            let x = view.0 + self.rng.int(0, view.2.max(1));
            let y = w.surface_at(x);
            if (view.1..view.1 + view.3).contains(&y) && !w.solid(x, y - 1) {
                let home = vec2(x as f32 + 0.5, y as f32 - self.rng.range(0.9, 3.4));
                self.flies.push(Fly { home, own: self.rng.f(), here: 0.0, stays: true });
            }
        }
        for f in &mut self.flies {
            f.here = (f.here + if f.stays { DT } else { -DT }).clamp(0.0, 1.0);
        }
        self.flies.retain(|f| f.stays || f.here > 0.0);
    }

    pub(super) fn draw_flies(&self, white: Spr, world: &mut Batch, glow: &mut Batch) {
        let [r, g, b] = TABLE.fireflies.color;
        for f in &self.flies {
            let (at, k) = ((f.at(self.time) * 16.0).floor(), f.glow(self.time));
            if k < 0.02 {
                continue;
            }
            world.rect(white, at.x, at.y, 1.0, 1.0, Look { glow: k, ..Look::tint([r, g, b]) });
            for (out, much) in [(1.0, 60.0), (3.0, 22.0), (6.0, 7.0)] {
                let look = Look { color: [r, g, b, (k * much) as u8], ..Default::default() };
                glow.rect(white, at.x - out, at.y - out, out * 2.0 + 1.0, out * 2.0 + 1.0, look);
                glow.rect(white, at.x - out * 0.5, at.y - out * 1.4, out + 1.0, out * 2.8 + 1.0, look);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

    /// Green woods and snow country, on a day with its hour, under a sky that stays as it is.
    fn on(day: f32) -> (Game, [i32; 2]) {
        let mut g = Game::new(3);
        g.set_date(day);
        g.ext.nature.weather = crate::sim::nature::Weather::default();
        let land =
            |c: u8| (0..12_000).step_by(20).flat_map(|d| [d, -d]).find(|x| g.world.climate_at(*x) == c);
        let at = [land(0), land(1)].map(|x| x.expect("both lands are near"));
        (g, at)
    }
    fn at(g: &Game, x: i32) -> Moment {
        Moment::at(g, &Looks::of(g), x)
    }

    #[test]
    fn fireflies_come_on_warm_dry_nights_only() {
        let flies = |day: f32| {
            let (g, [x, _]) = on(day);
            at(&g, x).flies
        };
        assert!(flies(9.80) > 0.8, "a night in summer: {}", flies(9.80));
        assert!(flies(9.30) == 0.0 && flies(21.80) == 0.0 && flies(3.80) < 0.5, "noon, winter, spring");
        let (mut g, [x, _]) = on(9.80);
        g.ext.nature.weather.rain = 0.5;
        assert!(at(&g, x).flies == 0.0, "they stay in when it rains");
    }

    #[test]
    fn the_northern_sky_lights_up_on_some_clear_nights_of_winter() {
        let mut seen = [0; 2];
        let (mut g, [_, cold]) = on(0.0);
        for day in 0..96 {
            g.set_date(day as f32 + 0.82);
            let lit = at(&g, cold).lights > 0.3;
            // Around the days when both are of a length they begin and end faintly.
            assert!(!lit || g.world.now.light < 0.01, "short nights are too bright: day {day}");
            seen[0] += u32::from(g.world.now.light < 0.0);
            seen[1] += u32::from(lit);
            // By day there is nothing.
            g.set_date(day as f32 + 0.3);
            assert_eq!(at(&g, cold).lights, 0.0);
        }
        assert!(seen[1] * 8 > seen[0] && seen[1] * 2 < seen[0], "nights and nights with lights: {seen:?}");
    }

    #[test]
    fn a_blizzard_closes_in_behind_its_first_flakes() {
        let (mut g, [_, cold]) = on(21.4);
        g.player.teleport(vec2(cold as f32 + 0.5, g.world.surface_at(cold) as f32));
        // Every second of a spell of weather: how hard it snows, how much one sees of a blizzard, and whether people go in.
        let mut spell = |sky: u8, wind: f32, secs: usize| -> Vec<(f32, f32, bool)> {
            (g.ext.nature.sky, g.ext.nature.spell, g.ext.nature.wind_to) = (sky, 900.0, wind);
            let second = |_| {
                (0..60).for_each(|_| g.step(&Input::default()));
                (g.ext.nature.weather.rain, at(&g, cold).blizzard, g.blizzard(cold))
            };
            (0..secs).map(second).collect()
        };
        let snow = spell(1, 1.0, 30);
        assert!(
            snow[29].0 > 0.5 && snow.iter().all(|s| s.1 == 0.0),
            "common snowfall hides nothing: {snow:?}"
        );
        spell(0, 0.0, 15);
        let storm = spell(2, 0.8, 30);
        // The news of it comes with the first flake, some ten seconds before one sees less.
        assert!(
            storm[7].0 > 0.3 && storm[7].1 == 0.0 && storm[13].1 < 0.7 && storm[23].1 > 0.95,
            "{storm:?}"
        );
        let after = spell(0, 0.0, 5);
        for (_, seen, held) in [snow, storm, after].concat() {
            assert_eq!(seen > 0.0, held, "people go in for what one sees");
        }
    }

    #[test]
    fn a_leaf_comes_down_swinging_and_settles() {
        // Beside the Hearth, where the ground is there to land on.
        let (g, _) = on(15.0);
        let x = g.world.hearth.0;
        let (mut fx, y) = (Effects::default(), g.world.surface_at(x));
        fx.let_go(vec2(x as f32, y as f32 - 14.0), GREEN, false);
        let (mut way, mut sides) = (vec![], 0);
        for _ in 0..60 * 30 {
            let was = fx.drifts[0].pos;
            fx.drift(&g.world);
            let d = &fx.drifts[0];
            way.push(d.pos.x - was.x);
            assert!(d.pos.y >= was.y && d.pos.y - was.y < 0.1, "it never jumps or rises");
            if d.rests {
                break;
            }
        }
        for v in way.windows(2) {
            sides += usize::from(v[0] * v[1] < 0.0);
        }
        let d = &fx.drifts[0];
        assert!(d.rests && sides >= 4, "at rest: {}, turned round {sides} times", d.rests);
        assert!(g.world.solid(d.pos.x.floor() as i32, d.pos.y as i32), "it lies on something");
        for _ in 0..60 * 31 {
            fx.drift(&g.world);
        }
        assert!(fx.drifts.is_empty(), "and in the end it is gone");
    }
}
