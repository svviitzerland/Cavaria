//! The places of a film: found in a world of the game, with an even path laid for the walker.
use super::script::Set;
use crate::shot::show::{carve, ground, house};
use crate::sim::db::{BiomeId, tile, tile_def};
use crate::sim::game::Game;
use crate::sim::rng::hash2;
use crate::sim::world::{FULL, World, region_of};
use glam::vec2;

pub struct Place {
    pub g: Game,
    /// Where the walker begins, and the row their feet are on.
    pub x: f32,
    pub floor: i32,
}

/// Tiles of even ground behind where the walker begins: as many as the picture shows, and what they came along before.
const BEHIND: i32 = 26;

pub fn build(set: &Set, seed: u64) -> Place {
    let mut g = Game::new(seed);
    g.next_tide = u32::MAX;
    g.ext.next_raid = u32::MAX;
    g.ext.life.stage.next = u64::MAX;
    g.ext.life.next_ask = u64::MAX;
    g.kin.clear();
    let (x, floor) = match *set {
        Set::On => (g.world.hearth.0, g.world.hearth.1 + 1),
        Set::Wood { climate, nth, wide } => wood(&mut g, climate, nth, wide),
        Set::Pit { climate, nth, after, gap } => {
            let (x, floor) = wood(&mut g, climate, nth, 70);
            pit(&mut g.world, x + after, x + after + gap, floor);
            (x, floor)
        }
        Set::Deep { biome, nth, wide } => deep(&mut g, biome, nth, wide),
        Set::Shaft { biome, wide } => shaft(&mut g, biome, wide),
        Set::Hole => hole(&mut g),
        Set::Home => home(&mut g),
    };
    bring(&mut g, x, floor);
    Place { g, x: x as f32, floor }
}

/// Has the ground around a spot in memory.
fn bring(g: &mut Game, x: i32, y: i32) {
    g.player.teleport(vec2(x as f32 + 0.5, y as f32));
    g.keep_world();
}

/// The first of `found` (what it costs, where) and those after it, none nearer to a better one than `apart`.
fn best(mut found: Vec<(i32, (i32, i32))>, nth: usize, apart: i32) -> Option<(i32, i32)> {
    found.sort_unstable();
    let mut kept: Vec<(i32, i32)> = vec![];
    for (_, p) in found {
        if kept.iter().all(|k| (k.0 - p.0).abs() + (k.1 - p.1).abs() >= apart) {
            kept.push(p);
        }
    }
    println!("places: {:?}", &kept[..kept.len().min(6)]);
    kept.get(nth).or(kept.last()).copied()
}

/// A stretch of country that is nearly even by itself and has trees on it.
fn wood(g: &mut Game, climate: u8, nth: usize, wide: i32) -> (i32, i32) {
    let home = g.world.hearth.0;
    let len = wide + 2 * BEHIND;
    let mut found = vec![];
    for x in (0..1800).step_by(12).flat_map(|d| [home + 60 + d, home - 60 - d - len]) {
        if !(0..=len).step_by(8).all(|k| g.world.climate_at(x + k) == climate) {
            continue;
        }
        bring(g, x + len / 2, 40);
        if !g.world.waters_near(x, x + len).is_empty() {
            continue;
        }
        let mut tops: Vec<i32> = (x..x + len).map(|x| g.world.surface_at(x)).collect();
        tops.sort_unstable();
        let mid = tops[tops.len() / 2];
        let rough: i32 = tops.iter().map(|t| (t - mid).abs()).sum();
        let trees =
            (x..x + len).filter(|&x| g.world.get(x, g.world.surface_at(x) - 1) == tile::TRUNK).count();
        found.push((rough - 8 * trees.min(14) as i32, (x + BEHIND, mid)));
    }
    let (x, floor) = best(found, nth, 60).unwrap_or((home + 80, 60));
    bring(g, x + wide / 2, floor);
    for x in x - BEHIND..x + wide + BEHIND {
        shift(&mut g.world, x, floor);
    }
    (x, floor)
}

/// Moves a column of land up or down, with all that stands on it, until its surface is at `floor`.
fn shift(w: &mut World, x: i32, floor: i32) {
    let top = w.surface_at(x);
    let d = floor - top;
    if d == 0 {
        return;
    }
    let rows = top - 26..top + 12;
    let old: Vec<_> =
        rows.clone().map(|y| (w.get(x, y), w.wall(x, y), w.meta(x, y), w.liquid(x, y))).collect();
    for (y, (t, wall, meta, (wet, lava))) in rows.zip(old) {
        w.put(x, y + d, t);
        w.put_wall(x, y + d, wall);
        w.set_meta(x, y + d, meta);
        w.set_liquid(x, y + d, wet, lava);
    }
    w.set_surface(x, floor);
}

/// Takes the ground away from `x0` to `x1`.
fn pit(w: &mut World, x0: i32, x1: i32, floor: i32) {
    for x in x0..x1 {
        for y in floor - 26..floor + 34 {
            w.put(x, y, tile::AIR);
            w.put_wall(x, y, 0);
            w.set_liquid(x, y, 0, false);
        }
        w.set_surface(x, floor + 34);
    }
}

/// A wide cavern of one kind, open to the far caves behind it, with an even way through. Where water or fire runs, the
/// way is a bridge over it.
fn deep(g: &mut Game, biome: BiomeId, nth: usize, wide: i32) -> (i32, i32) {
    let around = [(-30, -12), (0, -12), (30, -12), (-30, 6), (0, 6), (30, 6)];
    let found = (0..160)
        .flat_map(|d| [20 + d * 12, -d * 12])
        .flat_map(|x| (110..1500).step_by(14).map(move |y| (x, y)))
        .filter(|&(x, y)| around.iter().all(|d| g.world.biome_at(x + d.0, y + d.1) == biome))
        .take(400)
        .enumerate()
        .map(|(i, p)| (i as i32, p))
        .collect();
    let (x, floor) = best(found, nth, 70).unwrap_or((20, 300));
    bring(g, x, floor);
    let w = &mut g.world;
    let (over, lava) = (matches!(biome, BiomeId::Drowned | BiomeId::Ember), biome == BiomeId::Ember);
    let grows: &[u8] = match biome {
        BiomeId::Glowmoss => &[tile::GLOWCAP, tile::MUSHROOM, tile::GLOWCAP],
        BiomeId::Chime => &[tile::CRYSTAL, tile::CRYSTAL, tile::GLOWCAP],
        BiomeId::Drowned => &[tile::GLOWCAP, tile::URN],
        BiomeId::Ember => &[tile::EMBERBLOOM],
        BiomeId::Ossuary | BiomeId::Hush => &[tile::BONES, tile::CRYSTAL],
        _ => &[tile::MUSHROOM, tile::GLOWCAP],
    };
    for x in x - 40..x + wide + 40 {
        let h = |salt: i32, by: i32| (hash2(x.div_euclid(by), salt) % 100) as i32;
        // The roof hangs low here and there; in most places it is out of the picture.
        let roof = floor - 9 - h(1, 9) / 20 - h(2, 4) / 34 + if h(3, 6) < 22 { 3 } else { 0 };
        let t = rock(w, x, floor);
        for y in roof..floor {
            w.put(x, y, tile::AIR);
            w.put_wall(x, y, 0);
            w.set_liquid(x, y, 0, false);
        }
        for y in floor..floor + 9 {
            let bridge = y == floor || y == floor + 1 && h(4, 3) < 45;
            let open = over && !bridge && y < floor + 6;
            w.put(x, y, if open { tile::AIR } else { t });
            w.set_liquid(x, y, if open && y >= floor + 2 { FULL } else { 0 }, lava);
            if open {
                w.put_wall(x, y, 0);
            }
        }
        if h(5, 1) < 17 {
            w.put(x, floor - 1, grows[h(6, 1) as usize % grows.len()]);
        }
    }
    (x, floor)
}

/// What the ground is made of here.
fn rock(w: &World, x: i32, y: i32) -> u8 {
    let solid = |t: &u8| tile_def(*t).solid && !tile_def(*t).platform && !tile_def(*t).ore;
    (0..24).map(|d| w.get(x, y + d)).find(solid).unwrap_or(tile::STONE)
}

/// A way down through one kind of ground, as long as a fall of a few beats.
fn shaft(g: &mut Game, biome: BiomeId, wide: i32) -> (i32, i32) {
    let want =
        |g: &Game, x: i32, y: i32| [-20, 0, 24, 48].iter().all(|d| g.world.biome_at(x, y + d) == biome);
    let spot = (0..200)
        .flat_map(|d| [20 + d * 10, -d * 10])
        .flat_map(|x| (110..1600).step_by(20).map(move |y| (x, y)))
        .find(|&(x, y)| want(g, x, y));
    let (x, y) = spot.unwrap_or((20, 200));
    for b in [region_of(x, y - 60), region_of(x, y + 80)] {
        g.world.ensure(b);
    }
    bring(g, x, y);
    for yy in y - 60..y + 80 {
        // Ragged sides: no two rows alike.
        let edge = |salt: i32| i32::from(hash2(yy / 2, salt).is_multiple_of(3));
        for xx in x - wide / 2 - edge(1)..=x + wide / 2 + edge(2) {
            g.world.put(xx, yy, tile::AIR);
            g.world.set_liquid(xx, yy, 0, false);
        }
    }
    (x, y)
}

/// A den in the earth with a bed in it.
fn hole(g: &mut Game) -> (i32, i32) {
    let (x, y) = (g.world.hearth.0 + 30, g.world.hearth.1 + 60);
    bring(g, x, y);
    for xx in x - 24..x + 24 {
        for yy in y - 18..y + 14 {
            g.world.put(xx, yy, tile::DIRT);
            g.world.put_wall(xx, yy, tile::DIRT);
            g.world.set_liquid(xx, yy, 0, false);
        }
    }
    for dx in -5i32..=5 {
        let up = 4 - (dx.abs() - 1).max(0) / 2;
        for d in 1..=up {
            g.world.put(x + dx, y - d, tile::AIR);
        }
    }
    g.world.put(x - 3, y - 1, tile::BED);
    g.world.put(x + 3, y - 1, tile::BARREL);
    g.world.put(x + 4, y - 1, tile::MUSHROOM);
    (x, y)
}

/// A few houses round a fire, which burns 6 tiles ahead of where the walker begins.
fn home(g: &mut Game) -> (i32, i32) {
    let (hx, hy) = g.world.hearth;
    let floor = hy + 1;
    let y = floor - 1;
    bring(g, hx, hy);
    ground(g, hx - 70, hx + 70, floor, 12, 34);
    for (x0, x1, storey, floors) in [(-33, -23, 3, 1), (-19, -10, 3, 2), (10, 21, 3, 2), (25, 33, 3, 1)] {
        let rows = house(g, hx + x0, hx + x1, y, storey, floors);
        for (i, row) in rows.iter().enumerate() {
            for dx in [3, x1 - x0 - 3] {
                g.world.put(hx + x0 + dx, row - 2, tile::PAPERLAMP);
            }
            let inside = if i == 0 { [tile::TABLE, tile::SHELF] } else { [tile::BED, tile::BOOKCASE] };
            g.world.put(hx + x0 + 2, *row, inside[0]);
            g.world.put(hx + x1 - 2, *row, inside[1]);
        }
    }
    for dx in [-7, 7] {
        g.world.put(hx + dx, y, tile::LAMPPOST);
    }
    for (dx, h) in [(-42, 8), (-37, 6), (38, 7), (45, 9), (52, 6), (-50, 7)] {
        crate::sim::worldgen::grow_tree(&mut g.world, hx + dx, y, h);
    }
    carve(g, hx - 6, floor - 4, hx + 6, y, 0);
    g.world.put(hx, y, tile::CAMPFIRE);
    (hx - 6, floor)
}
