//! How warm or cold a spot is, and what the sky brings there. One place to ask, so that whatever
//! comes to change it changes it for everything at once. The time of year comes in here (season.rs).
use super::db::{BiomeId, tile};
use super::game::Game;
use super::passing;
use super::rng::hash2;
use super::season::{LANDS, SLEET};
use super::world::World;
use glam::Vec2;

/// What falls or blows when the weather turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falls {
    Rain,
    Snow,
    Sand,
}

/// Rows above this are cold on any peak.
pub const COLD_ROW: i32 = 20;
/// How far a fire warms, in tiles.
const FIRESIDE: i32 = 4;
/// Warmth a row above `COLD_ROW` takes away, and the most height ever takes.
const LAPSE: f32 = 0.02;
const HIGHEST: f32 = 0.8;
/// Deep ground, all year.
const MILD: f32 = 0.05;
/// Rows over which the weather above gives way to the ground.
const EASES: f32 = 9.0;
/// Colder than this people shiver, warmer than the other they sweat.
pub const COLD: f32 = -0.45;
pub const HOT: f32 = 0.5;

/// How much colder it is at a height than down in the land.
pub fn lapse(y: i32) -> f32 {
    ((COLD_ROW - y).max(0) as f32 * LAPSE).min(HIGHEST)
}

impl World {
    /// Warmth of the open air over a country at this hour of the year, -1 bitter to 1 scorching.
    pub fn land_warmth(&self, x: i32) -> f32 {
        self.now.air[usize::from(self.climate_at(x)) % LANDS]
    }
    /// The same at a height: high rows are colder.
    pub fn air_at(&self, x: i32, y: i32) -> f32 {
        self.land_warmth(x) - lapse(y)
    }
    /// What the weather brings to the ground at a column.
    pub fn falls(&self, x: i32) -> Falls {
        match self.climate_at(x) {
            3 => Falls::Sand,
            _ if self.air_at(x, self.surface_at(x)) < SLEET => Falls::Snow,
            _ => Falls::Rain,
        }
    }
}

/// What a country above ground is called, by `World::climate_at`.
pub fn land_name(c: u8) -> &'static str {
    ["green woods", "snowfields", "red woods", "dunes", "heath", "fens", "high peaks", "ash fields"]
        .get(c as usize)
        .copied()
        .unwrap_or("open sky")
}

/// Where rain gathers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puddle {
    /// Its middle, half of its width, and the floor it lies on.
    pub x: f32,
    pub half: f32,
    pub y: i32,
}
/// Columns to a stretch of ground, which has one puddle at most.
pub const STRETCH: i32 = 9;
/// Rows of open air it takes over it.
const OPEN: i32 = 12;

impl World {
    /// The puddle of the stretch of ground around a column, once it rains there: always in the same
    /// place, on level ground of the land's own under the open sky, where it cannot run off.
    pub fn puddle(&self, x: i32) -> Option<Puddle> {
        let n = x.div_euclid(STRETCH);
        let h = hash2(n, self.seed as i32 ^ 0x5eaf);
        if h.is_multiple_of(5) {
            return None;
        }
        let lies = |mid: &i32| {
            let y = self.surface_at(*mid);
            let bed = |x: i32| {
                self.surface_at(x) == y
                    && passing::wild(self, x, y)
                    && !self.solid(x, y - 1)
                    && self.dry(x, y - 1)
            };
            (mid - 1..=mid + 1).all(bed) && [mid - 2, mid + 2].iter().all(|x| self.surface_at(*x) <= y)
        };
        let from = n * STRETCH + 2;
        let mid = (from..from + STRETCH - 4).filter(lies).min_by_key(|m| hash2(*m, h as i32))?;
        let y = self.surface_at(mid);
        let half = 0.9 + (h >> 16 & 3) as f32 * 0.2;
        ((2..OPEN).all(|d| !self.solid(mid, y - d)) && self.falls(mid) == Falls::Rain).then_some(Puddle {
            x: mid as f32 + 0.5,
            half,
            y,
        })
    }
    fn dry(&self, x: i32, y: i32) -> bool {
        self.liquid(x, y).0 == 0
    }
}

impl Game {
    /// How warm a spot is, from the land, height or depth, hour, weather, and any fire or lava
    /// close by: -1 bitter, 0 mild, 1 scorching.
    pub fn warmth(&self, at: Vec2) -> f32 {
        let w = &self.world;
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        // The first rows of ground take the edge off the weather, and below them it is never felt.
        let deep = ((at.y - w.surface_at(x) as f32) / EASES).clamp(0.0, 1.0);
        let deep = deep * deep * (3.0 - 2.0 * deep);
        let ground = match w.biome_at(x, y) {
            BiomeId::Frost => -0.8,
            BiomeId::Ember => 0.8,
            _ => MILD,
        };
        let air = w.air_at(x, y) - self.ext.nature.weather.rain * 0.1;
        let own = air + (ground - air) * deep;
        let mut fire = 0.0f32;
        for dy in -FIRESIDE..=FIRESIDE {
            for dx in -FIRESIDE..=FIRESIDE {
                let (l, lava) = w.liquid(x + dx, y + dy);
                let heat = match w.get(x + dx, y + dy) {
                    tile::HEARTH | tile::CAMPFIRE | tile::FORGE | tile::KITCHEN => 0.9,
                    tile::VENT => 0.6,
                    _ if lava && l > 10 => 1.2,
                    _ => continue,
                };
                let d = dx.abs().max(dy.abs()) as f32 / (FIRESIDE + 1) as f32;
                fire = fire.max(heat * (1.0 - d));
            }
        }
        (own + fire).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    #[test]
    fn warmth_follows_land_height_and_fire() {
        let mut g = Game::new(3);
        g.time = 0.3;
        g.stand_in(1);
        // Well away from the first campfire.
        let x = g.player.body.pos.x as i32 + 30;
        let at = vec2(x as f32 + 0.5, g.world.surface_at(x) as f32 - 0.5);
        assert!(g.warmth(at) < COLD, "snow country is cold: {}", g.warmth(at));
        assert_eq!(g.world.falls(at.x as i32), Falls::Snow);
        let (x, y) = (at.x as i32, at.y as i32);
        g.world.put(x + 1, y, tile::CAMPFIRE);
        assert!(g.warmth(at) > COLD, "but not by a fire");
        g.stand_in(3);
        assert!(g.warmth(g.player.body.pos) > HOT);
        assert!(g.warmth(vec2(g.player.body.pos.x, -60.0)) < g.warmth(g.player.body.pos) - 0.5);
    }

    /// Rain gathers here and there on level ground under the open sky, always in the same places.
    #[test]
    fn puddles_lie_on_level_ground() {
        let mut all = 0;
        for seed in 1..=6 {
            let mut g = Game::new(seed);
            g.set_date(8.3);
            let hx = g.world.hearth.0;
            for n in -20..=20 {
                let Some(p) = g.world.puddle(hx + n * STRETCH) else { continue };
                all += 1;
                let mid = p.x.floor() as i32;
                let level = |x: i32| g.world.surface_at(x) == p.y && g.world.solid(x, p.y);
                assert!((mid - 1..=mid + 1).all(level), "not level at {mid}");
                let held = |x: i32| g.world.surface_at(x) <= p.y;
                assert!(held(mid - 2) && held(mid + 2) && p.half <= 1.5, "it runs off at {mid}");
                let from = mid.div_euclid(STRETCH) * STRETCH;
                assert!((from..from + STRETCH).all(|x| g.world.puddle(x) == Some(p)), "one to a stretch");
                g.world.set(mid, p.y - 4, tile::PLANKS);
                assert_eq!(g.world.puddle(mid), None, "no rain falls through a roof");
            }
        }
        println!("{all} puddles on 246 stretches");
        assert!((40..200).contains(&all), "{all} puddles");
    }
}
