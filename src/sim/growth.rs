//! What grows, and when. Under the open sky plants follow the year: they rush in summer, slow down
//! in autumn and rest in winter, without dying. Below the ground and in a lit room it is always
//! the same mild day, so a cellar garden feeds a colony all year.
use super::db::{TileId, item, tile};
use super::game::{Game, tile_center};
use super::rng::hash2;
use super::season::{LANDS, Season, table};
use super::worldgen::{crown, grow_tree};

/// Rows below the surface from which the weather no longer matters to roots.
const CELLAR: i32 = 5;
/// Steps a sapling takes from a sprout to the last one before it is a tree.
pub const SAPLING_STEPS: u8 = 4;
/// Mark on the foot of a tree that is still growing.
pub const YOUNG: u8 = 1;
/// Height at which a sapling counts as a tree.
const FIRST: i32 = 3;
/// Odds of a step up at each look, on a mild day. A step takes about a third of a day that way, and the
/// whole way from a sprout to a grown tree about three.
const STEP: f32 = 0.18;

impl Game {
    /// Is this spot out in the weather? A room keeps it out, and so does enough ground.
    pub fn outdoors(&self, x: i32, y: i32) -> bool {
        y < self.world.surface_at(x) + CELLAR && self.ext.rooms.of((x, y)).is_none_or(|r| r.lights == 0)
    }
    /// How fast things grow at a spot, against 1, given what the year says for the open sky. In
    /// land where it freezes nothing grows, whatever the month.
    fn plant_pace(&self, x: i32, y: i32, year: f32) -> f32 {
        if self.ext.year.still || !self.outdoors(x, y) {
            return 1.0;
        }
        let warm = self.world.now.mean[usize::from(self.world.climate_at(x)) % LANDS];
        // What grows in snow country is hardy. It starts late and stops early, but whoever wakes
        // there has something to eat within the first days, as everywhere.
        let land = if self.world.climate_at(x) == 1 { warm + 0.65 } else { warm };
        year * ((land - table().freeze) / 0.1).clamp(0.0, 1.0)
    }
    pub fn crop_pace(&self, x: i32, y: i32) -> f32 {
        self.plant_pace(x, y, self.world.now.grow)
    }
    pub(super) fn berry_pace(&self, x: i32, y: i32) -> f32 {
        self.plant_pace(x, y, self.world.now.berry)
    }

    /// What comes up by itself on a tile of grass under the open sky, now and then: flowers in
    /// spring, mushrooms in autumn, tall grass in between.
    pub(super) fn wild_growth(&mut self, x: i32, y: i32) {
        let now = self.world.now;
        let pace = self.crop_pace(x, y);
        let (t, odds): (TileId, f32) = if now.bloom > 0.35 && self.rng.chance(0.35) {
            (tile::FLOWER, 0.02)
        } else if now.turned > 0.25 && now.season == Season::Autumn && self.ring(x) && self.shaded(x, y) {
            (tile::MUSHROOM, 0.06)
        } else {
            (tile::TALLGRASS, 0.02)
        };
        if self.rng.chance(odds * pace.min(1.5)) {
            self.world.put(x, y - 1, t);
        }
    }
    /// Is this a place where mushrooms come up this year? They stand together, a few in a patch,
    /// and most trees have none.
    fn ring(&self, x: i32) -> bool {
        let year = self.world.now.year ^ self.world.seed as i32;
        hash2(x.div_euclid(6), year).is_multiple_of(3) && hash2(x, !year).is_multiple_of(2)
    }
    /// Leaves or a trunk close by overhead.
    pub(super) fn shaded(&self, x: i32, y: i32) -> bool {
        (1..9).any(|d| matches!(self.world.get(x, y - d), tile::LEAVES))
            || [-2, -1, 1, 2].iter().any(|d| self.world.get(x + d, y - 1) == tile::TRUNK)
    }
    /// Mushrooms and flowers do not last a frost.
    pub(super) fn wild_frost(&mut self, x: i32, y: i32) {
        let cold = self.world.now.air[usize::from(self.world.climate_at(x)) % LANDS] < table().freeze;
        if cold && self.outdoors(x, y) && !self.ext.year.still && self.rng.chance(0.4) {
            self.world.set(x, y, tile::AIR);
        }
    }

    /// A sprout, a seedling, a bush of a tree, and then a small tree.
    pub(super) fn sapling_grows(&mut self, x: i32, y: i32) {
        if !self.rng.chance(STEP * self.crop_pace(x, y)) {
            return;
        }
        let m = self.world.meta(x, y);
        if m + 1 < SAPLING_STEPS {
            self.world.set_meta(x, y, m + 1);
        } else if (1..FIRST + 2).all(|d| !self.world.solid(x, y - d)) {
            grow_tree(&mut self.world, x, y, FIRST);
            self.world.set_meta(x, y, YOUNG);
        }
    }
    /// A young tree gets one tile taller, up to a height of its own. With something in its way it waits.
    pub(super) fn tree_grows(&mut self, x: i32, y: i32) {
        if !self.rng.chance(STEP * self.crop_pace(x, y)) {
            return;
        }
        let h = (0..40).take_while(|d| self.world.get(x, y - d) == tile::TRUNK).count() as i32;
        if h >= 5 + (hash2(x, y) % 5) as i32 {
            self.world.set_meta(x, y, 0);
            return;
        }
        let w = &mut self.world;
        if (h..h + 2).any(|d| w.solid(x, y - d)) || !matches!(w.get(x, y - h), tile::AIR | tile::LEAVES) {
            return;
        }
        // The crown moves up. A neighbour's leaves stay where they are.
        let cold = w.climate_at(x) == 1;
        for (dx, dy) in crown(cold, h) {
            let (tx, ty) = (x + dx, y - h + dy);
            let other =
                (tx - 3..=tx + 3).any(|c| c != x && (-3..=4).any(|d| w.get(c, ty + d) == tile::TRUNK));
            if w.get(tx, ty) == tile::LEAVES && !other {
                w.put(tx, ty, tile::AIR);
            }
        }
        w.put(x, y - h, tile::TRUNK);
        for (dx, dy) in crown(cold, h + 1) {
            let at = (x + dx, y - h - 1 + dy);
            if w.get(at.0, at.1) == tile::AIR {
                w.put(at.0, at.1, tile::LEAVES);
            }
        }
    }

    /// Dead wood comes off trees in autumn: a felled one gives a log more for every three, and
    /// standing ones drop a branch every few days.
    pub(super) fn dead_wood(&mut self, x: i32, y: i32) {
        let now = self.world.now;
        let least = now.season == Season::Autumn && now.turned > 0.3;
        // Only from the foot of a tree, so a tall one drops no more than a short one.
        if !least || self.world.get(x, y + 1) == tile::TRUNK || !self.rng.chance(0.02) {
            return;
        }
        let near = self.drops.iter().filter(|d| (d.body.pos.x - x as f32).abs() < 12.0).count();
        if near < 3 {
            let side = if self.rng.chance(0.5) { 1 } else { -1 };
            self.drop_item(tile_center(x + side, y - 3), item::WOOD, 1);
        }
    }
    /// Logs a felled tree gives for every three tiles of trunk.
    pub(super) fn logs_in_three(&self) -> i32 {
        if self.world.now.season == Season::Autumn && !self.ext.year.still { 3 } else { 2 }
    }

    /// How much is heard of birds by day and crickets by night, 0 to 1.
    pub fn wild_noise(&self, x: f32) -> f32 {
        let now = &self.world.now;
        let warm = now.mean[usize::from(self.world.climate_at(x as i32)) % LANDS];
        if self.ext.year.still { 1.0 } else { ((warm + 0.42) / 0.4).clamp(0.0, 1.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::DAY_SECS;

    /// Looks a tile gets in a day, about.
    const LOOKS: u32 = (DAY_SECS / 35.0) as u32;
    const SPRING: f32 = 3.0;
    const SUMMER: f32 = 8.5;
    const AUTUMN: f32 = 14.5;
    const WINTER: f32 = 20.5;

    /// A colony in the green woods on a day of the year, and a column beside the Hearth.
    fn home(day: f32) -> (Game, i32) {
        let mut g = (1..99).map(Game::new).find(|g| g.world.climate == 0).expect("the green woods");
        g.set_date(day);
        let x = g.world.hearth.0 + 6;
        (g, x)
    }
    /// How many of a hundred plants have come a step further after `days`.
    fn grown(g: &mut Game, x: i32, y: i32, plant: TileId, from: u8, days: f32) -> u32 {
        let mut n = 0;
        for _ in 0..100 {
            g.world.put(x, y + 1, tile::GRASS);
            g.world.put(x, y, plant);
            g.world.set_meta(x, y, from);
            (0..(LOOKS as f32 * days) as u32).for_each(|_| g.tile_tick(x, y));
            n += u32::from(g.world.meta(x, y) != from);
        }
        n
    }

    #[test]
    fn crops_rest_in_winter_outside_and_never_below_or_in_a_lit_room() {
        for (day, lo, hi) in [(SPRING, 90, 100), (SUMMER, 90, 100), (AUTUMN, 90, 100), (WINTER, 0, 0)] {
            let (mut g, x) = home(day);
            let y = g.world.surface_at(x) - 1;
            let n = grown(&mut g, x, y, tile::BARLEY, 0, 0.5);
            assert!((lo..=hi).contains(&n), "outside on day {day}: {n} of 100");
            // It rests. It does not die.
            assert_eq!(g.world.get(x, y), tile::BARLEY);
            let n = grown(&mut g, x, y + 12, tile::BARLEY, 0, 0.5);
            assert!(n >= 90, "in a cellar on day {day}: {n} of 100");
        }
        // A house on the surface: in the dark it is as good as outside, with a light it is summer.
        let (mut g, x) = home(WINTER);
        let y = g.world.surface_at(x) - 1;
        for tx in x - 3..=x + 4 {
            for ty in y - 3..=y + 1 {
                let wall = tx == x - 3 || tx == x + 4 || ty == y - 3 || ty == y + 1;
                g.world.put(tx, ty, if wall { tile::PLANKS } else { tile::AIR });
                g.world.put_wall(tx, ty, tile::PLANKS);
            }
        }
        g.world.put(x - 3, y, tile::DOOR);
        g.world.put(x + 2, y, tile::BED);
        g.rooms_now();
        assert_eq!(grown(&mut g, x, y, tile::BARLEY, 0, 0.5), 0, "a dark room");
        g.world.put(x + 1, y - 2, tile::TORCH);
        g.rooms_now();
        assert!(grown(&mut g, x, y, tile::BARLEY, 0, 0.5) >= 90, "a lit room");
    }

    /// From a sprout to a tree takes days, and every size in between is seen on the way.
    #[test]
    fn a_sapling_grows_up_step_by_step() {
        let (mut g, x) = home(SUMMER);
        let y = g.world.surface_at(x) - 1;
        for tx in x - 5..=x + 5 {
            (0..18).for_each(|d| g.world.put(tx, y - d, tile::AIR));
        }
        g.world.put(x, y + 1, tile::GRASS);
        let mut looks = vec![];
        for _ in 0..12 {
            (0..18).for_each(|d| (x - 4..=x + 4).for_each(|tx| g.world.put(tx, y - d, tile::AIR)));
            g.world.put(x, y, tile::SAPLING);
            let (mut last, mut n) = (0, 0);
            loop {
                g.tile_tick(x, y);
                n += 1;
                let h = (0..30).take_while(|d| g.world.get(x, y - d) == tile::TRUNK).count() as i32;
                let size = if h == 0 { i32::from(g.world.meta(x, y)) } else { h + 1 };
                assert!(size == last || size == last + 1, "from {last} to {size}");
                last = size;
                if h > 0 && g.world.meta(x, y) == 0 {
                    assert!((5..10).contains(&h), "{h} tall");
                    break;
                }
                assert!(n < 2000, "stuck at {size}");
            }
            // The crown of the grown tree is the one a wild tree of that height has.
            let leaves = |g: &Game| {
                let all = (0..18).flat_map(|d| (x - 4..=x + 4).map(move |tx| (tx, y - d)));
                all.filter(|p| g.world.get(p.0, p.1) == tile::LEAVES).collect::<Vec<_>>()
            };
            let own = leaves(&g);
            (0..18).for_each(|d| (x - 4..=x + 4).for_each(|tx| g.world.put(tx, y - d, tile::AIR)));
            grow_tree(&mut g.world, x, y, last - 1);
            assert_eq!(own, leaves(&g));
            looks.push(n);
        }
        let days = looks.iter().sum::<u32>() as f32 / 12.0 / LOOKS as f32;
        assert!((1.5..4.5).contains(&days), "{days:.1} days");
    }

    #[test]
    fn the_first_days_feed_a_colony_in_every_land_it_may_wake_in() {
        // Green woods, snow country and red woods: a new world begins in spring in all of them.
        for land in 0..3 {
            let mut g = (1..99).map(Game::new).find(|g| g.world.climate == land).expect("a home there");
            let x = g.world.hearth.0 + 6;
            let y = g.world.surface_at(x) - 1;
            let mut pace = |day: f32| {
                g.set_date(day);
                g.crop_pace(x, y)
            };
            let first = (0..8).map(|k| pace(0.3 + k as f32 * 0.5)).sum::<f32>() / 8.0;
            assert!(first > 0.55, "land {land}: {first:.2} of the pace of a mild day in the first four");
            assert!(pace(SUMMER) > 1.0 && pace(WINTER) < 0.01, "land {land}");
        }
    }

    #[test]
    fn berries_come_twice_as_fast_in_summer() {
        let full = |day: f32| {
            let (mut g, x) = home(day);
            let y = g.world.surface_at(x) - 1;
            // A picked bush counts down to none.
            grown(&mut g, x, y, tile::BERRYBUSH, 1, 0.25)
        };
        let (spring, summer, winter) = (full(SPRING), full(SUMMER), full(WINTER));
        assert!(summer as f32 > spring as f32 * 1.4 && winter == 0, "{spring} {summer} {winter}");
    }

    #[test]
    fn every_season_leaves_something_on_the_ground() {
        // What stands on fifty tiles of grass between trees after two days.
        let after = |day: f32| {
            let (mut g, x0) = home(day);
            let y = g.world.surface_at(x0) - 14;
            g.drops.clear();
            for x in x0..x0 + 60 {
                (y - 8..y).for_each(|y| g.world.put(x, y, tile::AIR));
                g.world.put(x, y, tile::GRASS);
                if x % 6 == 0 {
                    (y - 5..y).for_each(|y| g.world.put(x, y, tile::TRUNK));
                    g.world.put(x, y - 6, tile::LEAVES);
                }
            }
            for _ in 0..LOOKS * 2 {
                for x in x0..x0 + 60 {
                    g.tile_tick(x, y);
                    g.tile_tick(x, y - 1);
                }
            }
            let count = |t: TileId| (x0..x0 + 60).filter(|x| g.world.get(*x, y - 1) == t).count();
            (count(tile::FLOWER), count(tile::MUSHROOM), g.drops.len(), g, y)
        };
        let (flowers, mushrooms, logs, ..) = after(SPRING);
        assert!(flowers >= 4 && mushrooms == 0 && logs == 0, "spring: {flowers} {mushrooms} {logs}");
        let (_, mushrooms, logs, mut g, y) = after(AUTUMN);
        assert!((1..=14).contains(&mushrooms), "autumn: {mushrooms} mushrooms, a few in a patch");
        assert!((1..=12).contains(&logs), "autumn: {logs} branches");
        // The first hard frost takes them, and a flower with them, but not in a cellar.
        g.set_date(WINTER);
        let x0 = g.world.hearth.0 + 6;
        let below = (x0 + 3, g.world.surface_at(x0 + 3) + 9);
        g.world.put(below.0, below.1, tile::MUSHROOM);
        g.world.put(x0 + 1, y - 1, tile::FLOWER);
        for _ in 0..LOOKS {
            (x0..x0 + 60).for_each(|x| g.tile_tick(x, y - 1));
            g.tile_tick(below.0, below.1);
        }
        let left = (x0..x0 + 60).filter(|x| matches!(g.world.get(*x, y - 1), tile::MUSHROOM | tile::FLOWER));
        assert_eq!(left.count(), 0);
        assert_eq!(g.world.get(below.0, below.1), tile::MUSHROOM);
    }

    #[test]
    fn food_keeps_in_the_frost_and_goes_off_in_the_heat() {
        let left = |day: f32| {
            let mut g = home(day).0;
            g.stores = crate::sim::inv::Stores::default();
            g.stores.add(item::BERRY, 60);
            g.spoil();
            g.stores.get(item::BERRY)
        };
        assert_eq!((left(SPRING), left(SUMMER), left(WINTER)), (50, 48, 60));
    }
}
