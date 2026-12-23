//! How warm or cold a spot is, and what the sky brings there. One place to ask, so that whatever
//! comes to change it changes it for everything at once. The time of year comes in here (season.rs).
use super::db::{BiomeId, tile};
use super::game::Game;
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
}
