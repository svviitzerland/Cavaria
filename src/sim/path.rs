//! A* for the Kin. They are small (one tile) and climb anything with a wall behind or beside it.
use super::db::{tile, tile_def};
use super::world::World;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

pub type P = (i32, i32);

pub fn open(w: &World, x: i32, y: i32) -> bool {
    let t = w.get(x, y);
    World::inside(x, y) && (!tile_def(t).solid || t == tile::DOOR)
}
/// Can a Kin hold on here without falling?
pub fn footing(w: &World, x: i32, y: i32) -> bool {
    w.solid(x, y + 1)
        || w.solid(x - 1, y)
        || w.solid(x + 1, y)
        || w.wall(x, y) != 0
        || w.solid(x - 1, y + 1)
        || w.solid(x + 1, y + 1)
        || w.liquid(x, y).0 > 50
        || tile_def(w.get(x, y)).climb
        || tile_def(w.get(x, y + 1)).platform
        || tile_def(w.get(x, y)).platform
}

/// Whether someone can rest on this tile without moving: ground or a platform right below, or
/// something to hold. The diagonal support `footing` allows is only for stepping across gaps;
/// anyone who stops over a gap falls. Sleepers hold on to nothing.
pub fn rests(w: &World, x: i32, y: i32, awake: bool) -> bool {
    w.solid(x, y + 1)
        || tile_def(w.get(x, y + 1)).platform
        || tile_def(w.get(x, y)).platform
        || w.liquid(x, y).0 > 50
        || awake
            && (tile_def(w.get(x, y)).climb || w.solid(x - 1, y) || w.solid(x + 1, y) || w.wall(x, y) != 0)
}

/// Finds a path to any tile accepted by `goal`. `toward` only guides the search.
pub fn find(w: &World, from: P, toward: P, max: usize, goal: impl Fn(P) -> bool) -> Option<Vec<P>> {
    search(w, from, toward, max, |_| None, goal)
}

/// Like `find`, but solid tiles for which `dig` gives a cost may be dug through. Used by Kin who
/// are walled in: the route says which block to take out first.
pub fn find_digging(
    w: &World,
    from: P,
    toward: P,
    max: usize,
    dig: impl Fn(P) -> Option<i32>,
    goal: impl Fn(P) -> bool,
) -> Option<Vec<P>> {
    search(w, from, toward, max, dig, goal)
}

/// How many tiles can be walked to from `from`, counting up to `max`. Fewer than `max` means a
/// sealed pocket.
pub fn reach(w: &World, from: P, max: usize) -> usize {
    let mut seen: std::collections::HashSet<P> = std::collections::HashSet::from([from]);
    let mut todo = vec![from];
    while let Some(p) = todo.pop() {
        if seen.len() >= max {
            break;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let q = (p.0 + dx, p.1 + dy);
            if open(w, q.0, q.1) && seen.insert(q) {
                todo.push(q);
            }
        }
    }
    seen.len()
}

/// Free-fall tiles below `q` before something can be held. Short drops are fine; long ones are
/// how people break legs, so routes avoid them when there is a wall to climb down instead.
fn drop_below(w: &World, q: P) -> i32 {
    (0..12).take_while(|d| open(w, q.0, q.1 + d) && !footing(w, q.0, q.1 + d)).count() as i32
}

fn search(
    w: &World,
    from: P,
    toward: P,
    max: usize,
    dig: impl Fn(P) -> Option<i32>,
    goal: impl Fn(P) -> bool,
) -> Option<Vec<P>> {
    let h = |p: P| ((p.0 - toward.0).abs() + (p.1 - toward.1).abs()) * 10;
    let mut heap = BinaryHeap::from([(Reverse(h(from)), from)]);
    let mut best: HashMap<P, (i32, P)> = HashMap::from([(from, (0, from))]);
    let mut seen = 0;
    // A tile is passable if it is open, or if it may be dug (at a price).
    let pass = |x: i32, y: i32| -> Option<i32> {
        if open(w, x, y) {
            Some(0)
        } else if World::inside(x, y) {
            dig((x, y))
        } else {
            None
        }
    };
    while let Some((_, p)) = heap.pop() {
        if goal(p) {
            let mut path = vec![p];
            let mut c = p;
            while c != from {
                c = best[&c].1;
                path.push(c);
            }
            path.reverse();
            return Some(path);
        }
        seen += 1;
        if seen > max {
            return None;
        }
        let g = best[&p].0;
        let held = footing(w, p.0, p.1);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, -1), (1, 1), (-1, 1)] {
            let q = (p.0 + dx, p.1 + dy);
            let Some(extra) = pass(q.0, q.1) else { continue };
            let diagonal = dx != 0 && dy != 0;
            // Never cut corners through rock, dug or not.
            if diagonal && !(open(w, p.0 + dx, p.1) && open(w, p.0, p.1 + dy)) {
                continue;
            }
            if diagonal && extra > 0 {
                continue;
            }
            // Without footing you only go down.
            if !held && dy != 1 || dy < 0 && !footing(w, q.0, q.1) {
                continue;
            }
            let floor = w.solid(q.0, q.1 + 1);
            let mut cost = if diagonal { 14 } else { 10 } + extra;
            if dy < 0 || !floor && dy == 0 {
                cost += 12; // climbing is slower than walking
            }
            // Stepping off an edge into a long fall.
            if dy >= 0 && held && !footing(w, q.0, q.1) {
                let fall = drop_below(w, q);
                if fall > 5 {
                    cost += (fall - 5) * 80;
                }
            }
            let (l, lava) = w.liquid(q.0, q.1);
            if l > 10 {
                cost += if lava { 4000 } else { 25 };
            }
            if w.get(q.0, q.1) == tile::THORNS {
                cost += 300;
            }
            let ng = g + cost;
            if best.get(&q).is_none_or(|b| ng < b.0) {
                best.insert(q, (ng, p));
                heap.push((Reverse(ng + h(q)), q));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn climbs_shafts_and_respects_solid_rock() {
        let mut w = World::empty(1);
        w.insert(0, crate::sim::world::Region::empty());
        for y in 20..40 {
            for x in 5..30 {
                w.put(x, y, tile::STONE);
            }
        }
        for y in 20..35 {
            w.put(10, y, tile::AIR); // shaft
        }
        for x in 10..25 {
            w.put(x, 34, tile::AIR); // gallery
        }
        let p = find(&w, (24, 34), (10, 19), 5000, |p| p == (10, 19)).expect("path out");
        assert!(p.len() > 20);
        w.put(10, 25, tile::STONE);
        assert!(find(&w, (24, 34), (10, 19), 5000, |p| p == (10, 19)).is_none());
    }
}
