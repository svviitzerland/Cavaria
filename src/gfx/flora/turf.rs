//! The top of the ground around the camera: every tile of it has a picture of its own (`sod.rs`), painted when it comes
//! near or changes. They lie on rows of their own below those of the trees.
use super::grove::{self, Area};
use super::sheet::Picture;
use super::sod::{self, BACK, BLEED, BROW, DEEP, Ground, Guest, Here, Lie, Sod, WIDE};
use crate::gfx::atlas::{SIZE, Spr};
use crate::gfx::camera::PX;
use crate::gfx::renderer::Batch;
use crate::gfx::scene::{Frame, OPEN_AIR};
use crate::sim::db::{TileId, tile};
use crate::sim::season::LANDS;
use crate::sim::world::World;
use std::collections::BTreeMap;
use std::ops::Range;

/// Rows of one picture, how many lie beside each other and how many below.
const TALL: i32 = BACK + BROW + DEEP;
const ACROSS: usize = SIZE / WIDE as usize;
const DOWN: usize = 11;
/// Rows of the sheet that hold them.
pub const ROWS: usize = TALL as usize * DOWN;
/// Rows over the ground that show at once where something comes up, for the short grass, and how many follow.
const SHORT: f32 = 5.0;
const GROWN: f32 = 13.0;
/// How many tiles beyond the picture they are painted ahead.
const AHEAD: i32 = 10;
/// Pictures painted in one frame that nobody misses yet.
const HANDS: usize = 4;
/// How far down from the surface a cave has to be for the grass that glows, and its number in `turf.ron`.
const DEEP_DOWN: i32 = 14;
const GLOWING: usize = LANDS;
/// Art pixels that lean out over a drop beside the tile.
const LEAN: i32 = 4;
/// How fast the phase of the wind runs on along the ground, a tile at a time, and the length after which every wave of
/// it (`sprite.wgsl`) begins anew.
const RUN: f64 = 0.8;
const ROUND: f64 = std::f64::consts::TAU * 10.0;

/// The picture of one tile.
#[derive(Clone, Copy)]
struct Strip {
    sod: Sod,
    slot: usize,
    /// Whether anything stands behind people there.
    back: bool,
}

#[derive(Default)]
pub struct Turf {
    strips: BTreeMap<(i32, i32), Strip>,
    /// Places on the sheet that were used and are free again, and how many were ever used.
    free: Vec<usize>,
    used: usize,
    top: usize,
    /// What the year has done to the grass of every land: fresh green, turned, withered, in flower.
    pub season: [[f32; 4]; LANDS],
    /// Flowers and grass that are only coming up (`passing.rs`): where, which, and how far they are, 0 to 1. They are
    /// painted as they will stand there.
    pub sprouts: Vec<Sprout>,
    /// Does all of its work at once instead of a little in every picture. For pictures.
    pub patient: bool,
}
pub type Sprout = ((i32, i32), TileId, f32);

/// What the ground paints with itself, so that it needs no picture of its own.
pub fn paints(t: TileId) -> bool {
    matches!(t, tile::TALLGRASS | tile::FLOWER)
}

impl Turf {
    /// Looks after the ground around what the camera sees. New pictures go to `fresh`, for the GPU. `top` is the first
    /// row of the sheet that is free below the sprites.
    pub fn tend(&mut self, w: &World, view: Area, top: usize, fresh: &mut Vec<(Spr, Picture)>) {
        self.top = top + grove::ROWS;
        let mut old = std::mem::take(&mut self.strips);
        let mut new = vec![];
        let seen =
            |(x, y): (i32, i32)| x >= view[0] - 1 && x <= view[2] && y >= view[1] - 1 && y <= view[3] + 1;
        let mut hands = if self.patient { usize::MAX } else { HANDS };
        for y in view[1] - 3..view[3] + 4 {
            for x in view[0] - AHEAD..view[2] + AHEAD {
                let Some(sod) = self.read(w, x, y) else { continue };
                match old.remove(&sod.at) {
                    Some(s) if s.sod == sod => _ = self.strips.insert(sod.at, s),
                    // The year has time.
                    Some(s) if hands == 0 && (Sod { year: s.sod.year, ..sod }) == s.sod => {
                        self.strips.insert(sod.at, s);
                    }
                    Some(s) => {
                        hands = hands.saturating_sub(1);
                        self.paint(sod, s.slot, fresh);
                    }
                    None => new.push(sod),
                }
            }
        }
        self.free.extend(old.into_values().map(|s| s.slot));
        for sod in new {
            let now = seen(sod.at);
            if !now {
                if hands == 0 {
                    continue;
                }
                hands -= 1;
            }
            let mut slot = self.room();
            if slot.is_none() && now {
                // All places are taken: one that nobody sees gives way.
                let spare = self.strips.keys().copied().find(|at| !seen(*at));
                slot = spare.and_then(|at| self.strips.remove(&at)).map(|s| s.slot);
            }
            if let Some(slot) = slot {
                self.paint(sod, slot, fresh);
            }
        }
    }
    /// A place on the sheet for one more picture.
    fn room(&mut self) -> Option<usize> {
        let next = self.used;
        self.free.pop().or_else(|| {
            self.used = (next + 1).min(ACROSS * DOWN);
            (next < self.used).then_some(next)
        })
    }

    fn paint(&mut self, sod: Sod, slot: usize, fresh: &mut Vec<(Spr, Picture)>) {
        let p = sod::paint(&sod);
        let back = p.color[..(BACK * WIDE) as usize].iter().any(|c| c[3] > 0);
        fresh.push((self.place(slot), p));
        self.strips.insert(sod.at, Strip { sod, slot, back });
    }
    /// Where on the sheet a picture lies.
    fn place(&self, slot: usize) -> Spr {
        let (x, y) = (slot % ACROSS * WIDE as usize, self.top + slot / ACROSS * TALL as usize);
        Spr { x: x as u16, y: y as u16, w: WIDE as u16, h: TALL as u16 }
    }
    /// Draws some rows of a picture. `line` counts from the first of them to the one that the tile begins with.
    fn put(&self, batch: &mut Batch, wind: f32, s: &Strip, rows: Range<i32>, line: i32) {
        let out = |k: usize| if s.sod.lie[k] == Lie::Drop { LEAN } else { 0 };
        let (west, east) = (out(2), out(4));
        let part = self.place(s.slot).sub(
            (BLEED - west) as u16,
            rows.start as u16,
            (16 + west + east) as u16,
            rows.len() as u16,
        );
        let (x, y) = s.sod.at;
        let beat = (f64::from(x) * RUN).rem_euclid(ROUND) as f32;
        let foot = f32::from(part.y) + line as f32;
        let at = (x as f32 * PX - west as f32, y as f32 * PX - line as f32);
        batch.turf(part, at, [wind, beat, foot], OPEN_AIR);
    }
    fn read(&self, w: &World, x: i32, y: i32) -> Option<Sod> {
        if !matches!(w.get(x, y), tile::GRASS | tile::SNOW | tile::SAND | tile::ASH)
            && !paints(self.on(w, x, y - 1))
        {
            return None;
        }
        let land = usize::from(w.climate_at(x));
        let own = if y > w.surface_at(x) + DEEP_DOWN { GLOWING } else { land };
        // Down there is no year.
        let season = if own == GLOWING { [0.0, 0.0, 0.0, 1.0] } else { self.season[land] };
        let here = |x, y| here(w, x, y, self.on(w, x, y));
        Sod::read(here, (x, y), (w.seed as u32 ^ (w.seed >> 32) as u32, own, season))
    }
    /// What stands at a spot, or is about to.
    fn on(&self, w: &World, x: i32, y: i32) -> TileId {
        self.sprouts.iter().find(|s| s.0 == (x, y)).map_or_else(|| w.get(x, y), |s| s.1)
    }
}

/// A place of the world with `t` in it, as the ground sees it.
fn here(w: &World, x: i32, y: i32, t: TileId) -> Here {
    if w.solid(x, y) && t != tile::DOOR {
        return Here::Firm(match t {
            tile::GRASS => Ground::Turf,
            tile::SNOW => Ground::Snow,
            tile::SAND => Ground::Sand,
            tile::ASH => Ground::Ash,
            _ => Ground::Other,
        });
    }
    Here::Open(match t {
        tile::AIR if w.liquid(x, y).0 == 0 => Guest::None,
        tile::TALLGRASS => Guest::Grass,
        tile::FLOWER => Guest::Flower,
        tile::TRUNK | tile::STUMP | tile::LEAVES => Guest::Tree,
        _ => Guest::Thing,
    })
}

impl Frame {
    /// What grows on the ground, behind everything that stands there.
    pub(in crate::gfx) fn herbs(&mut self, view: Area) {
        let Frame { turf, world, wind, .. } = self;
        let (rows, cols) = (view[1]..=view[3] + 1, view[0] - 1..=view[2]);
        for s in turf.strips.values().filter(|s| s.back) {
            let (x, y) = s.sod.at;
            if rows.contains(&y) && cols.contains(&x) {
                let out = turf.sprouts.iter().find(|p| p.0 == (x, y - 1));
                let high = out.map_or(BACK, |p| (SHORT + GROWN * p.2) as i32);
                turf.put(world, *wind, s, BACK - high..BACK, high);
            }
        }
    }
    /// The edge of the ground on one tile, over the plain picture of it.
    pub(in crate::gfx) fn edge(&mut self, x: i32, y: i32) {
        if let Some(s) = self.turf.strips.get(&(x, y)) {
            self.turf.put(&mut self.world, self.wind, s, BACK..TALL, BROW);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::Game;

    const TOP: usize = 1024;
    fn view((x, y): (i32, i32)) -> Area {
        [x - 20, y - 12, x + 20, y + 11]
    }

    #[test]
    fn what_comes_up_already_looks_as_it_will_stand_there() {
        let mut g = Game::new(4);
        let (x, y) = (g.world.hearth.0 + 6, g.world.surface_at(g.world.hearth.0 + 6));
        for i in x - 4..=x + 4 {
            g.world.put(i, y - 1, tile::AIR);
            g.world.put(i, y, tile::GRASS);
        }
        // Until all of it is painted, also what lies ahead.
        let settled = |turf: &mut Turf, w: &World| {
            let new = |_: &i32| {
                let mut fresh = vec![];
                turf.tend(w, view((x, y)), TOP, &mut fresh);
                !fresh.is_empty()
            };
            (0..200).take_while(new).count()
        };
        let mut turf = Turf::default();
        assert!(settled(&mut turf, &g.world) > 0);
        turf.sprouts = vec![((x, y - 1), tile::FLOWER, 0.2)];
        assert!(settled(&mut turf, &g.world) > 0, "the ground knows of it from the first moment");
        g.world.put(x, y - 1, tile::FLOWER);
        turf.sprouts.clear();
        assert_eq!(settled(&mut turf, &g.world), 0, "it changes its looks when it stands");
    }

    #[test]
    fn a_tile_that_is_dug_loses_its_turf_at_once_and_its_neighbours_know() {
        let mut g = Game::new(4);
        let (x, y) = (g.world.hearth.0 + 6, g.world.surface_at(g.world.hearth.0 + 6));
        for i in x - 4..=x + 4 {
            g.world.put(i, y - 1, tile::AIR);
            g.world.put(i, y, tile::GRASS);
        }
        let (mut turf, mut fresh) = (Turf::default(), vec![]);
        turf.tend(&g.world, view((x, y)), TOP, &mut fresh);
        assert_eq!(fresh.len(), turf.strips.len());
        assert_ne!(turf.strips[&(x + 1, y)].sod.lie[2], Lie::Drop);
        fresh.clear();
        turf.tend(&g.world, view((x, y)), TOP, &mut fresh);
        assert!(fresh.len() <= HANDS && fresh.iter().all(|(s, _)| usize::from(s.y) >= TOP + grove::ROWS));
        g.world.put(x, y, tile::AIR);
        turf.tend(&g.world, view((x, y)), TOP, &mut fresh);
        assert!(!turf.strips.contains_key(&(x, y)));
        assert!(
            turf.strips[&(x + 1, y)].sod.lie[2] == Lie::Drop
                && turf.strips[&(x - 1, y)].sod.lie[4] == Lie::Drop
        );
    }

    #[test]
    fn a_long_walk_uses_the_same_places_again_and_misses_nothing() {
        let mut g = Game::new(4);
        let (mut turf, mut fresh) = (Turf::default(), vec![]);
        let from = g.world.hearth.0;
        for x in from..from + 500 {
            let y = g.world.surface_at(x);
            g.player.teleport(glam::vec2(x as f32, y as f32));
            g.keep_world();
            let v = view((x, y));
            turf.tend(&g.world, v, TOP, &mut fresh);
            for i in v[0]..v[2] {
                let row = g.world.surface_at(i);
                let bare = !g.world.solid(i, row - 1) && g.world.get(i, row) == tile::GRASS;
                let missing = bare && (v[1]..v[3]).contains(&row) && !turf.strips.contains_key(&(i, row));
                assert!(!missing, "no turf at {i} {row}");
            }
            let mut slots: Vec<usize> = turf.strips.values().map(|s| s.slot).collect();
            slots.sort_unstable();
            slots.dedup();
            assert_eq!(slots.len(), turf.strips.len(), "two tiles share a place");
        }
        assert!(turf.used < ACROSS * DOWN / 2, "{} places used", turf.used);
    }

    #[test]
    fn what_is_seen_gets_the_place_of_something_that_is_not() {
        let mut g = Game::new(4);
        let v = view(g.world.hearth);
        let (mut turf, mut fresh) = (Turf::default(), vec![]);
        for _ in 0..40 {
            turf.tend(&g.world, v, TOP, &mut fresh);
        }
        // The sheet is full, and somebody lays a piece of turf in the middle of the picture.
        (turf.free, turf.used) = (vec![], ACROSS * DOWN);
        let (all, at) = (turf.strips.len(), (v[0] + 20, v[1] + 3));
        g.world.put(at.0, at.1, tile::GRASS);
        turf.tend(&g.world, v, TOP, &mut fresh);
        assert!(turf.strips.contains_key(&at) && turf.strips.len() == all);
        fresh.clear();
        turf.tend(&g.world, v, TOP, &mut fresh);
        assert!(fresh.is_empty(), "those that nobody sees do not push each other out");
    }

    #[test]
    fn the_year_is_painted_a_few_tiles_at_a_time() {
        let g = Game::new(4);
        let v = view(g.world.hearth);
        let (mut turf, mut fresh) = (Turf::default(), vec![]);
        for _ in 0..40 {
            turf.tend(&g.world, v, TOP, &mut fresh);
        }
        turf.season = [[0.0, 0.5, 0.0, 0.0]; LANDS];
        fresh.clear();
        turf.tend(&g.world, v, TOP, &mut fresh);
        assert_eq!(fresh.len(), HANDS);
        for _ in 0..60 {
            turf.tend(&g.world, v, TOP, &mut fresh);
        }
        assert!(turf.strips.values().all(|s| s.sod.land == GLOWING || s.sod.year[1] >= 8));
        fresh.clear();
        turf.tend(&g.world, v, TOP, &mut fresh);
        assert!(fresh.is_empty(), "it comes to rest");
    }
}
