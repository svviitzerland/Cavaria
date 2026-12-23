//! Where the Kin can walk to. The land around every home is flooded out from its doorstep by the
//! rules routes follow, a little each tick, and the finished map is kept until the next one is
//! ready. Lists of work are cut down to what the map holds before anyone searches for a way, so
//! nobody spends their thinking on ore in a sealed cave while a tree stands outside the door.
use super::db::tile_def;
use super::game::Game;
use super::path::{self, Fast, P};
use super::world::World;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

/// Tiles flooded per tick, the most one map may hold, and how far from a home it goes sideways.
const PER_TICK: usize = 120;
const MOST: usize = 14_000;
const WIDE: i32 = 205;
/// Blocks of ore one map keeps in mind.
const SEAMS: usize = 240;
/// Ticks from one map's start to the next.
const EVERY: u64 = 1200;

/// The map. Only ever asked whether it holds a tile, never walked in order, so the order of the
/// set cannot leak into what the Kin do.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    /// Each tile and the one before it on the way from home.
    seen: HashMap<P, P, Fast>,
    next: HashMap<P, P, Fast>,
    /// Tiles of the map being made that one can also come back from.
    safe: HashSet<P, Fast>,
    /// Floors spread over the map, one to a patch, in the order they were found. Only those one
    /// can also come back from.
    spots: Vec<P>,
    next_spots: Vec<P>,
    cells: BTreeSet<P>,
    /// Ore that shows beside ground one can come back from: where to stand, and the block.
    seams: Vec<(P, P)>,
    next_seams: Vec<(P, P)>,
    /// Tiles still to spread from, their base's column, and whether the way there leads back.
    todo: VecDeque<(P, i32, bool)>,
    started: u64,
    /// One whole map has been made.
    pub ready: bool,
    /// Maps made so far, so others can tell a new one.
    pub made: u32,
}

impl Reach {
    /// Can someone from home stand or hang here? Everything can, as far as we know, before the
    /// first map is done.
    pub fn has(&self, p: P) -> bool {
        !self.ready || self.seen.contains_key(&p)
    }
    /// Is there a reachable tile within `r` of this one, to work it from?
    pub fn near(&self, p: P, r: i32) -> bool {
        !self.ready
            || (p.1 - r..=p.1 + r).any(|y| (p.0 - r..=p.0 + r).any(|x| self.seen.contains_key(&(x, y))))
    }
    /// Floors here and there over the whole map: places someone could go and look at.
    pub fn spots(&self) -> &[P] {
        &self.spots
    }
    /// Ore that shows along the way: where to stand, and the block.
    pub fn seams(&self) -> &[(P, P)] {
        &self.seams
    }
    /// The way from home to `p`, home first. Empty when it is not on the map.
    pub fn path(&self, p: P) -> Vec<P> {
        let mut v = vec![];
        let mut c = p;
        while let Some(&q) = self.seen.get(&c) {
            v.push(c);
            if q == c || v.len() > MOST {
                break;
            }
            c = q;
        }
        v.reverse();
        v
    }
    /// A way between two tiles of the map: back towards home as far as their ways part, then out.
    pub fn between(&self, w: &World, a: P, b: P) -> Option<Vec<P>> {
        let (up, out) = (self.path(a), self.path(b));
        if up.is_empty() || out.is_empty() || up[0] != out[0] {
            return None;
        }
        let same = up.iter().zip(&out).take_while(|(x, y)| x == y).count();
        let mut v = path::back(w, &up[same - 1..]);
        v.extend(&out[same..]);
        Some(v)
    }
    pub fn len(&self) -> usize {
        self.seen.len()
    }
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
    /// Starts the next map now rather than when it is due: a wall came down or a door went up.
    pub fn stale(&mut self) {
        self.started = 0;
    }
}

impl Game {
    pub(super) fn reach_tick(&mut self) {
        let r = &self.ext.brain.reach;
        if r.todo.is_empty() {
            if r.started != 0 && self.tick < r.started + EVERY {
                return;
            }
            let bases = self.bases();
            let r = &mut self.ext.brain.reach;
            r.started = self.tick.max(1);
            r.next.clear();
            r.safe.clear();
            r.next_spots.clear();
            r.next_seams.clear();
            r.cells.clear();
            for b in bases {
                r.safe.insert(b);
                if r.next.insert(b, b).is_none() {
                    r.todo.push_back((b, b.0, true));
                }
            }
            return;
        }
        // The first map is wanted soon; later ones can take their time.
        let n = if self.ext.brain.reach.ready { PER_TICK } else { PER_TICK * 8 };
        let mut out = Vec::with_capacity(12);
        for _ in 0..n {
            let r = &mut self.ext.brain.reach;
            let Some((p, base, safe)) = r.todo.pop_front() else { break };
            if safe && r.next_seams.len() < SEAMS {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (1, -1), (-1, -1), (0, -2)] {
                    let q = (p.0 + dx, p.1 + dy);
                    if tile_def(self.world.get(q.0, q.1)).ore && !r.next_seams.iter().any(|s| s.1 == q) {
                        r.next_seams.push((p, q));
                    }
                }
            }
            path::steps(&self.world, p, &mut out);
            for q in &out {
                let new = !r.next.contains_key(q);
                if (q.0 - base).abs() > WIDE || r.safe.contains(q) || new && r.next.len() >= MOST {
                    continue;
                }
                // Come upon by a drop before, and now by a way that leads back: that one counts.
                let safe = safe && path::returns(&self.world, p, *q);
                if !new && !safe {
                    continue;
                }
                r.next.insert(*q, p);
                if safe {
                    r.safe.insert(*q);
                }
                r.todo.push_back((*q, base, safe));
                if safe
                    && path::floor(&self.world, q.0, q.1)
                    && r.cells.insert((q.0.div_euclid(12), q.1.div_euclid(8)))
                {
                    r.next_spots.push(*q);
                }
            }
        }
        let r = &mut self.ext.brain.reach;
        if r.todo.is_empty() {
            std::mem::swap(&mut r.seen, &mut r.next);
            r.next.clear();
            std::mem::swap(&mut r.spots, &mut r.next_spots);
            std::mem::swap(&mut r.seams, &mut r.next_seams);
            r.ready = true;
            r.made += 1;
        }
    }
    /// Floods the whole map at once: for tests and shots.
    pub fn reach_now(&mut self) {
        self.ext.brain.reach = Reach::default();
        self.reach_tick();
        while !self.ext.brain.reach.ready {
            self.reach_tick();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::tile;

    #[test]
    fn the_map_holds_the_hill_and_open_tunnels_but_no_sealed_cave() {
        let mut g = Game::new(3);
        let (hx, hy) = g.world.hearth;
        let (x, y) = (hx + 30, hy + 30);
        // A sealed cave, and one joined to the hill by a shaft with a ladder.
        g.hollow(x, y, x + 8, y + 2);
        let (sx, sy) = (hx - 30, hy + 20);
        g.hollow(sx, sy, sx + 8, sy + 2);
        for yy in g.world.surface_at(sx) - 1..=sy {
            g.world.put(sx, yy, tile::LADDER);
        }
        g.reach_now();
        let r = &g.ext.brain.reach;
        assert!(r.has((hx + 1, hy)) && r.has((sx + 5, sy + 2)), "the hill and the open cave");
        assert!(!r.has((x + 4, y + 2)), "the sealed one is out of reach");
        assert!(!r.near((x + 4, y + 2), 1));
    }

    /// Down a shaft the first way into a gallery is a step off the ladder and a fall. There is a way
    /// back all the same, and what shows in there is known.
    #[test]
    fn a_drop_beside_a_ladder_does_not_hide_the_way_back() {
        let mut g = Game::new(5);
        let (x, y) = (g.world.hearth.0 + 14, g.world.hearth.1 + 40);
        g.hollow(x, y - 4, x + 40, y);
        for yy in g.world.surface_at(x)..=y {
            g.world.put(x, yy, tile::LADDER);
        }
        g.world.put(x + 30, y + 1, tile::COPPER);
        g.reach_now();
        let r = &g.ext.brain.reach;
        assert!(r.spots().iter().any(|p| p.0 > x + 24 && (y - 4..=y).contains(&p.1)), "{:?}", r.spots());
        assert!(r.seams().iter().any(|s| s.1 == (x + 30, y + 1)), "{:?}", r.seams());
        let way = r.path((x + 30, y));
        assert!(way.windows(2).all(|s| path::returns(&g.world, s[0], s[1])), "{way:?}");
    }

    /// Whatever the map says can be reached, a route can be found to.
    #[test]
    fn the_map_agrees_with_the_routes() {
        let mut g = Game::new(5);
        g.reach_now();
        let (hx, hy) = g.world.hearth;
        let mut tried = 0;
        for y in (hy - 10..hy + 40).step_by(5) {
            for x in (hx - 60..hx + 60).step_by(7) {
                if g.ext.brain.reach.has((x, y)) && path::footing(&g.world, x, y) {
                    tried += 1;
                    let r = path::find(&g.world, (hx, hy), (x, y), 60_000, |p| p == (x, y));
                    assert!(r.is_some(), "no route to {:?}", (x, y));
                }
            }
        }
        assert!(tried > 5, "{tried} spots");
    }
}
