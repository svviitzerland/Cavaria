//! How warm or cold a spot is, and what the sky brings there. One place to ask, so that whatever
//! comes to change it (a time of year, say) changes it for everything at once.
use super::db::{BiomeId, tile};
use super::game::Game;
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
const COLD_ROW: i32 = 20;
/// How far a fire warms, in tiles.
const FIRESIDE: i32 = 4;
/// Colder than this people shiver, warmer than the other they sweat.
pub const COLD: f32 = -0.45;
pub const HOT: f32 = 0.5;

impl World {
    /// Warmth of the land in a country by itself, -1 bitter to 1 scorching.
    pub fn land_warmth(&self, x: i32) -> f32 {
        // The green woods, snow, red woods, dunes, heath, fens, peaks and ash.
        [0.1, -0.75, 0.0, 0.5, 0.0, 0.1, -0.2, 0.55][usize::from(self.climate_at(x)) % 8]
    }
    /// What the weather brings to the ground at a column.
    pub fn falls(&self, x: i32) -> Falls {
        match self.climate_at(x) {
            1 => Falls::Snow,
            3 => Falls::Sand,
            6 if self.surface_at(x) < COLD_ROW => Falls::Snow,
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
        let own = if y < w.surface_at(x) + 6 {
            let high = (COLD_ROW - y).max(0) as f32 * 0.02;
            let hour = (self.daylight() - 0.5) * 0.3;
            w.land_warmth(x) - high.min(0.8) + hour - self.ext.nature.weather.rain * 0.1
        } else {
            match w.biome_at(x, y) {
                BiomeId::Frost => -0.8,
                BiomeId::Ember => 0.8,
                _ => 0.0,
            }
        };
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
