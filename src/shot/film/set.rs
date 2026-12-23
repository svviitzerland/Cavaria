//! The places of a film: found in a world of the game, with an even path laid for the walker.
use super::script::{Lay, Set, behind};
use crate::gfx::flora::kinds;
use crate::shot::show::{carve, ground, house};
use crate::sim::db::{BiomeId, TileId, biome_def, find_tile, tile, tile_def};
use crate::sim::game::{Fx, Game, tile_center};
use crate::sim::rng::hash2;
use crate::sim::world::{FULL, World, region_of};
use glam::vec2;

pub struct Place {
    pub g: Game,
    /// Where the walker begins, and the row their feet are on.
    pub x: f32,
    pub floor: i32,
    /// Column 0 of whatever is laid here: where they first stood.
    pub zero: i32,
    pub houses: Vec<House>,
}

/// A house, piece by piece in the order it goes up, and how many of them stand.
pub struct House {
    pieces: Vec<((i32, i32), TileId, TileId)>,
    up: usize,
}
impl House {
    /// Raises it to a share of the whole. Gives back the pieces that are new.
    pub fn raise(&mut self, w: &mut World, share: f32) -> Vec<((i32, i32), TileId)> {
        let to = (self.pieces.len() as f32 * share.clamp(0.0, 1.0)).ceil() as usize;
        let new = self.up..to.max(self.up);
        self.up = new.end;
        let new = &self.pieces[new];
        for ((x, y), t, wall) in new {
            w.put(*x, *y, *t);
            w.put_wall(*x, *y, *wall);
        }
        new.iter().filter(|p| p.1 != tile::AIR).map(|p| (p.0, p.1)).collect()
    }
}

/// Tiles over which even ground finds back to the height of the country around it.
const EASE: i32 = 34;

pub fn build(set: &Set, seed: u64) -> Place {
    let mut g = Game::new(seed);
    g.next_tide = u32::MAX;
    g.ext.next_raid = u32::MAX;
    g.ext.life.stage.next = u64::MAX;
    g.ext.life.next_ask = u64::MAX;
    g.kin.clear();
    let (x, floor) = match *set {
        Set::On => (g.world.hearth.0, g.world.hearth.1 + 1),
        Set::Wood { climate, nth, wide, back } => wood(&mut g, climate, nth, (back, wide), false),
        Set::Blossom { nth, wide } => wood(&mut g, 0, nth, (behind(), wide), true),
        Set::Lake { ref kind, nth, at } => lake(&mut g, kind, nth, at),
        Set::Pit { climate, nth, after, gap } => {
            let (x, floor) = wood(&mut g, climate, nth, (behind(), 60), false);
            pit(&mut g.world, x + after, x + after + gap, floor);
            (x, floor)
        }
        Set::Deep { biome, nth, wide } => deep(&mut g, biome, nth, wide),
        Set::Shaft { biome, wide } => shaft(&mut g, biome, wide),
        Set::Hole => hole(&mut g),
        Set::Home => home(&mut g),
    };
    bring(&mut g, x, floor);
    Place { g, x: x as f32, floor, zero: x, houses: vec![] }
}

impl Place {
    /// Does to the land what the script says. Of a house only the plan is made: it goes up with `House::raise`.
    pub fn lay(&mut self, what: &Lay) -> Option<Fx> {
        let (zero, floor) = (self.zero, self.floor);
        let rock = rock(&self.g.world, zero, floor);
        let name = |n: &str| if n == "rock" { rock } else { find_tile(n) };
        let w = &mut self.g.world;
        let mut each = |x0: i32, x1: i32, r0: i32, r1: i32, to: &mut dyn FnMut(&mut World, i32, i32)| {
            for x in zero + x0..=zero + x1 {
                for r in r0..=r1 {
                    to(w, x, floor - 1 - r);
                }
            }
        };
        match *what {
            Lay::Tiles(x0, x1, r0, r1, ref t) => {
                let t = name(t);
                each(x0, x1, r0, r1, &mut |w, x, y| {
                    w.set_liquid(x, y, 0, false);
                    w.put(x, y, t);
                });
            }
            Lay::Walls(x0, x1, r0, r1, ref t) => {
                let t = name(t);
                each(x0, x1, r0, r1, &mut |w, x, y| w.put_wall(x, y, t));
            }
            Lay::Air(x0, x1, r0, r1) => each(x0, x1, r0, r1, &mut |w, x, y| {
                w.set_liquid(x, y, 0, false);
                w.put(x, y, tile::AIR);
                w.put_wall(x, y, 0);
            }),
            Lay::Water(x0, x1, r0, r1) | Lay::Lava(x0, x1, r0, r1) => {
                let hot = matches!(what, Lay::Lava(..));
                each(x0, x1, r0, r1, &mut |w, x, y| {
                    w.put(x, y, tile::AIR);
                    w.set_liquid(x, y, FULL, hot);
                });
            }
            Lay::Tree(x, high) => crate::sim::worldgen::grow_tree(w, zero + x, floor - 1, high),
            Lay::Slope(x0, x1, down, to) => {
                for x in x0.min(to)..=x0.max(to) {
                    let k = ((x - x0) as f32 / (x1 - x0) as f32).clamp(0.0, 1.0);
                    let k = k * k * (3.0 - 2.0 * k);
                    shift(w, zero + x, floor + (down as f32 * k).round() as i32);
                }
            }
            Lay::House(x0, x1, storey, floors) => {
                let plan = plan(&mut self.g, zero + x0, zero + x1, floor - 1, storey, floors);
                self.houses.push(plan);
            }
            Lay::Strike(x, r) | Lay::Break(x, r) => {
                let (x, y) = (zero + x, floor - 1 - r);
                let (at, tile) = (tile_center(x, y), w.get(x, y));
                if matches!(what, Lay::Break(..)) {
                    w.put(x, y, tile::AIR);
                    w.damage.remove(&(x, y));
                    return Some(Fx::Break { at, tile, flow: 0, mine: true });
                }
                let whole = w.hard(x, y, tile);
                *w.damage.entry((x, y)).or_default() += whole * 0.3;
                return Some(Fx::Strike { at, tile, flow: 0, mine: true });
            }
        }
        None
    }
}

/// A house as it will stand, taken down again into its pieces: the stone under it, the walls from the ground up, the
/// floors and what is behind them, the roof, and at last the door, the windows and the lamps.
fn plan(g: &mut Game, x0: i32, x1: i32, y: i32, storey: i32, floors: i32) -> House {
    let storey = storey.max(4);
    let (left, right, top, low) = (x0 - 2, x1 + 2, y - floors * (storey + 1) - 7, y + 2);
    let see = |g: &Game| -> Vec<((i32, i32), TileId, TileId)> {
        let all = (top..=low).flat_map(|y| (left..=right).map(move |x| (x, y)));
        all.map(|p| (p, g.world.get(p.0, p.1), g.world.wall(p.0, p.1))).collect()
    };
    let before = see(g);
    let rows = house(g, x0, x1, y, storey, floors);
    for (i, row) in rows.iter().enumerate() {
        for x in [x0 + 3, x1 - 3] {
            g.world.put(x, row - storey + 1, tile::PAPERLAMP);
        }
        let inside = if i == 0 { [tile::TABLE, tile::SHELF] } else { [tile::BED, tile::BOOKCASE] };
        g.world.put(x0 + 2, *row, inside[0]);
        g.world.put(x1 - 2, *row, inside[1]);
    }
    let after = see(g);
    let mut pieces = vec![];
    for (old, new) in before.into_iter().zip(after) {
        if (old.1, old.2) != (new.1, new.2) {
            g.world.put(old.0.0, old.0.1, old.1);
            g.world.put_wall(old.0.0, old.0.1, old.2);
            pieces.push(new);
        }
    }
    let late =
        [tile::DOOR, tile::GLASS, tile::PAPERLAMP, tile::TABLE, tile::SHELF, tile::BED, tile::BOOKCASE];
    pieces.sort_by_key(|((x, py), t, _)| {
        let roof = y - floors * (storey + 1) + 1;
        let step = match *t {
            _ if *py > y => 0,
            t if late.contains(&t) => 4,
            _ if *py <= roof => 3,
            _ if *x == x0 || *x == x1 => 1,
            _ => 2,
        };
        // The walls behind the windows and lamps go up with the others: only what is in front comes late.
        (step, if step == 4 { 0 } else { -*py }, *x)
    });
    House { pieces, up: 0 }
}

/// Real water of the world, and level ground on its western bank. `at` tells whether one stands on the bank or on the ice.
fn lake(g: &mut Game, kind: &str, nth: usize, at: i32) -> (i32, i32) {
    let home = g.world.hearth.0;
    let all = g.world.waters_near(home - 24_000, home + 24_000).into_iter();
    let mut all: Vec<_> = all.filter(|k| format!("{:?}", k.kind).eq_ignore_ascii_case(kind)).collect();
    all.sort_by_key(|k| ((k.x - home).abs(), k.x));
    println!(
        "waters: {:?}",
        all.iter().take(8).map(|k| (k.x, k.half, k.deep, g.world.climate_at(k.x))).collect::<Vec<_>>()
    );
    let k = all[nth.min(all.len() - 1)];
    let west = k.x - k.half;
    bring(g, west, k.level);
    if at >= 0 {
        return (west + at, k.level);
    }
    for x in west - behind() * 2..west {
        shift(&mut g.world, x, k.level - 1);
    }
    // Far down there is earth behind the water. In a picture that stands upright one would see where it begins.
    for x in west - 2..=k.x + k.half + 2 {
        for y in k.level..k.level + k.deep + 6 {
            if g.world.liquid(x, y).0 > 0 {
                g.world.put_wall(x, y, 0);
            }
        }
    }
    (west + at, k.level - 1)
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

/// A stretch of country that is nearly even by itself and has trees on it, wild cherries if they are asked for. It is made
/// even for `wide` tiles from where the walker begins and for `back` tiles behind them.
fn wood(g: &mut Game, climate: u8, nth: usize, (back, wide): (i32, i32), white: bool) -> (i32, i32) {
    let home = g.world.hearth.0;
    let len = back + wide + behind();
    let mut found = vec![];
    // All eight countries come by on each side within two thousand tiles, but not all of them have dry ground there.
    for x in (0..5200).step_by(12).flat_map(|d| [home + 60 + d, home - 60 - d - len]) {
        if !(0..=len).step_by(8).all(|k| g.world.climate_at(x + k) == climate) {
            continue;
        }
        let seed = g.world.seed;
        let cherries = |x: &i32| kinds::blossom(seed, *x, climate).is_some();
        let much = (x + back - 4..x + back + 14).filter(cherries).count() as i32;
        // A group of trees is some 26 columns wide, and a good half of it is of its own kind.
        if white && much < 12 {
            continue;
        }
        bring(g, x + len / 2, 40);
        if !g.world.waters_near(x, x + len).is_empty() {
            continue;
        }
        // Nobody has built here: a walk through the country does not lead through an old tower.
        let built = |x: i32| (1..9).any(|d| g.world.wall(x, g.world.surface_at(x) - d) != 0);
        if (x..x + len).any(built) {
            continue;
        }
        let mut tops: Vec<i32> = (x..x + len).map(|x| g.world.surface_at(x)).collect();
        tops.sort_unstable();
        let mid = tops[tops.len() / 2];
        let rough: i32 = tops.iter().map(|t| (t - mid).abs()).sum();
        let trees =
            (x..x + len).filter(|&x| g.world.get(x, g.world.surface_at(x) - 1) == tile::TRUNK).count();
        let much = if white { much * 20 } else { 0 };
        found.push((rough - 8 * trees.min(14) as i32 - much, (x + back, mid)));
    }
    let (x, floor) = best(found, nth, 60).unwrap_or((home + 80, 60));
    let (left, right) = (x - back, x + wide + behind());
    bring(g, left.midpoint(right), floor);
    let w = &mut g.world;
    for x in left..right {
        shift(w, x, floor);
    }
    // Out there it goes on as it is, little by little: no cliff where the even ground ends.
    for k in 0..EASE {
        let t = k as f32 / EASE as f32;
        for x in [left - 1 - k, right + k] {
            let own = w.surface_at(x) - floor;
            shift(w, x, floor + (own as f32 * t * t * (3.0 - 2.0 * t)).round() as i32);
        }
    }
    plain(w, left - EASE, right + EASE);
    tidy(w, left - EASE, right + EASE);
    if white {
        grove(w, x - 14, x + 26, floor);
    }
    (x, floor)
}

/// Wild cherries, low enough that one walks under the blossom, in place of all other trees from `x0` to `x1`.
fn grove(w: &mut World, x0: i32, x1: i32, floor: i32) {
    let climate = w.climate_at(x0);
    for x in x0..x1 {
        for y in floor - 26..floor {
            if w.get(x, y) == tile::TRUNK {
                w.put(x, y, tile::AIR);
            }
        }
    }
    tidy(w, x0 - 5, x1 + 5);
    let mut last = x0 - 9;
    for x in x0..x1 {
        let apart = 5 + (hash2(x, 9) % 3) as i32;
        let free = x - last >= apart && (x - 4..=x + 4).all(|c| w.get(c, floor - 1) != tile::TRUNK);
        if free && kinds::blossom(w.seed, x, climate).is_some() {
            crate::sim::worldgen::grow_tree(w, x, floor - 1, 4 + (hash2(x, 5) % 2) as i32);
            last = x;
        }
    }
}

/// Takes away the leaves that no trunk holds any more: they would hang in the air as a dark bar.
fn tidy(w: &mut World, x0: i32, x1: i32) {
    let top = |w: &World, x: i32| {
        let foot = w.surface_at(x) - 1;
        (0..26).take_while(|h| w.get(x, foot - h) == tile::TRUNK).last().map(|h| foot - h)
    };
    let tops: Vec<Option<i32>> = (x0 - 4..x1 + 4).map(|x| top(w, x)).collect();
    for x in x0..x1 {
        let own = &tops[(x - x0) as usize..=(x - x0 + 8) as usize];
        for y in w.surface_at(x) - 30..w.surface_at(x) {
            if w.get(x, y) == tile::LEAVES && !own.iter().flatten().any(|t| (y - t).abs() <= 6) {
                w.put(x, y, tile::AIR);
            }
        }
    }
}

/// Ground under a walk with nothing in it that draws the eye: no seams, no hollows, no blocks of ice, no snow of the
/// next country over. Each row is of what most of it is, and where it snows for half the year the snow is deep.
fn plain(w: &mut World, left: i32, right: i32) {
    let deep = matches!(w.climate_at(left.midpoint(right)), 1 | 6);
    let fine = |t: TileId| {
        let d = tile_def(t);
        d.solid && !d.ore && !d.platform && t != tile::ICE && (deep || t != tile::SNOW)
    };
    for down in 0..18 {
        let mut much = [0; 256];
        for x in left..right {
            much[usize::from(w.get(x, w.surface_at(x) + down))] += 1;
        }
        let seen = (0..=TileId::MAX).filter(|t| much[usize::from(*t)] > 0);
        let most = seen.filter(|t| fine(*t)).max_by_key(|t| much[usize::from(*t)]);
        let snow = deep && (1..12).contains(&down);
        for x in left..right {
            let y = w.surface_at(x) + down;
            let t = if snow { Some(tile::SNOW) } else { most.filter(|_| !fine(w.get(x, y))) };
            if let Some(t) = t {
                w.set_liquid(x, y, 0, false);
                w.put(x, y, t);
            }
        }
    }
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
        for y in roof..floor {
            w.put(x, y, tile::AIR);
            w.put_wall(x, y, 0);
            w.set_liquid(x, y, 0, false);
        }
        // One kind of rock, as it is there. The gardens have a skin of earth on it, so that all of it is green.
        let earth = if biome == BiomeId::Glowmoss { 4 + h(7, 5) / 34 + h(8, 2) / 60 } else { 0 };
        let ground = |down: i32| match down {
            0 if earth > 0 => tile::GRASS,
            d if d < earth => tile::DIRT,
            _ => biome_def(biome).stone_id,
        };
        for y in floor..floor + 9 {
            let bridge = y == floor || y == floor + 1 && h(4, 3) < 45;
            let open = over && !bridge && y < floor + 6;
            w.put(x, y, if open { tile::AIR } else { ground(y - floor) });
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

/// Level ground at home, with a fire 6 tiles ahead of where the walker begins. Houses come from the script.
fn home(g: &mut Game) -> (i32, i32) {
    let (hx, hy) = g.world.hearth;
    let floor = hy + 1;
    let y = floor - 1;
    bring(g, hx, hy);
    ground(g, hx - 80, hx + 80, floor, 12, 34);
    for (dx, h) in [(-58, 7), (-51, 8), (38, 7), (45, 9), (52, 6), (60, 8)] {
        crate::sim::worldgen::grow_tree(&mut g.world, hx + dx, y, h);
    }
    carve(g, hx - 6, floor - 4, hx + 6, y, 0);
    g.world.put(hx, y, tile::CAMPFIRE);
    (hx - 6, floor)
}
